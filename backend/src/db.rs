use std::path::Path;
use std::str::FromStr;

use chrono::{Duration, Utc};
use rand::RngCore;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Row, SqlitePool,
};

use crate::models::{
    ClickStat, CreateLedgerEntryRequest, CreateSavedPlanRequest, LedgerEntry, PlanItemInput,
    SavedPlan, SharedPlanSnapshot,
};

pub async fn init_pool(db_path: &Path) -> Result<SqlitePool, sqlx::Error> {
    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }

    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(std::time::Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await?;

    // Restrict SQLite file permissions to owner read/write only on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(db_path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o600);
            let _ = std::fs::set_permissions(db_path, perms);
        }
    }

    run_migrations(&pool).await?;
    Ok(pool)
}

async fn run_migrations(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    // Privacy-first schema: NO raw emails, NO Google sub IDs, NO OAuth tokens, NO IPs.
    // Only HMAC user_key, display nickname, avatar URL, and masked email hint (e.g. ab***@gmail.com).
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            user_key TEXT PRIMARY KEY,
            nickname TEXT NOT NULL DEFAULT '밀위키 셰프',
            avatar_url TEXT,
            email_masked TEXT,
            monthly_budget INTEGER NOT NULL DEFAULT 300000,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    // Safe forward migration if an older DB already exists
    let _ = sqlx::query("ALTER TABLE users ADD COLUMN avatar_url TEXT;")
        .execute(pool)
        .await;
    let _ = sqlx::query("ALTER TABLE users ADD COLUMN email_masked TEXT;")
        .execute(pool)
        .await;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS sessions (
            token_hash TEXT PRIMARY KEY,
            user_key TEXT NOT NULL REFERENCES users(user_key) ON DELETE CASCADE,
            expires_at TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_sessions_expires ON sessions(expires_at);")
        .execute(pool)
        .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS ledger_entries (
            id TEXT PRIMARY KEY,
            user_key TEXT NOT NULL REFERENCES users(user_key) ON DELETE CASCADE,
            entry_date TEXT NOT NULL,
            meal_slot TEXT NOT NULL,
            title TEXT NOT NULL,
            menu_id TEXT,
            mode TEXT NOT NULL,
            servings INTEGER NOT NULL,
            spent_krw INTEGER NOT NULL,
            saved_krw INTEGER NOT NULL,
            note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_ledger_user_date ON ledger_entries(user_key, entry_date);",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS saved_plans (
            id TEXT PRIMARY KEY,
            user_key TEXT NOT NULL REFERENCES users(user_key) ON DELETE CASCADE,
            title TEXT NOT NULL,
            budget_krw INTEGER NOT NULL,
            people INTEGER NOT NULL,
            plan_json TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    // Shared snapshots are strictly decoupled from users (no user_key stored).
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS shared_plans (
            share_code TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            summary_json TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            view_count INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    // Pure anonymous aggregate counter (no user_key, no IP).
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS affiliate_clicks (
            item_key TEXT PRIMARY KEY,
            item_type TEXT NOT NULL,
            click_count INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::raw_sql(include_str!("price_cache.sql")).execute(pool).await?;
    Ok(())
}

pub fn random_id(bytes_len: usize) -> String {
    let mut buf = vec![0u8; bytes_len];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &buf)
}

pub struct UserRow {
    pub user_key: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
    pub email_masked: Option<String>,
    pub monthly_budget: i32,
}

pub async fn upsert_user(
    pool: &SqlitePool,
    user_key: &str,
    default_nickname: Option<&str>,
    avatar_url: Option<&str>,
    email_masked: Option<&str>,
) -> Result<UserRow, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    let initial_nick = default_nickname
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("밀위키 셰프");

    sqlx::query(
        r#"
        INSERT INTO users (user_key, nickname, avatar_url, email_masked, monthly_budget, created_at, updated_at)
        VALUES (?, ?, ?, ?, 300000, ?, ?)
        ON CONFLICT(user_key) DO UPDATE SET
            avatar_url = COALESCE(excluded.avatar_url, users.avatar_url),
            email_masked = COALESCE(excluded.email_masked, users.email_masked),
            updated_at = excluded.updated_at
        "#,
    )
    .bind(user_key)
    .bind(initial_nick)
    .bind(avatar_url)
    .bind(email_masked)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    get_user(pool, user_key)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn get_user(pool: &SqlitePool, user_key: &str) -> Result<Option<UserRow>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT user_key, nickname, avatar_url, email_masked, monthly_budget FROM users WHERE user_key = ?",
    )
    .bind(user_key)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| UserRow {
        user_key: r.get("user_key"),
        nickname: r.get("nickname"),
        avatar_url: r.get("avatar_url"),
        email_masked: r.get("email_masked"),
        monthly_budget: r.get("monthly_budget"),
    }))
}

pub async fn update_user(
    pool: &SqlitePool,
    user_key: &str,
    nickname: Option<&str>,
    monthly_budget: Option<i32>,
) -> Result<UserRow, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    if let Some(nick) = nickname {
        sqlx::query("UPDATE users SET nickname = ?, updated_at = ? WHERE user_key = ?")
            .bind(nick)
            .bind(&now)
            .bind(user_key)
            .execute(pool)
            .await?;
    }
    if let Some(budget) = monthly_budget {
        sqlx::query("UPDATE users SET monthly_budget = ?, updated_at = ? WHERE user_key = ?")
            .bind(budget)
            .bind(&now)
            .bind(user_key)
            .execute(pool)
            .await?;
    }
    get_user(pool, user_key)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn delete_user_permanently(pool: &SqlitePool, user_key: &str) -> Result<(), sqlx::Error> {
    // ON DELETE CASCADE wipes sessions, ledger_entries, and saved_plans automatically.
    sqlx::query("DELETE FROM users WHERE user_key = ?")
        .bind(user_key)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn create_session(
    pool: &SqlitePool,
    token_hash: &str,
    user_key: &str,
    ttl_days: i64,
) -> Result<(), sqlx::Error> {
    let now = Utc::now();
    let expires = now + Duration::days(ttl_days);
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_key, expires_at, created_at) VALUES (?, ?, ?, ?)",
    )
    .bind(token_hash)
    .bind(user_key)
    .bind(expires.to_rfc3339())
    .bind(now.to_rfc3339())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn find_user_by_session_hash(
    pool: &SqlitePool,
    token_hash: &str,
) -> Result<Option<UserRow>, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    let row = sqlx::query(
        r#"
        SELECT u.user_key, u.nickname, u.avatar_url, u.email_masked, u.monthly_budget
        FROM sessions s
        JOIN users u ON u.user_key = s.user_key
        WHERE s.token_hash = ? AND s.expires_at > ?
        "#,
    )
    .bind(token_hash)
    .bind(&now)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| UserRow {
        user_key: r.get("user_key"),
        nickname: r.get("nickname"),
        avatar_url: r.get("avatar_url"),
        email_masked: r.get("email_masked"),
        monthly_budget: r.get("monthly_budget"),
    }))
}

pub async fn delete_session(pool: &SqlitePool, token_hash: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
        .bind(token_hash)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn cleanup_expired(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(&now)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM shared_plans WHERE expires_at <= ?")
        .bind(&now)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_ledger_entries_for_month(
    pool: &SqlitePool,
    user_key: &str,
    month_prefix: &str,
) -> Result<Vec<LedgerEntry>, sqlx::Error> {
    let like_pattern = format!("{month_prefix}%");
    let rows = sqlx::query(
        r#"
        SELECT id, entry_date, meal_slot, title, menu_id, mode, servings, spent_krw, saved_krw, note, created_at
        FROM ledger_entries
        WHERE user_key = ? AND entry_date LIKE ?
        ORDER BY entry_date DESC, created_at DESC
        LIMIT 300
        "#,
    )
    .bind(user_key)
    .bind(like_pattern)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| LedgerEntry {
            id: r.get("id"),
            entry_date: r.get("entry_date"),
            meal_slot: r.get("meal_slot"),
            title: r.get("title"),
            menu_id: r.get("menu_id"),
            mode: r.get("mode"),
            servings: r.get("servings"),
            spent_krw: r.get("spent_krw"),
            saved_krw: r.get("saved_krw"),
            note: r.get("note"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn create_ledger_entry(
    pool: &SqlitePool,
    user_key: &str,
    req: &CreateLedgerEntryRequest,
) -> Result<LedgerEntry, sqlx::Error> {
    let id = random_id(12);
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO ledger_entries
            (id, user_key, entry_date, meal_slot, title, menu_id, mode, servings, spent_krw, saved_krw, note, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(user_key)
    .bind(&req.entry_date)
    .bind(&req.meal_slot)
    .bind(req.title.trim())
    .bind(&req.menu_id)
    .bind(&req.mode)
    .bind(req.servings)
    .bind(req.spent_krw)
    .bind(req.saved_krw)
    .bind(req.note.trim())
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(LedgerEntry {
        id,
        entry_date: req.entry_date.clone(),
        meal_slot: req.meal_slot.clone(),
        title: req.title.trim().to_string(),
        menu_id: req.menu_id.clone(),
        mode: req.mode.clone(),
        servings: req.servings,
        spent_krw: req.spent_krw,
        saved_krw: req.saved_krw,
        note: req.note.trim().to_string(),
        created_at: now,
    })
}

pub async fn delete_ledger_entry(
    pool: &SqlitePool,
    user_key: &str,
    entry_id: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM ledger_entries WHERE id = ? AND user_key = ?")
        .bind(entry_id)
        .bind(user_key)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredPlanPayload {
    items: Vec<PlanItemInput>,
    owned_ingredient_ids: Vec<String>,
}

pub async fn list_saved_plans(
    pool: &SqlitePool,
    user_key: &str,
) -> Result<Vec<SavedPlan>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, title, budget_krw, people, plan_json, created_at
        FROM saved_plans
        WHERE user_key = ?
        ORDER BY created_at DESC
        LIMIT 30
        "#,
    )
    .bind(user_key)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let json_str: String = r.get("plan_json");
        let parsed: StoredPlanPayload = serde_json::from_str(&json_str).unwrap_or(StoredPlanPayload {
            items: Vec::new(),
            owned_ingredient_ids: Vec::new(),
        });
        out.push(SavedPlan {
            id: r.get("id"),
            title: r.get("title"),
            budget_krw: r.get("budget_krw"),
            people: r.get("people"),
            items: parsed.items,
            owned_ingredient_ids: parsed.owned_ingredient_ids,
            created_at: r.get("created_at"),
        });
    }
    Ok(out)
}

pub async fn create_saved_plan(
    pool: &SqlitePool,
    user_key: &str,
    req: &CreateSavedPlanRequest,
) -> Result<SavedPlan, sqlx::Error> {
    let id = random_id(12);
    let now = Utc::now().to_rfc3339();
    let payload = StoredPlanPayload {
        items: req.items.clone(),
        owned_ingredient_ids: req.owned_ingredient_ids.clone(),
    };
    let plan_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());

    sqlx::query(
        r#"
        INSERT INTO saved_plans (id, user_key, title, budget_krw, people, plan_json, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&id)
    .bind(user_key)
    .bind(req.title.trim())
    .bind(req.budget_krw)
    .bind(req.people)
    .bind(plan_json)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(SavedPlan {
        id,
        title: req.title.trim().to_string(),
        budget_krw: req.budget_krw,
        people: req.people,
        items: req.items.clone(),
        owned_ingredient_ids: req.owned_ingredient_ids.clone(),
        created_at: now,
    })
}

pub async fn delete_saved_plan(
    pool: &SqlitePool,
    user_key: &str,
    plan_id: &str,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM saved_plans WHERE id = ? AND user_key = ?")
        .bind(plan_id)
        .bind(user_key)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn create_shared_plan(
    pool: &SqlitePool,
    snapshot: &SharedPlanSnapshot,
) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(snapshot).unwrap_or_else(|_| "{}".to_string());
    sqlx::query(
        r#"
        INSERT INTO shared_plans (share_code, title, summary_json, expires_at, view_count, created_at)
        VALUES (?, ?, ?, ?, 0, ?)
        "#,
    )
    .bind(&snapshot.share_code)
    .bind(&snapshot.title)
    .bind(json)
    .bind(&snapshot.expires_at)
    .bind(&snapshot.created_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_shared_plan(
    pool: &SqlitePool,
    share_code: &str,
    increment_view: bool,
) -> Result<Option<SharedPlanSnapshot>, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    if increment_view {
        sqlx::query(
            "UPDATE shared_plans SET view_count = view_count + 1 WHERE share_code = ? AND expires_at > ?",
        )
        .bind(share_code)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    let row = sqlx::query(
        "SELECT summary_json, view_count FROM shared_plans WHERE share_code = ? AND expires_at > ?",
    )
    .bind(share_code)
    .bind(&now)
    .fetch_optional(pool)
    .await?;

    let Some(r) = row else {
        return Ok(None);
    };

    let json_str: String = r.get("summary_json");
    let view_count: i64 = r.get("view_count");
    let mut snapshot: SharedPlanSnapshot = match serde_json::from_str(&json_str) {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    snapshot.view_count = view_count;
    Ok(Some(snapshot))
}

pub async fn increment_affiliate_click(
    pool: &SqlitePool,
    item_key: &str,
    item_type: &str,
) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
        INSERT INTO affiliate_clicks (item_key, item_type, click_count, updated_at)
        VALUES (?, ?, 1, ?)
        ON CONFLICT(item_key) DO UPDATE SET
            click_count = click_count + 1,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(item_key)
    .bind(item_type)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn top_affiliate_clicks(pool: &SqlitePool) -> Result<Vec<ClickStat>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT item_key, item_type, click_count
        FROM affiliate_clicks
        ORDER BY click_count DESC
        LIMIT 20
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| ClickStat {
            item_key: r.get("item_key"),
            item_type: r.get("item_type"),
            click_count: r.get("click_count"),
        })
        .collect())
}

pub mod prices;
pub use prices::*;

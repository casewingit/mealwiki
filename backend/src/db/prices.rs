use sqlx::{sqlite::SqliteRow, Row, SqlitePool};
use std::collections::HashMap;
#[derive(Clone, Debug, serde::Serialize)]
pub struct CoupangPriceRow {
    pub cache_key: String,
    pub slug: String,
    pub side: String,
    pub keyword: String,
    pub product_id: Option<i64>,
    pub product_name: String,
    pub product_price: i64,
    pub weight_g: Option<i64>,
    pub unit_price_100g: Option<i64>,
    pub product_image: String,
    pub product_url: String,
    pub is_rocket: bool,
    pub is_free_shipping: bool,
    pub fetched_at: String,
}
pub type Prices = HashMap<String, CoupangPriceRow>;
fn decode(r: SqliteRow) -> Result<(String, CoupangPriceRow), sqlx::Error> {
    macro_rules! row {($($k:ident),+)=>{CoupangPriceRow{$($k:r.try_get(stringify!($k))?,)+}}}
    let p = row!(
        cache_key,
        slug,
        side,
        keyword,
        product_id,
        product_name,
        product_price,
        weight_g,
        unit_price_100g,
        product_image,
        product_url,
        is_rocket,
        is_free_shipping,
        fetched_at
    );
    Ok((p.cache_key.clone(), p))
}
pub async fn load_all_coupang_prices(pool: &SqlitePool) -> Result<Prices, sqlx::Error> {
    sqlx::query("SELECT * FROM coupang_price_cache")
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(decode)
        .collect()
}
pub async fn load_coupang_prices_for_slug(
    pool: &SqlitePool,
    slug: &str,
) -> Result<Prices, sqlx::Error> {
    sqlx::query("SELECT * FROM coupang_price_cache WHERE slug=?")
        .bind(slug)
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(decode)
        .collect()
}
pub async fn upsert_coupang_price(
    pool: &SqlitePool,
    r: &CoupangPriceRow,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT OR REPLACE INTO coupang_price_cache (cache_key,slug,side,keyword,product_id,product_name,product_price,weight_g,unit_price_100g,product_image,product_url,is_rocket,is_free_shipping,fetched_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)").bind(&r.cache_key).bind(&r.slug).bind(&r.side).bind(&r.keyword).bind(r.product_id).bind(&r.product_name).bind(r.product_price).bind(r.weight_g).bind(r.unit_price_100g).bind(&r.product_image).bind(&r.product_url).bind(r.is_rocket).bind(r.is_free_shipping).bind(&r.fetched_at).execute(pool).await?;
    Ok(())
}

pub async fn upsert_coupang_stock_status(
    pool: &SqlitePool,
    slug: &str,
    side: &str,
    stock_status: &str,
    miss_streak: i64,
    checked_at: &str,
) -> Result<(), sqlx::Error> {
    let key = format!("{slug}:{side}");
    sqlx::query(
        "INSERT OR REPLACE INTO coupang_stock_status (cache_key,slug,side,stock_status,miss_streak,checked_at) VALUES (?,?,?,?,?,?)",
    )
    .bind(&key)
    .bind(slug)
    .bind(side)
    .bind(stock_status)
    .bind(miss_streak)
    .bind(checked_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn sync_stock_status_from_slots(
    pool: &SqlitePool,
    cfg: &serde_json::Value,
) -> Result<usize, sqlx::Error> {
    let checked_at = cfg["stock_checked_at"]
        .as_str()
        .or_else(|| cfg["updated_at"].as_str())
        .unwrap_or("");
    if checked_at.is_empty() {
        return Ok(0);
    }
    let mut count = 0usize;
    for (kind, sides) in [("twins", &["pb", "nb"][..]), ("bulk", &["bulk"][..])] {
        let Some(map) = cfg[kind].as_object() else {
            continue;
        };
        for (slug, slot) in map {
            for side in sides {
                let prefix = if *side == "bulk" {
                    String::new()
                } else {
                    format!("{side}_")
                };
                let status = slot[format!("{prefix}stock_status")].as_str().unwrap_or("");
                if status.is_empty() {
                    continue;
                }
                let streak = slot[format!("{prefix}miss_streak")].as_i64().unwrap_or(0);
                upsert_coupang_stock_status(pool, slug, side, status, streak, checked_at).await?;
                count += 1;
            }
        }
    }
    Ok(count)
}

mod affiliates;
mod auth;
mod catalog;
mod config;
mod db;
mod models;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{
    extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::{NaiveDate, Utc};
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use tokio::sync::Mutex;
use tower_http::{compression::CompressionLayer, services::ServeDir, trace::TraceLayer};
use tracing::{error, info, warn};

use crate::affiliates::load_affiliates;
use crate::auth::{
    build_google_authorize_url, build_oauth_state_cookie, build_session_cookie,
    clear_oauth_state_cookie, clear_session_cookie, constant_time_eq, derive_user_key,
    exchange_google_code_for_profile, extract_cookie, generate_oauth_pair, hash_session_token,
    OAuthStateStore, OAUTH_STATE_COOKIE_NAME, SESSION_COOKIE_NAME, SESSION_TTL_DAYS,
};
use crate::catalog::Catalog;
use crate::config::AppConfig;
use crate::models::{
    AuthUserView, CalculateRequest, CreateLedgerEntryRequest, CreateSavedPlanRequest,
    CreateShareRequest, FridgeRequest, ImportLedgerRequest, LedgerSummaryResponse,
    RecommendRequest, SharedPlanSnapshot, TrackClickRequest, UpdateAccountRequest,
};

struct RateLimiter {
    hits: HashMap<String, Vec<Instant>>,
}

impl RateLimiter {
    fn new() -> Self {
        Self {
            hits: HashMap::new(),
        }
    }

    fn check(&mut self, key: &str, max_hits: usize, window: Duration) -> bool {
        let now = Instant::now();
        if self.hits.len() > 5000 {
            self.hits
                .retain(|_, v| v.last().map(|t| now.duration_since(*t) < window).unwrap_or(false));
        }
        let entry = self.hits.entry(key.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < window);
        if entry.len() >= max_hits {
            return false;
        }
        entry.push(now);
        true
    }
}

struct AppState {
    cfg: AppConfig,
    pool: SqlitePool,
    catalog: Catalog,
    http: Client,
    oauth_states: Mutex<OAuthStateStore>,
    rate_limiter: Mutex<RateLimiter>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "mealwiki_backend=info,tower_http=info".into()),
        )
        .init();

    let cfg = AppConfig::from_env();
    let pool = db::init_pool(&cfg.database_path)
        .await
        .expect("Failed to initialize SQLite database");

    let http = Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("Failed to build HTTP client");

    let state = Arc::new(AppState {
        cfg: cfg.clone(),
        pool: pool.clone(),
        catalog: Catalog::build(),
        http,
        oauth_states: Mutex::new(OAuthStateStore::new()),
        rate_limiter: Mutex::new(RateLimiter::new()),
    });

    // Periodic cleanup of expired sessions & expired share snapshots
    let cleanup_pool = pool.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(6 * 3600));
        loop {
            interval.tick().await;
            if let Err(err) = db::cleanup_expired(&cleanup_pool).await {
                warn!("Expired record cleanup failed: {}", err);
            }
        }
    });

    let app = build_app(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.app_port));
    info!(
        "MealWiki backend listening on http://{} (public_base_url={}, google_oauth={})",
        addr,
        cfg.public_base_url,
        cfg.google_oauth_enabled()
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("Server error");
}

fn build_app(state: Arc<AppState>) -> Router {
    let assets_dir = state.cfg.static_dir.join("assets");

    Router::new()
        // Health & public API
        .route("/api/health", get(health_handler))
        .route("/api/bootstrap", get(bootstrap_handler))
        .route("/api/calculate", post(calculate_handler))
        .route("/api/recommend", post(recommend_handler))
        .route("/api/fridge", post(fridge_handler))
        .route("/api/clicks", post(track_click_handler))
        // Share snapshots (no login needed)
        .route("/api/share", post(create_share_handler))
        .route("/api/share/{code}", get(get_share_handler))
        // Auth & account
        .route("/api/auth/me", get(auth_me_handler))
        .route("/api/auth/google/start", get(google_start_handler))
        .route("/api/auth/google/callback", get(google_callback_handler))
        .route("/api/auth/logout", post(logout_handler))
        .route(
            "/api/account",
            put(update_account_handler).delete(delete_account_handler),
        )
        // Cooking ledger & saved plans (authenticated cloud sync)
        .route(
            "/api/ledger",
            get(list_ledger_handler).post(create_ledger_handler),
        )
        .route("/api/ledger/import", post(import_ledger_handler))
        .route("/api/ledger/{id}", delete(delete_ledger_handler))
        .route(
            "/api/plans",
            get(list_plans_handler).post(create_plan_handler),
        )
        .route("/api/plans/{id}", delete(delete_plan_handler))
        // SEO, Crawler, Brand OG image, PWA assets
        .route("/robots.txt", get(robots_handler))
        .route("/sitemap.xml", get(sitemap_handler))
        .route("/llms.txt", get(llms_handler))
        .route("/ads.txt", get(ads_txt_handler))
        .route("/og-card.svg", get(og_card_handler))
        .route("/favicon.svg", get(favicon_handler))
        .route("/manifest.webmanifest", get(manifest_handler))
        // Static Vite assets
        .nest_service("/assets", ServeDir::new(assets_dir))
        // SSR meta-injected HTML routes (for KakaoTalk OG preview & SEO)
        .route("/", get(ssr_index_handler))
        .route("/menu/{id}", get(ssr_menu_handler))
        .route("/share/{code}", get(ssr_share_handler))
        .route("/ledger", get(ssr_index_handler))
        .route("/menus", get(ssr_index_handler))
        .route("/privacy", get(ssr_index_handler))
        .route("/about", get(ssr_index_handler))
        .fallback(get(ssr_index_handler))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            security_and_csrf_middleware,
        ))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn security_and_csrf_middleware(
    State(state): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    // CSRF protection for all mutating API endpoints
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    if path.starts_with("/api/")
        && !matches!(method, Method::GET | Method::HEAD | Method::OPTIONS)
    {
        if let Err(resp) = verify_csrf(&state.cfg, req.headers()) {
            return resp;
        }
    }

    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();

    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; \
             script-src 'self' https://t1.kakaocdn.net https://www.googletagmanager.com https://www.clarity.ms https://scripts.clarity.ms; \
             style-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net; \
             font-src 'self' https://cdn.jsdelivr.net data:; \
             img-src 'self' data: https:; \
             connect-src 'self' https://www.google-analytics.com https://region1.google-analytics.com https://analytics.google.com https://*.clarity.ms; \
             frame-src https://ads-partners.coupang.com; \
             frame-ancestors 'none'; \
             base-uri 'self'; \
             form-action 'self' https://accounts.google.com;",
        ),
    );
    if state.cfg.is_https {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }

    resp
}

fn verify_csrf(cfg: &AppConfig, headers: &HeaderMap) -> Result<(), Response> {
    // 1. Require custom header (prevents simple cross-site HTML form submissions)
    let xrw = headers
        .get("x-requested-with")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if xrw != "MealWiki" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "잘못된 요청 헤더입니다." })),
        )
            .into_response());
    }

    // 2. Verify Origin or Referer matches our public host (or localhost in dev)
    let allowed_host = url::Url::parse(&cfg.public_base_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string));

    let origin_header = headers
        .get(header::ORIGIN)
        .or_else(|| headers.get(header::REFERER))
        .and_then(|v| v.to_str().ok());

    if let Some(raw_origin) = origin_header {
        let parsed_host = url::Url::parse(raw_origin)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string));
        let is_local = matches!(parsed_host.as_deref(), Some("localhost") | Some("127.0.0.1"));
        let matches_public = parsed_host.is_some() && parsed_host == allowed_host;
        if !is_local && !matches_public {
            return Err((
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "허용되지 않은 출처(Origin)의 요청입니다." })),
            )
                .into_response());
        }
    }

    Ok(())
}

fn client_ip(headers: &HeaderMap, addr: SocketAddr) -> String {
    if let Some(cf_ip) = headers.get("cf-connecting-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = cf_ip.trim();
        if !trimmed.is_empty() && trimmed.len() <= 64 {
            return trimmed.to_string();
        }
    }
    addr.ip().to_string()
}

async fn check_rate_limit(
    state: &AppState,
    bucket: &str,
    ip: &str,
    max_hits: usize,
    window_secs: u64,
) -> Result<(), (StatusCode, Json<Value>)> {
    let key = format!("{bucket}:{ip}");
    let mut rl = state.rate_limiter.lock().await;
    if rl.check(&key, max_hits, Duration::from_secs(window_secs)) {
        Ok(())
    } else {
        Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "요청이 너무 많습니다. 잠시 후 다시 시도해 주세요." })),
        ))
    }
}

async fn current_user(state: &AppState, headers: &HeaderMap) -> Option<db::UserRow> {
    let raw_token = extract_cookie(headers, SESSION_COOKIE_NAME)?;
    let hash = hash_session_token(&raw_token);
    db::find_user_by_session_hash(&state.pool, &hash)
        .await
        .ok()
        .flatten()
}

async fn health_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let db_ok = sqlx::query("SELECT 1").execute(&state.pool).await.is_ok();
    if db_ok {
        (StatusCode::OK, Json(json!({ "status": "ok", "service": "mealwiki" })))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "degraded" })),
        )
    }
}

async fn bootstrap_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let affiliates = load_affiliates(&state.cfg.affiliates_path);
    let user = current_user(&state, &headers).await;
    let popular = db::top_affiliate_clicks(&state.pool)
        .await
        .unwrap_or_default();

    let auth_view = AuthUserView {
        authenticated: user.is_some(),
        google_oauth_enabled: state.cfg.google_oauth_enabled(),
        nickname: user.as_ref().map(|u| u.nickname.clone()),
        avatar_url: user.as_ref().and_then(|u| u.avatar_url.clone()),
        email_masked: user.as_ref().and_then(|u| u.email_masked.clone()),
        monthly_budget: user.as_ref().map(|u| u.monthly_budget),
    };

    Json(json!({
        "brand": {
            "name": "밀위키 · MealWiki",
            "domain": state.cfg.public_base_url,
            "tagline": "예산 맞춤 밀프랩 계산기 · 밀키트 가격 비교 · 요리가계부",
            "kakao_js_key": state.cfg.kakao_js_key,
        },
        "analytics": {
            "ga4_measurement_id": state.cfg.ga4_measurement_id,
            "clarity_project_id": state.cfg.clarity_project_id,
        },
        "auth": auth_view,
        "affiliates": {
            "price_updated_at": affiliates.price_updated_at,
            "coupang_disclosure": affiliates.coupang_disclosure,
            "coupang_banner": affiliates.coupang_banner,
            "kitchen_essentials": affiliates.kitchen_essentials,
        },
        "menus": state.catalog.menus,
        "ingredients": state.catalog.ingredients,
        "presets": state.catalog.presets,
        "popular_clicks": popular,
    }))
}

async fn calculate_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<CalculateRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "calc", &ip, 120, 60).await {
        return err.into_response();
    }

    let affiliates = load_affiliates(&state.cfg.affiliates_path);
    match state.catalog.calculate(&req, &affiliates) {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn recommend_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<RecommendRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "recommend", &ip, 60, 60).await {
        return err.into_response();
    }

    let affiliates = load_affiliates(&state.cfg.affiliates_path);
    match state.catalog.recommend(&req, &affiliates) {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn fridge_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<FridgeRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "fridge", &ip, 90, 60).await {
        return err.into_response();
    }

    let affiliates = load_affiliates(&state.cfg.affiliates_path);
    match state.catalog.match_fridge(&req, &affiliates) {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn auth_me_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let user = current_user(&state, &headers).await;
    Json(AuthUserView {
        authenticated: user.is_some(),
        google_oauth_enabled: state.cfg.google_oauth_enabled(),
        nickname: user.as_ref().map(|u| u.nickname.clone()),
        avatar_url: user.as_ref().and_then(|u| u.avatar_url.clone()),
        email_masked: user.as_ref().and_then(|u| u.email_masked.clone()),
        monthly_budget: user.as_ref().map(|u| u.monthly_budget),
    })
}

async fn google_start_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "oauth_start", &ip, 20, 60).await {
        return err.into_response();
    }

    if !state.cfg.google_oauth_enabled() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "error": "Google 로그인이 아직 서버에 설정되지 않았습니다. 비로그인 로컬 모드로 바로 이용하실 수 있습니다."
            })),
        )
            .into_response();
    }

    let (oauth_state, code_verifier, code_challenge) = generate_oauth_pair();
    let authorize_url = match build_google_authorize_url(&state.cfg, &oauth_state, &code_challenge)
    {
        Ok(u) => u,
        Err(msg) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": msg })))
                .into_response()
        }
    };

    state
        .oauth_states
        .lock()
        .await
        .insert(oauth_state.clone(), code_verifier);

    let mut resp = Redirect::temporary(&authorize_url).into_response();
    let state_cookie = build_oauth_state_cookie(&oauth_state, state.cfg.is_https);
    if let Ok(val) = HeaderValue::from_str(&state_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}

#[derive(Deserialize)]
struct GoogleCallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

async fn google_callback_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<GoogleCallbackQuery>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "oauth_cb", &ip, 20, 60).await {
        return err.into_response();
    }

    let clear_state = clear_oauth_state_cookie(state.cfg.is_https);

    let redirect_error = |reason: &str| {
        let mut resp = Redirect::temporary(&format!("/?login_error={reason}")).into_response();
        if let Ok(val) = HeaderValue::from_str(&clear_state) {
            resp.headers_mut().append(header::SET_COOKIE, val);
        }
        resp
    };

    if q.error.is_some() {
        return redirect_error("cancelled");
    }

    let (Some(code), Some(returned_state)) = (q.code, q.state) else {
        return redirect_error("invalid_params");
    };

    // Double-submit state check against HttpOnly cookie + single-use server map
    let Some(cookie_state) = extract_cookie(&headers, OAUTH_STATE_COOKIE_NAME) else {
        return redirect_error("state_missing");
    };
    if !constant_time_eq(&cookie_state, &returned_state) {
        return redirect_error("state_mismatch");
    }

    let Some(pending) = state.oauth_states.lock().await.take(&returned_state) else {
        return redirect_error("state_expired");
    };

    let profile = match exchange_google_code_for_profile(
        &state.http,
        &state.cfg,
        &code,
        &pending.code_verifier,
    )
    .await
    {
        Ok(p) => p,
        Err(err) => {
            warn!("Google OAuth exchange failed: {}", err);
            return redirect_error("oauth_failed");
        }
    };

    // Convert Google `sub` into irreversible HMAC-SHA256 key; raw sub & raw email are never persisted.
    let user_key = derive_user_key(&state.cfg.auth_pepper, &profile.sub);
    if let Err(err) = db::upsert_user(
        &state.pool,
        &user_key,
        profile.display_name.as_deref(),
        profile.avatar_url.as_deref(),
        profile.email_masked.as_deref(),
    )
    .await
    {
        error!("Failed to upsert user: {}", err);
        return redirect_error("db_error");
    }

    let raw_session = db::random_id(32);
    let session_hash = hash_session_token(&raw_session);
    if let Err(err) =
        db::create_session(&state.pool, &session_hash, &user_key, SESSION_TTL_DAYS).await
    {
        error!("Failed to create session: {}", err);
        return redirect_error("session_error");
    }

    let mut resp = Redirect::temporary("/ledger?login=ok").into_response();
    if let Ok(val) = HeaderValue::from_str(&clear_state) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    let session_cookie = build_session_cookie(&raw_session, state.cfg.is_https);
    if let Ok(val) = HeaderValue::from_str(&session_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}

async fn logout_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Some(raw_token) = extract_cookie(&headers, SESSION_COOKIE_NAME) {
        let hash = hash_session_token(&raw_token);
        let _ = db::delete_session(&state.pool, &hash).await;
    }

    let mut resp = (StatusCode::OK, Json(json!({ "ok": true }))).into_response();
    let clear = clear_session_cookie(state.cfg.is_https);
    if let Ok(val) = HeaderValue::from_str(&clear) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}

async fn update_account_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<UpdateAccountRequest>,
) -> impl IntoResponse {
    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    let nickname = match req.nickname {
        Some(n) => {
            let trimmed = n.trim().to_string();
            if trimmed.is_empty() || trimmed.chars().count() > 24 {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "닉네임은 1~24자 사이로 입력해 주세요." })),
                )
                    .into_response();
            }
            Some(trimmed)
        }
        None => None,
    };

    if let Some(b) = req.monthly_budget {
        if !(30_000..=5_000_000).contains(&b) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "월 식비 예산은 3만원~500만원 사이로 입력해 주세요." })),
            )
                .into_response();
        }
    }

    match db::update_user(&state.pool, &user.user_key, nickname.as_deref(), req.monthly_budget)
        .await
    {
        Ok(updated) => Json(AuthUserView {
            authenticated: true,
            google_oauth_enabled: state.cfg.google_oauth_enabled(),
            nickname: Some(updated.nickname),
            avatar_url: updated.avatar_url,
            email_masked: updated.email_masked,
            monthly_budget: Some(updated.monthly_budget),
        })
        .into_response(),
        Err(err) => {
            error!("Account update failed: {}", err);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "계정 설정 저장에 실패했습니다." })),
            )
                .into_response()
        }
    }
}

async fn delete_account_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    if let Err(err) = db::delete_user_permanently(&state.pool, &user.user_key).await {
        error!("Account deletion failed: {}", err);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "계정 삭제 처리 중 오류가 발생했습니다." })),
        )
            .into_response();
    }

    let mut resp = (StatusCode::OK, Json(json!({ "deleted": true }))).into_response();
    let clear = clear_session_cookie(state.cfg.is_https);
    if let Ok(val) = HeaderValue::from_str(&clear) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}

#[derive(Deserialize)]
struct LedgerQuery {
    month: Option<String>,
}

fn validate_month(raw: Option<&str>) -> String {
    if let Some(m) = raw {
        if m.len() == 7
            && m.as_bytes()[4] == b'-'
            && m[..4].chars().all(|c| c.is_ascii_digit())
            && m[5..].chars().all(|c| c.is_ascii_digit())
        {
            if let Ok(month_num) = m[5..].parse::<u32>() {
                if (1..=12).contains(&month_num) {
                    return m.to_string();
                }
            }
        }
    }
    Utc::now().format("%Y-%m").to_string()
}

fn validate_ledger_request(req: &CreateLedgerEntryRequest) -> Result<(), String> {
    if NaiveDate::parse_from_str(&req.entry_date, "%Y-%m-%d").is_err() {
        return Err("날짜 형식이 올바르지 않습니다 (YYYY-MM-DD).".to_string());
    }
    if !matches!(
        req.meal_slot.as_str(),
        "breakfast" | "lunch" | "dinner" | "prep"
    ) {
        return Err("유효하지 않은 식사 구분입니다.".to_string());
    }
    if !matches!(req.mode.as_str(), "mealprep" | "mealkit" | "homecook" | "eatout") {
        return Err("유효하지 않은 요리 방식입니다.".to_string());
    }
    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > 80 {
        return Err("메뉴 이름은 1~80자 사이로 입력해 주세요.".to_string());
    }
    if req.note.chars().count() > 200 {
        return Err("메모는 200자 이하로 입력해 주세요.".to_string());
    }
    if !(1..=40).contains(&req.servings) {
        return Err("끼니 수는 1~40 사이로 입력해 주세요.".to_string());
    }
    if !(0..=1_000_000).contains(&req.spent_krw) {
        return Err("지출 금액은 0~1,000,000원 사이로 입력해 주세요.".to_string());
    }
    if !(-500_000..=1_000_000).contains(&req.saved_krw) {
        return Err("절약 금액 범위가 올바르지 않습니다.".to_string());
    }
    Ok(())
}

async fn list_ledger_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<LedgerQuery>,
) -> impl IntoResponse {
    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "클라우드 요리가계부를 불러오려면 로그인이 필요합니다." })),
        )
            .into_response();
    };

    let month = validate_month(q.month.as_deref());
    match db::list_ledger_entries_for_month(&state.pool, &user.user_key, &month).await {
        Ok(entries) => {
            let total_spent = entries.iter().map(|e| e.spent_krw).sum();
            let total_saved = entries.iter().map(|e| e.saved_krw).sum();
            let meal_count = entries.iter().map(|e| e.servings).sum();
            let mealprep_count = entries.iter().filter(|e| e.mode == "mealprep").count() as i32;
            let mealkit_count = entries.iter().filter(|e| e.mode == "mealkit").count() as i32;
            Json(LedgerSummaryResponse {
                month,
                monthly_budget: user.monthly_budget,
                total_spent,
                total_saved,
                meal_count,
                mealprep_count,
                mealkit_count,
                entries,
            })
            .into_response()
        }
        Err(err) => {
            error!("List ledger failed: {}", err);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "요리가계부 조회에 실패했습니다." })),
            )
                .into_response()
        }
    }
}

async fn create_ledger_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<CreateLedgerEntryRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "ledger_write", &ip, 60, 60).await {
        return err.into_response();
    }

    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    if let Err(msg) = validate_ledger_request(&req) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
    }

    match db::create_ledger_entry(&state.pool, &user.user_key, &req).await {
        Ok(entry) => (StatusCode::CREATED, Json(entry)).into_response(),
        Err(err) => {
            error!("Create ledger entry failed: {}", err);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "기록 저장에 실패했습니다." })),
            )
                .into_response()
        }
    }
}

async fn import_ledger_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<ImportLedgerRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "ledger_import", &ip, 10, 60).await {
        return err.into_response();
    }

    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    if req.entries.len() > 100 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "한 번에 최대 100건까지만 가져올 수 있습니다." })),
        )
            .into_response();
    }

    let mut imported = 0usize;
    for entry in &req.entries {
        if validate_ledger_request(entry).is_ok()
            && db::create_ledger_entry(&state.pool, &user.user_key, entry)
                .await
                .is_ok()
        {
            imported += 1;
        }
    }

    Json(json!({ "imported": imported })).into_response()
}

async fn delete_ledger_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    match db::delete_ledger_entry(&state.pool, &user.user_key, &id).await {
        Ok(true) => (StatusCode::OK, Json(json!({ "deleted": true }))).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "해당 기록을 찾을 수 없습니다." })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "삭제 중 오류가 발생했습니다." })),
        )
            .into_response(),
    }
}

async fn list_plans_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    match db::list_saved_plans(&state.pool, &user.user_key).await {
        Ok(plans) => Json(json!({ "plans": plans })).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "저장된 플랜 조회 실패" })),
        )
            .into_response(),
    }
}

async fn create_plan_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<CreateSavedPlanRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "plan_write", &ip, 30, 60).await {
        return err.into_response();
    }

    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    if req.title.trim().is_empty() || req.title.chars().count() > 60 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "플랜 이름은 1~60자 사이로 입력해 주세요." })),
        )
            .into_response();
    }

    let calc_check = CalculateRequest {
        people: req.people,
        budget_krw: req.budget_krw,
        items: req.items.clone(),
        owned_ingredient_ids: req.owned_ingredient_ids.clone(),
    };
    let affiliates = load_affiliates(&state.cfg.affiliates_path);
    if let Err(msg) = state.catalog.calculate(&calc_check, &affiliates) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response();
    }

    match db::create_saved_plan(&state.pool, &user.user_key, &req).await {
        Ok(plan) => (StatusCode::CREATED, Json(plan)).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "플랜 저장에 실패했습니다." })),
        )
            .into_response(),
    }
}

async fn delete_plan_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let Some(user) = current_user(&state, &headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "로그인이 필요합니다." })),
        )
            .into_response();
    };

    match db::delete_saved_plan(&state.pool, &user.user_key, &id).await {
        Ok(true) => (StatusCode::OK, Json(json!({ "deleted": true }))).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "해당 플랜을 찾을 수 없습니다." })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "플랜 삭제에 실패했습니다." })),
        )
            .into_response(),
    }
}

async fn create_share_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<CreateShareRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "share_create", &ip, 20, 60).await {
        return err.into_response();
    }

    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > 60 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "공유 제목은 1~60자 사이로 입력해 주세요." })),
        )
            .into_response();
    }

    let calc_req = CalculateRequest {
        people: req.people,
        budget_krw: req.budget_krw,
        items: req.items.clone(),
        owned_ingredient_ids: req.owned_ingredient_ids.clone(),
    };
    let affiliates = load_affiliates(&state.cfg.affiliates_path);
    let calculation = match state.catalog.calculate(&calc_req, &affiliates) {
        Ok(c) => c,
        Err(msg) => {
            return (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
        }
    };

    let share_code = db::random_id(16);
    let now = Utc::now();
    let expires = now + chrono::Duration::days(30);

    let snapshot = SharedPlanSnapshot {
        share_code: share_code.clone(),
        title: title.to_string(),
        people: req.people,
        budget_krw: req.budget_krw,
        items: req.items,
        owned_ingredient_ids: req.owned_ingredient_ids,
        calculation,
        expires_at: expires.to_rfc3339(),
        view_count: 0,
        created_at: now.to_rfc3339(),
    };

    if let Err(err) = db::create_shared_plan(&state.pool, &snapshot).await {
        error!("Create share failed: {}", err);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "공유 링크 생성에 실패했습니다." })),
        )
            .into_response();
    }

    let share_url = format!("{}/share/{}", state.cfg.public_base_url, share_code);
    (
        StatusCode::CREATED,
        Json(json!({
            "share_code": share_code,
            "share_url": share_url,
            "expires_at": snapshot.expires_at,
        })),
    )
        .into_response()
}

async fn get_share_handler(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> impl IntoResponse {
    if code.len() > 64 || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "유효하지 않은 공유 코드입니다." })),
        )
            .into_response();
    }

    match db::get_shared_plan(&state.pool, &code, true).await {
        Ok(Some(snapshot)) => Json(snapshot).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "만료되었거나 존재하지 않는 공유 링크입니다." })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "공유 플랜 조회에 실패했습니다." })),
        )
            .into_response(),
    }
}

async fn track_click_handler(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<TrackClickRequest>,
) -> impl IntoResponse {
    let ip = client_ip(&headers, addr);
    if let Err(err) = check_rate_limit(&state, "clicks", &ip, 60, 60).await {
        return err.into_response();
    }

    if req.item_key.is_empty()
        || req.item_key.len() > 64
        || !req
            .item_key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || !matches!(
            req.item_type.as_str(),
            "ingredient" | "mealkit" | "essential"
        )
    {
        return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false }))).into_response();
    }

    let _ = db::increment_affiliate_click(&state.pool, &req.item_key, &req.item_type).await;
    (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
}

async fn robots_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let body = format!(
        "User-agent: *\nAllow: /\nDisallow: /api/\nSitemap: {}/sitemap.xml\n",
        state.cfg.public_base_url
    );
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        body,
    )
}

async fn sitemap_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let base = &state.cfg.public_base_url;
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let mut urls = format!(
        "  <url><loc>{base}/</loc><lastmod>{today}</lastmod><priority>1.0</priority></url>\n\
         <url><loc>{base}/menus</loc><lastmod>{today}</lastmod><priority>0.9</priority></url>\n\
         <url><loc>{base}/ledger</loc><lastmod>{today}</lastmod><priority>0.8</priority></url>\n\
         <url><loc>{base}/about</loc><lastmod>{today}</lastmod><priority>0.5</priority></url>\n\
         <url><loc>{base}/privacy</loc><lastmod>{today}</lastmod><priority>0.5</priority></url>\n"
    );
    for menu in &state.catalog.menus {
        urls.push_str(&format!(
            "  <url><loc>{base}/menu/{}</loc><lastmod>{today}</lastmod><priority>0.85</priority></url>\n",
            escape_html(&menu.id)
        ));
    }

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
{urls}</urlset>"#
    );
    (
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        xml,
    )
}

async fn llms_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let base = &state.cfg.public_base_url;
    let mut lines = vec![
        "# 밀위키 (MealWiki)".to_string(),
        String::new(),
        "> 몇 끼를 만들지 선택하면 재료 그램 수를 실제 판매 단위(팩/봉)로 환산하고, 같은 메뉴 밀키트·배달 가격과 1끼 단가를 나란히 비교해 주는 한국어 밀프랩 계산기 및 요리가계부 서비스.".to_string(),
        String::new(),
        "## 주요 페이지".to_string(),
        String::new(),
        format!("- [홈 · 밀프랩 계산기]({base}/): 인분·끼니 수별 재료 장보기 단위 환산 및 밀키트 비교"),
        format!("- [전체 메뉴 목록]({base}/menus): 밀프랩·자취 요리 메뉴별 단가와 영양 정보"),
        format!("- [요리가계부]({base}/ledger): 직접 요리 기록 및 절약액 누적 관리"),
        format!("- [서비스 소개]({base}/about): 밀위키 계산 기준 및 안내"),
        format!("- [개인정보처리방침]({base}/privacy): 저장 항목, 분석 도구 및 제휴 안내"),
        format!("- [사이트맵]({base}/sitemap.xml): 크롤러용 전체 공개 URL 목록"),
        String::new(),
        "## 메뉴별 밀프랩 계산 · 밀키트 비교".to_string(),
        String::new(),
    ];

    for menu in &state.catalog.menus {
        lines.push(format!(
            "- [{}]({base}/menu/{}): {} (조리 약 {}분, 1끼 약 {}kcal, 단백질 {}g)",
            menu.name,
            menu.id,
            menu.subtitle,
            menu.cook_time_min,
            menu.kcal_per_serving,
            menu.protein_g_per_serving
        ));
    }
    lines.push(String::new());

    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        lines.join("\n"),
    )
}

async fn ads_txt_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    if state.cfg.ads_txt_content.trim().is_empty() {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    }
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        state.cfg.ads_txt_content.clone(),
    )
        .into_response()
}

async fn og_card_handler() -> impl IntoResponse {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#ECFDF5"/>
      <stop offset="100%" stop-color="#F0FDF4"/>
    </linearGradient>
  </defs>
  <rect width="1200" height="630" fill="url(#bg)"/>
  <rect x="64" y="64" width="1072" height="502" rx="32" fill="#FFFFFF" stroke="#D1FAE5" stroke-width="2"/>
  <rect x="112" y="118" width="190" height="44" rx="22" fill="#0F766E"/>
  <text x="207" y="147" text-anchor="middle" font-family="sans-serif" font-size="22" font-weight="700" fill="#FFFFFF">MEALWIKI</text>
  <text x="112" y="255" font-family="sans-serif" font-size="60" font-weight="800" fill="#191F28">밀프랩 계산기 &amp; 밀키트 비교</text>
  <text x="112" y="330" font-family="sans-serif" font-size="32" font-weight="500" fill="#4E5968">몇 끼 만들지 → 쿠팡 구매 단위 환산 → 요리가계부까지 한 번에</text>
  <rect x="112" y="405" width="300" height="84" rx="18" fill="#F2F4F6"/>
  <text x="140" y="442" font-family="sans-serif" font-size="20" fill="#6B7684">재료 그램 → 실제 팩 환산</text>
  <text x="140" y="472" font-family="sans-serif" font-size="24" font-weight="700" fill="#0F766E">최저가 장보기 계산</text>
  <rect x="438" y="405" width="300" height="84" rx="18" fill="#FFFBEB"/>
  <text x="466" y="442" font-family="sans-serif" font-size="20" fill="#92400E">밀키트 vs 직접 만들기</text>
  <text x="466" y="472" font-family="sans-serif" font-size="24" font-weight="700" fill="#B45309">1끼 단가·절약액 비교</text>
  <rect x="764" y="405" width="310" height="84" rx="18" fill="#F2F4F6"/>
  <text x="792" y="442" font-family="sans-serif" font-size="20" fill="#6B7684">mealwiki.wingcraft.co</text>
  <text x="792" y="472" font-family="sans-serif" font-size="24" font-weight="700" fill="#191F28">식단 캘린더 · 카톡 공유</text>
</svg>"##;
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        svg,
    )
}

async fn favicon_handler() -> impl IntoResponse {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect width="64" height="64" rx="16" fill="#0F766E"/>
  <text x="32" y="41" text-anchor="middle" font-family="sans-serif" font-size="24" font-weight="800" fill="#FFFFFF">MW</text>
</svg>"##;
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=604800"),
        ],
        svg,
    )
}

async fn manifest_handler() -> impl IntoResponse {
    let body = json!({
        "name": "밀위키 · MealWiki",
        "short_name": "밀위키",
        "description": "예산 맞춤 밀프랩 계산기 · 밀키트 가격 비교 · 요리가계부",
        "start_url": "/",
        "display": "standalone",
        "background_color": "#ffffff",
        "theme_color": "#0F766E",
        "icons": [
            {
                "src": "/favicon.svg",
                "sizes": "any",
                "type": "image/svg+xml",
                "purpose": "any maskable"
            }
        ]
    });
    (
        [
            (header::CONTENT_TYPE, "application/manifest+json; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        body.to_string(),
    )
}

async fn ssr_index_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    render_html_with_meta(
        &state.cfg,
        "밀위키 · MealWiki — 예산 맞춤 밀프랩 계산기 · 밀키트 가격 비교 · 요리가계부",
        "몇 끼를 만들지 선택하면 재료 그램 수를 쿠팡 실제 판매 단위(팩/봉)로 환산하고, 같은 메뉴 밀키트 가격과 나란히 비교해 주는 무료 장보기·요리가계부 도구입니다.",
        &format!("{}/", state.cfg.public_base_url),
    )
}

async fn ssr_menu_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if let Some(menu) = state.catalog.menus_by_id.get(&id) {
        let title = format!(
            "{} 밀프랩 장보기 계산 · 밀키트 가격 비교 | 밀위키",
            menu.name
        );
        let desc = format!(
            "{} — 조리 {}분, 1인분 약 {}kcal(단백질 {}g). 직접 만들기 재료 팩 환산 vs {}({}원/{}인분) 가격을 한눈에 비교해 보세요.",
            menu.subtitle,
            menu.cook_time_min,
            menu.kcal_per_serving,
            menu.protein_g_per_serving,
            menu.mealkit.name,
            format_krw(menu.mealkit.price),
            menu.mealkit.servings
        );
        let url = format!("{}/menu/{}", state.cfg.public_base_url, menu.id);
        render_html_with_meta(&state.cfg, &title, &desc, &url)
    } else {
        render_html_with_meta(
            &state.cfg,
            "밀위키 · MealWiki — 밀프랩 계산기 & 밀키트 비교",
            "예산에 맞춘 밀프랩 장보기 계산과 밀키트 가격 비교.",
            &format!("{}/", state.cfg.public_base_url),
        )
    }
}

async fn ssr_share_handler(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> impl IntoResponse {
    if let Ok(Some(snap)) = db::get_shared_plan(&state.pool, &code, false).await {
        let title = format!("{} — 밀위키 장보기 리스트 공유", snap.title);
        let desc = format!(
            "총 {}끼 · 직접 장보기 {}원 (1끼 {}원) · 밀키트 대비 {}원, 배달 대비 {}원 절약!",
            snap.calculation.total_servings,
            format_krw(snap.calculation.total_diy_cost),
            format_krw(snap.calculation.diy_per_serving),
            format_krw(snap.calculation.savings_vs_mealkit.max(0)),
            format_krw(snap.calculation.savings_vs_delivery.max(0)),
        );
        let url = format!("{}/share/{}", state.cfg.public_base_url, snap.share_code);
        return render_html_with_meta(&state.cfg, &title, &desc, &url);
    }

    render_html_with_meta(
        &state.cfg,
        "공유된 밀프랩 장보기 리스트 | 밀위키",
        "밀위키에서 공유된 예산 맞춤 밀프랩 장보기 리스트입니다.",
        &format!("{}/", state.cfg.public_base_url),
    )
}

fn render_html_with_meta(
    cfg: &AppConfig,
    title: &str,
    description: &str,
    canonical_url: &str,
) -> Response {
    let index_path = cfg.static_dir.join("index.html");
    let template = std::fs::read_to_string(&index_path).unwrap_or_else(|_| {
        r#"<!doctype html><html lang="ko"><head><meta charset="UTF-8"/><meta name="viewport" content="width=device-width,initial-scale=1.0"/><title>MealWiki</title><!--META_TAGS--></head><body><div id="root">프론트엔드 빌드가 필요합니다.</div></body></html>"#.to_string()
    });

    let og_image = format!("{}/og-card.svg", cfg.public_base_url);
    let safe_title = escape_html(title);
    let safe_desc = escape_html(description);
    let safe_url = escape_html(canonical_url);
    let safe_img = escape_html(&og_image);

    let meta_block = format!(
        r##"<title>{safe_title}</title>
    <meta name="description" content="{safe_desc}" />
    <meta name="theme-color" content="#0F766E" />
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <link rel="manifest" href="/manifest.webmanifest" />
    <link rel="canonical" href="{safe_url}" />
    <meta property="og:type" content="website" />
    <meta property="og:site_name" content="밀위키 · MealWiki" />
    <meta property="og:title" content="{safe_title}" />
    <meta property="og:description" content="{safe_desc}" />
    <meta property="og:url" content="{safe_url}" />
    <meta property="og:image" content="{safe_img}" />
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content="{safe_title}" />
    <meta name="twitter:description" content="{safe_desc}" />
    <meta name="naver-site-verification" content="cd831fe999fbd08152df5020bfd74e9acc4e0240" />"##
    );

    let html = if template.contains("<!--META_TAGS-->") {
        template.replace("<!--META_TAGS-->", &meta_block)
    } else {
        template.replace("</head>", &format!("{meta_block}\n</head>"))
    };

    Html(html).into_response()
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn format_krw(amount: i32) -> String {
    let s = amount.abs().to_string();
    let mut out = String::new();
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if amount < 0 {
        format!("-{formatted}")
    } else {
        formatted
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn test_app() -> (Router, Arc<AppState>, std::path::PathBuf) {
        let db_path = std::env::temp_dir().join(format!("mw_test_{}.db", db::random_id(8)));
        let cfg = AppConfig {
            app_port: 8000,
            public_base_url: "https://mealwiki.wingcraft.co".to_string(),
            is_https: true,
            database_path: db_path.clone(),
            static_dir: std::path::PathBuf::from("../frontend/dist"),
            affiliates_path: std::path::PathBuf::from("../config/affiliates.json"),
            auth_pepper: "a".repeat(64),
            google_client_id: None,
            google_client_secret: None,
            kakao_js_key: None,
            ga4_measurement_id: Some("G-TEST12345".to_string()),
            clarity_project_id: Some("clarity123".to_string()),
            ads_txt_content: String::new(),
        };
        let pool = db::init_pool(&cfg.database_path).await.unwrap();
        let state = Arc::new(AppState {
            cfg,
            pool,
            catalog: Catalog::build(),
            http: Client::new(),
            oauth_states: Mutex::new(OAuthStateStore::new()),
            rate_limiter: Mutex::new(RateLimiter::new()),
        });
        let router = build_app(state.clone());
        (router, state, db_path)
    }

    fn with_conn_info(mut req: HttpRequest<Body>) -> HttpRequest<Body> {
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 45678))));
        req
    }

    #[tokio::test]
    async fn full_api_security_and_ssr_flow() {
        let (app, state, db_path) = test_app().await;

        // 1. Health + Security headers (CSP, HSTS, X-Frame-Options, nosniff)
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers().get("x-frame-options").unwrap(), "DENY");
        assert_eq!(
            resp.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        let csp = resp
            .headers()
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap();
        assert!(csp.contains("googletagmanager.com"));
        assert!(csp.contains("clarity.ms"));
        assert!(resp.headers().get("strict-transport-security").is_some());

        // 2. Bootstrap returns 15 menus + GA4/Clarity IDs
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .uri("/api/bootstrap")
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let boot: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(boot["menus"].as_array().unwrap().len(), 15);
        assert_eq!(boot["analytics"]["ga4_measurement_id"], "G-TEST12345");
        assert_eq!(boot["analytics"]["clarity_project_id"], "clarity123");

        // 3. CSRF middleware blocks POST without X-Requested-With
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/calculate")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"people":1,"budget_krw":30000,"items":[{"menu_id":"chicken-rice-bowl","servings":5}]}"#))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        // 4. Calculate works with valid CSRF headers
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/calculate")
                    .header("content-type", "application/json")
                    .header("x-requested-with", "MealWiki")
                    .header("origin", "https://mealwiki.wingcraft.co")
                    .body(Body::from(
                        r#"{"people":1,"budget_krw":32000,"items":[{"menu_id":"chicken-rice-bowl","servings":3},{"menu_id":"pasta-aglio-chicken","servings":2}],"owned_ingredient_ids":["rice"]}"#,
                    ))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let calc: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(calc["total_servings"], 5);
        assert!(calc["owned_savings"].as_i64().unwrap() > 0);

        // 4b. Smart Budget Auto-Recommend works
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/recommend")
                    .header("content-type", "application/json")
                    .header("x-requested-with", "MealWiki")
                    .header("origin", "https://mealwiki.wingcraft.co")
                    .body(Body::from(
                        r#"{"people":1,"target_servings":6,"budget_krw":35000,"tag":"전체","owned_ingredient_ids":["rice","soy-sauce"]}"#,
                    ))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let rec: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(!rec["recommendations"].as_array().unwrap().is_empty());

        // 4c. Fridge matcher works
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/fridge")
                    .header("content-type", "application/json")
                    .header("x-requested-with", "MealWiki")
                    .header("origin", "https://mealwiki.wingcraft.co")
                    .body(Body::from(
                        r#"{"owned_ingredient_ids":["eggs","onion","rice","soy-sauce"],"servings":3}"#,
                    ))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let fr: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(!fr["matches"].as_array().unwrap().is_empty());

        // 5. Create share snapshot & verify SSR OG tags on /share/{code}
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/share")
                    .header("content-type", "application/json")
                    .header("x-requested-with", "MealWiki")
                    .header("origin", "https://mealwiki.wingcraft.co")
                    .body(Body::from(
                        r#"{"title":"자취 5끼 테스트","people":1,"budget_krw":32000,"items":[{"menu_id":"chicken-rice-bowl","servings":5}]}"#,
                    ))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let sh: Value = serde_json::from_slice(&bytes).unwrap();
        let code = sh["share_code"].as_str().unwrap().to_string();

        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .uri(format!("/share/{code}"))
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let html = String::from_utf8(
            resp.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(html.contains("자취 5끼 테스트"));
        assert!(html.contains("property=\"og:title\""));

        // 5b. llms.txt returns plain-text directory of public pages and menus
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .uri("/llms.txt")
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8"
        );
        let llms = String::from_utf8(
            resp.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(llms.contains("# 밀위키 (MealWiki)"));
        assert!(llms.contains("/menu/chicken-rice-bowl"));

        // 6. Unauthenticated ledger returns 401
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .uri("/api/ledger")
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        // 7. Authenticated user ledger create + permanent account erasure cascade
        let user_key = derive_user_key(&state.cfg.auth_pepper, "test-google-sub");
        db::upsert_user(
            &state.pool,
            &user_key,
            Some("테스트 셰프"),
            Some("https://lh3.googleusercontent.com/a/example"),
            Some("te***@gmail.com"),
        )
        .await
        .unwrap();
        let raw_tok = db::random_id(32);
        db::create_session(&state.pool, &hash_session_token(&raw_tok), &user_key, 14)
            .await
            .unwrap();
        let cookie_hdr = format!("{SESSION_COOKIE_NAME}={raw_tok}");

        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/ledger")
                    .header("content-type", "application/json")
                    .header("x-requested-with", "MealWiki")
                    .header("origin", "https://mealwiki.wingcraft.co")
                    .header("cookie", &cookie_hdr)
                    .body(Body::from(
                        r#"{"entry_date":"2026-12-01","meal_slot":"prep","title":"닭가슴살 덮밥 5끼","menu_id":"chicken-rice-bowl","mode":"mealprep","servings":5,"spent_krw":18000,"saved_krw":39500,"note":"테스트"}"#,
                    ))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);

        // Permanent deletion wipes user, session, and ledger via ON DELETE CASCADE
        let resp = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .method("DELETE")
                    .uri("/api/account")
                    .header("x-requested-with", "MealWiki")
                    .header("origin", "https://mealwiki.wingcraft.co")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert!(db::get_user(&state.pool, &user_key).await.unwrap().is_none());

        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_file(format!("{}-wal", db_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", db_path.display()));
    }
}

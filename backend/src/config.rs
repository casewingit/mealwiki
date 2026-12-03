use std::path::PathBuf;

use rand::RngCore;
use tracing::warn;

#[derive(Clone)]
pub struct AppConfig {
    pub coupang_access_key: Option<String>,
    pub coupang_secret_key: Option<String>,
    pub coupang_sub_id: String,
    pub app_port: u16,
    pub public_base_url: String,
    pub is_https: bool,
    pub database_path: PathBuf,
    pub static_dir: PathBuf,
    pub affiliates_path: PathBuf,
    pub auth_pepper: String,
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub kakao_js_key: Option<String>,
    pub ga4_measurement_id: Option<String>,
    pub clarity_project_id: Option<String>,
    pub ads_txt_content: String,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let app_port = std::env::var("APP_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8000);

        let public_base_url = std::env::var("PUBLIC_BASE_URL")
            .unwrap_or_else(|_| "https://mealwiki.wingcraft.co".to_string())
            .trim_end_matches('/')
            .to_string();

        let is_https = public_base_url.starts_with("https://");

        let database_path = PathBuf::from(
            std::env::var("DATABASE_PATH").unwrap_or_else(|_| "./data/mealwiki.db".to_string()),
        );

        let static_dir = PathBuf::from(
            std::env::var("MEALWIKI_STATIC_DIR")
                .unwrap_or_else(|_| "../frontend/dist".to_string()),
        );

        let affiliates_path = PathBuf::from(
            std::env::var("MEALWIKI_AFFILIATES_PATH")
                .unwrap_or_else(|_| "../config/affiliates.json".to_string()),
        );

        let auth_pepper = match std::env::var("AUTH_PEPPER") {
            Ok(v) if v.trim().len() >= 32 && !v.contains("CHANGE_ME") => v.trim().to_string(),
            _ => {
                // Generate an ephemeral cryptographically random pepper if unset so we never
                // use a weak hardcoded secret, while warning operators to persist AUTH_PEPPER.
                let mut bytes = [0u8; 32];
                rand::rngs::OsRng.fill_bytes(&mut bytes);
                warn!("AUTH_PEPPER is unset or too short (<32 chars). Using ephemeral random pepper; set AUTH_PEPPER in .env to keep user logins persistent across restarts.");
                hex::encode(bytes)
            }
        };

        let google_client_id = non_empty_env("GOOGLE_CLIENT_ID");
        let google_client_secret = non_empty_env("GOOGLE_CLIENT_SECRET");
        let kakao_js_key = non_empty_env("KAKAO_JS_KEY");
        let ga4_measurement_id = non_empty_env("GA4_MEASUREMENT_ID")
            .filter(|v| is_valid_ga4_id(v));
        let clarity_project_id = non_empty_env("CLARITY_PROJECT_ID")
            .filter(|v| is_valid_clarity_id(v));
        let ads_txt_content = std::env::var("ADS_TXT_CONTENT").unwrap_or_default();

        Self {
            coupang_access_key: non_empty_env("COUPANG_ACCESS_KEY"),
            coupang_secret_key: non_empty_env("COUPANG_SECRET_KEY"),
            coupang_sub_id: non_empty_env("COUPANG_SUB_ID").unwrap_or_else(||"mealwiki".into()),
            app_port,
            public_base_url,
            is_https,
            database_path,
            static_dir,
            affiliates_path,
            auth_pepper,
            google_client_id,
            google_client_secret,
            kakao_js_key,
            ga4_measurement_id,
            clarity_project_id,
            ads_txt_content,
        }
    }

    pub fn coupang_api_enabled(&self)->bool {self.coupang_access_key.is_some() && self.coupang_secret_key.is_some()}
    pub fn google_oauth_enabled(&self) -> bool {
        self.google_client_id.is_some() && self.google_client_secret.is_some()
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn is_valid_ga4_id(val: &str) -> bool {
    let Some(rest) = val.strip_prefix("G-") else {
        return false;
    };
    !rest.is_empty() && rest.len() <= 20 && rest.chars().all(|c| c.is_ascii_alphanumeric())
}

fn is_valid_clarity_id(val: &str) -> bool {
    !val.is_empty() && val.len() <= 24 && val.chars().all(|c| c.is_ascii_alphanumeric())
}

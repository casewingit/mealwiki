use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tracing::warn;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CoupangBannerConfig {
    pub enabled: bool,
    pub src: String,
    pub height: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KitchenEssential {
    pub id: String,
    pub badge: String,
    pub title: String,
    pub description: String,
    pub price_hint: String,
    pub tags: Vec<String>,
    pub url: String,
    #[serde(default)]
    pub fallback_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductLink {
    pub url: String,
    #[serde(default)]
    pub fallback_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AffiliatesConfig {
    pub price_updated_at: String,
    pub coupang_disclosure: String,
    pub coupang_banner: CoupangBannerConfig,
    #[serde(default)]
    pub kitchen_essentials: Vec<KitchenEssential>,
    #[serde(default)]
    pub products: HashMap<String, ProductLink>,
}

impl Default for AffiliatesConfig {
    fn default() -> Self {
        Self {
            price_updated_at: "2026-12-01".to_string(),
            coupang_disclosure:
                "이 페이지는 쿠팡 파트너스 활동의 일환으로, 이에 따른 일정액의 수수료를 제공받습니다."
                    .to_string(),
            coupang_banner: CoupangBannerConfig {
                enabled: false,
                src: String::new(),
                height: 140,
            },
            kitchen_essentials: Vec::new(),
            products: HashMap::new(),
        }
    }
}

/// Validates that an external link uses a safe https:// URL (prevents javascript: or data: injection
/// if config/affiliates.json is ever edited carelessly).
pub fn sanitize_https_url(raw: &str, fallback_query: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") && !trimmed.contains(char::is_whitespace) {
        return trimmed.to_string();
    }
    let encoded = percent_encoding::utf8_percent_encode(
        fallback_query,
        percent_encoding::NON_ALPHANUMERIC,
    );
    format!("https://www.coupang.com/np/search?q={encoded}")
}

/// Loads config/affiliates.json fresh on demand so operators can update Coupang links
/// in-place on the home server without rebuilding or restarting the container.
pub fn load_affiliates(path: &Path) -> AffiliatesConfig {
    let raw = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) => {
            warn!("Failed to read affiliates config at {:?}: {}", path, err);
            return AffiliatesConfig::default();
        }
    };

    let mut parsed: AffiliatesConfig = match serde_json::from_str(&raw) {
        Ok(cfg) => cfg,
        Err(err) => {
            warn!("Failed to parse affiliates config at {:?}: {}", path, err);
            return AffiliatesConfig::default();
        }
    };

    // Enforce safe https:// URLs on all loaded entries
    if !parsed
        .coupang_banner
        .src
        .starts_with("https://ads-partners.coupang.com/")
    {
        parsed.coupang_banner.enabled = false;
        parsed.coupang_banner.src.clear();
    }

    for item in &mut parsed.kitchen_essentials {
        item.title = item.title.replace('\u{b7}', ", ");
        item.description = item.description.replace('\u{b7}', ", ");
        item.url = sanitize_https_url(&item.url, &item.title);
        if !item.fallback_url.is_empty() {
            item.fallback_url = sanitize_https_url(&item.fallback_url, &item.title);
        }
    }

    parsed
}

impl AffiliatesConfig {
    pub fn resolve_product_urls(&self, key: &str, fallback_label: &str) -> (String, String) {
        if let Some(link) = self.products.get(key) {
            let primary = sanitize_https_url(&link.url, fallback_label);
            let fallback = if link.fallback_url.trim().is_empty() {
                sanitize_https_url("", fallback_label)
            } else {
                sanitize_https_url(&link.fallback_url, fallback_label)
            };
            (primary, fallback)
        } else {
            let default_url = sanitize_https_url("", fallback_label);
            (default_url.clone(), default_url)
        }
    }
}

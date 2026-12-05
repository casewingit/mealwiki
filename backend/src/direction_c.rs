use crate::{coupang_api::compute_savings_pct, db, AppState};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value as V};
use sqlx::SqlitePool;
use std::{
    env, fs,
    path::PathBuf,
    sync::{Arc, LazyLock},
};
#[derive(Deserialize)]
pub struct Catalog {
    pub schema_version: String,
    pub twins: Vec<V>,
    pub factory_hubs: Vec<V>,
    pub coupang_categories: Vec<V>,
    pub bulk_items: Vec<V>,
    pub stats: V,
    pub api_synced_at: String,
    pub recall_checked_at: String,
}
pub static DATA: LazyLock<Catalog> = LazyLock::new(|| {
    let seed = env::var_os("MEALWIKI_DATA_PATH")
        .map(|p| fs::read_to_string(p).expect("Cannot read configured catalog"));
    serde_json::from_str(
        seed.as_deref()
            .unwrap_or(include_str!("data/direction_c_seed.json")),
    )
    .expect("Invalid Direction C catalog")
});
pub fn text<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub fn array(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub async fn slots() -> V {
    let path = env::var_os("MEALWIKI_DC_AFFILIATES_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let docker = PathBuf::from("/app/config/direction_c_affiliates.json");
            if docker.exists() {
                docker
            } else {
                PathBuf::from("../config/direction_c_affiliates.json")
            }
        });
    tokio::fs::read(path)
        .await
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(V::Null)
}
pub fn partner(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str() == Some("link.coupang.com")
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && u.path().len() > 1
    })
}
pub fn safe_image(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Filters {
    pub q: String,
    pub category: String,
    pub filter: String,
}
pub fn contains(v: &V, q: &str, keys: &[&str]) -> bool {
    let q = q.trim().to_lowercase();
    keys.iter().any(|k| text(v, k).to_lowercase().contains(&q))
}
pub fn bulk_sector(v: &V) -> &str {
    match text(v, "slug") {
        "cafe-vanilla-latte" | "starbucks-americano-tall" | "cafe-grapefruit-ade" => "drink",
        "greek-yogurt-bowl" | "yoajung-yogurt-honey-granola" => "dairy",
        "mcdonalds-hashbrown" | "momstouch-cajun-fries" | "burgerking-onion-ring" => "fried",
        "kfc-hotwing-sase-buffalo" => "chicken",
        "cafe-plain-croffle-bridor" => "bakery",
        _ => "snack",
    }
}
pub fn find<'a>(rows: &'a [V], key: &str, id: &str) -> Option<&'a V> {
    rows.iter().find(|v| v[key] == id)
}
impl Catalog {
    pub fn twins_filtered(&self, f: &Filters) -> Vec<&V> {
        let mut rows: Vec<_> = self
            .twins
            .iter()
            .filter(|v| f.category.is_empty() || v["category_id"] == f.category)
            .filter(|v| match f.filter.as_str() {
                "coupang" => v["is_coupang"] == true,
                "twin" => v["match_pct"].as_f64().unwrap_or_default() >= 80.,
                "diff" => v["tier"] == "diff",
                _ => true,
            })
            .filter(|v| {
                contains(
                    v,
                    &f.q,
                    &[
                        "pb_name",
                        "nb_name",
                        "nb_official_name",
                        "manufacturer",
                        "display_factory",
                        "product_type",
                        "pb_brand",
                    ],
                )
            })
            .collect();
        rows.sort_by_key(|v| v["featured_rank"].as_u64().unwrap_or(u64::MAX));
        rows
    }
    pub fn detail_record(&self, kind: &str, id: &str) -> Option<V> {
        let (rows, key) = match kind {
            "twins" => (&self.twins, "slug"),
            "factories" => (&self.factory_hubs, "slug"),
            "coupang" => (&self.coupang_categories, "id"),
            "bulk" => (&self.bulk_items, "slug"),
            _ => return None,
        };
        let mut v = find(rows, key, id)?.clone();
        let related: Vec<_> = rows
            .iter()
            .filter(|r| r[key] != id)
            .filter(|r| match kind {
                "twins" => r["category_id"] == v["category_id"],
                "factories" => array(&r["top_types"])
                    .iter()
                    .any(|t| array(&v["top_types"]).contains(t)),
                "bulk" => bulk_sector(r) == bulk_sector(&v),
                _ => true,
            })
            .collect();
        let mut related = related;
        if kind == "twins" {
            related.sort_by_key(|r| r["factory_slug"] != v["factory_slug"]);
        }
        v["related"] = json!(related
            .into_iter()
            .take(if kind == "coupang" { 5 } else { 4 })
            .collect::<Vec<_>>());
        Some(v)
    }
    pub async fn detail(&self, kind: &str, id: &str, pool: &SqlitePool) -> Option<V> {
        let mut v = self.detail_record(kind, id)?;
        if matches!(kind, "twins" | "bulk") {
            let cfg = slots().await;
            let prices = db::load_coupang_prices_for_slug(pool, id)
                .await
                .unwrap_or_default();
            apply_commerce(&mut v, kind, &cfg, &prices);
        }
        Some(v)
    }
}

pub fn tracks_side(slot: &V, side: &str) -> bool {
    match side {
        "nb" => slot["track_via_api"] == true || slot["track_nb_via_api"] == true,
        "pb" | "bulk" => slot["track_via_api"] == true,
        _ => false,
    }
}

pub fn product_image<'a>(
    price: Option<&'a db::CoupangPriceRow>,
    manual: &'a str,
) -> Option<&'a str> {
    price
        .map(|p| p.product_image.as_str())
        .filter(|s| safe_image(s))
        .or_else(|| safe_image(manual).then_some(manual))
}

pub fn tracked_price(price: &db::CoupangPriceRow, slot: &V, keyword: &str) -> bool {
    tracks_side(slot, &price.side)
        && !keyword.trim().is_empty()
        && price.keyword == keyword.trim()
        && partner(&price.product_url)
}

// Shared by API detail and SSR, including SSR sibling cards which use one cache snapshot.
pub fn apply_commerce(v: &mut V, kind: &str, cfg: &V, prices: &db::Prices) {
    let id = text(v, "slug").to_owned();
    let slot = &cfg[kind][&id];
    for side in if kind == "twins" {
        &["pb", "nb"][..]
    } else {
        &["bulk"][..]
    } {
        let prefix = if *side == "bulk" {
            String::new()
        } else {
            format!("{side}_")
        };
        let keyword = text(slot, &format!("{prefix}search_keyword"));
        let price = prices
            .get(&format!("{id}:{side}"))
            .filter(|p| tracked_price(p, slot, keyword));
        let manual = text(slot, &format!("{prefix}url"));
        let fallback = text(slot, &format!("{prefix}fallback_url"));
        let image = text(slot, &format!("{prefix}image_url"));
        let exact = price
            .map(|p| p.product_url.as_str())
            .or_else(|| partner(manual).then_some(manual));
        let fallback_valid = partner(fallback).then_some(fallback);
        let is_fallback = exact.is_none() && fallback_valid.is_some();
        let primary = exact.or(fallback_valid);
        let fallback_opt = fallback_valid.filter(|f| primary != Some(*f));
        let stock_status = if exact.is_some() {
            "in_stock"
        } else {
            text(slot, &format!("{prefix}stock_status"))
        };
        let miss_streak = if exact.is_some() {
            0
        } else {
            slot[format!("{prefix}miss_streak")].as_i64().unwrap_or(0)
        };
        v[format!("{side}_url")] = json!(primary);
        v[format!("{side}_fallback_url")] = json!(fallback_opt);
        v[format!("{side}_is_fallback")] = json!(is_fallback);
        v[format!("{side}_stock_status")] = json!(stock_status);
        v[format!("{side}_miss_streak")] = json!(miss_streak);
        v[format!("{side}_image_url")] = json!(product_image(price, image));
        v[format!("{side}_price")] = json!(price);
    }
    let checked_at = text(cfg, "stock_checked_at");
    v["stock_checked_at"] = json!(if checked_at.is_empty() {
        text(cfg, "updated_at")
    } else {
        checked_at
    });
    v["savings_pct"] = json!(v["pb_price"]["unit_price_100g"]
        .as_i64()
        .zip(v["nb_price"]["unit_price_100g"].as_i64())
        .and_then(|(a, b)| compute_savings_pct(a, b)));
    v["disclosure"] = json!("이 페이지는 쿠팡 파트너스 활동의 일환으로, 이에 따른 일정액의 수수료를 제공받을 수 있습니다.");
}

async fn overview() -> Json<V> {
    Json(
        json!({"schema_version":DATA.schema_version,"stats":DATA.stats,"api_synced_at":DATA.api_synced_at,"recall_checked_at":DATA.recall_checked_at}),
    )
}
async fn twins(Query(f): Query<Filters>) -> Json<V> {
    let rows = DATA.twins_filtered(&f);
    Json(json!({"total":rows.len(),"items":rows}))
}
async fn factories() -> Json<V> {
    Json(json!({"items":DATA.factory_hubs,"total":DATA.factory_hubs.len()}))
}
async fn bulk() -> Json<V> {
    Json(json!({"items":DATA.bulk_items,"total":DATA.bulk_items.len()}))
}
async fn detail(
    State(s): State<Arc<AppState>>,
    Path((kind, id)): Path<(String, String)>,
) -> Result<Json<V>, StatusCode> {
    DATA.detail(&kind, &id, &s.pool)
        .await
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}
pub fn routes() -> axum::Router<Arc<AppState>> {
    use axum::routing::get;
    axum::Router::new()
        .route("/overview", get(overview))
        .route("/twins", get(twins))
        .route("/factories", get(factories))
        .route("/bulk", get(bulk))
        .route("/{kind}/{slug}", get(detail))
}

//! Read-only catalog; the independent API, price and cost clocks are never persisted here.
use crate::AppState;
use axum::{
    extract::{Path, Query},
    http::StatusCode,
    Json,
};
use chrono::{Duration, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value as V};
use std::{
    env, fs,
    path::PathBuf,
    sync::{Arc, LazyLock},
};

#[derive(Deserialize)]
pub struct Catalog {
    pub costs: Vec<V>,
    pub pb_items: Vec<V>,
    pub factories: Vec<V>,
    pub stats: V,
    pub sla_policy: V,
    pub api_synced_at: String,
    pub recall_checked_at: String,
    pub cost_verified_at: String,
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
pub fn today() -> NaiveDate {
    (Utc::now() + Duration::hours(9)).date_naive()
}
fn age(date: &str, now: NaiveDate) -> Option<i64> {
    Some(
        (now - NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?)
            .num_days()
            .max(0),
    )
}
impl Catalog {
    pub fn snapshot(&self, row: &V, now: NaiveDate) -> V {
        let mut v = row.clone();
        v["api_age_days"] = json!(age(
            row["api_synced_at"].as_str().unwrap_or(&self.api_synced_at),
            now
        ));
        v["recall_age_days"] = json!(age(&self.recall_checked_at, now));
        if row.get("cost_type").is_some() {
            let days = age(text(row, "cost_verified_at"), now);
            v["cost_age_days"] = json!(days);
            v["cost_stale_warning"] = json!(days.is_none_or(|d| d > 180));
        } else {
            let days = age(text(row, "price_verified_at"), now);
            let visible = days.is_some_and(|d| d <= 180) && row["savings_pct"].is_number();
            v["price_age_days"] = json!(days);
            v["savings_visible"] = json!(visible);
            v["price_caveat"] = json!(match days {
                None => "기준가 미검수",
                Some(d) if d > 180 => "이전 기준가",
                Some(d) if d >= 90 => "참고 기준가 (변동 가능)",
                _ => "검수 기준가",
            });
            if !visible {
                v["savings_pct"] = V::Null;
            }
        }
        v
    }
    pub fn costs(&self, f: &Filters) -> Vec<V> {
        self.costs
            .iter()
            .filter(|r| f.kind.is_empty() || r["cost_type"] == f.kind)
            .filter(|r| {
                matches(
                    r,
                    &f.q,
                    &[
                        "display_name",
                        "display_factory",
                        "home_short_label",
                        "display_type_label",
                        "title",
                        "store_brand",
                        "home_raw_name",
                        "mfds_manufacturer",
                        "search_query",
                        "type_label",
                    ],
                )
            })
            .map(|r| self.snapshot(r, today()))
            .collect()
    }
    pub fn pb(&self, f: &Filters) -> V {
        let rows: Vec<_> = self
            .pb_items
            .iter()
            .filter(|r| f.brand.is_empty() || r["pb_brand"] == f.brand)
            .filter(|r| !f.famous_only || r["famous_match"] == true)
            .filter(|r| {
                matches(
                    r,
                    &f.q,
                    &[
                        "display_name",
                        "display_factory",
                        "display_peer",
                        "product_name",
                        "pb_brand",
                        "manufacturer",
                        "famous_nb_cue",
                        "retailer",
                        "product_type",
                        "english_name",
                        "same_factory_nb_peers",
                    ],
                )
            })
            .collect();
        let limit = f.limit.unwrap_or(24).clamp(1, 100);
        let page = f.page.unwrap_or(1).max(1);
        let start = (page - 1).saturating_mul(limit);
        let items: Vec<_> = rows
            .iter()
            .skip(start)
            .take(limit)
            .map(|r| self.snapshot(r, today()))
            .collect();
        json!({"total":rows.len(),"page":page,"limit":limit,"items":items})
    }
    pub fn factory(&self, key: &str) -> Option<V> {
        let mut v = self
            .factories
            .iter()
            .find(|r| r["factory_key"] == key)?
            .clone();
        v["items"] = json!(self
            .pb_items
            .iter()
            .filter(|r| r["factory_key"] == key)
            .map(|r| self.snapshot(r, today()))
            .collect::<Vec<_>>());
        Some(v)
    }
    pub async fn detail(&self, is_cost: bool, key: &str) -> Option<V> {
        let group = if is_cost { &self.costs } else { &self.pb_items };
        let row = group.iter().find(|r| r["slug"] == key)?;
        let mut v = self.snapshot(row, today());
        let factory = self.factories.iter().find(|f| {
            if is_cost {
                if !text(row, "mfds_lcns_no").is_empty() {
                    row["mfds_lcns_no"] == f["lcns_no"]
                } else {
                    f["origin"] != "DOMESTIC"
                        && !text(row, "mfds_manufacturer").is_empty()
                        && row["mfds_manufacturer"] == f["manufacturer"]
                }
            } else {
                f["factory_key"] == row["factory_key"]
            }
        });
        v["factory"] = json!(factory);
        let mut related = vec![];
        for entries in [&self.costs, &self.pb_items] {
            let mut peers: Vec<_> = entries
                .iter()
                .filter(|r| r["slug"] != key && r["recall_flag"] != true)
                .collect();
            peers.sort_by_key(|r| {
                !(r["factory_key"].is_string() && r["factory_key"] == row["factory_key"]
                    || r["cost_type"].is_string() && r["cost_type"] == row["cost_type"])
            });
            related.extend(peers.into_iter().take(2).map(|r| self.snapshot(r, today())));
        }
        v["related"] = json!(related);
        v["cta"] = cta(
            &slots().await[if is_cost { "costs" } else { "pb_items" }][key],
            row,
        );
        Some(v)
    }
}
fn matches(row: &V, q: &str, fields: &[&str]) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty()
        || fields.iter().any(|k| {
            text(row, k).to_lowercase().contains(&q)
                || array(&row[k])
                    .iter()
                    .filter_map(V::as_str)
                    .any(|s| s.to_lowercase().contains(&q))
        })
}
async fn slots() -> V {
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
fn partner(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str() == Some("link.coupang.com")
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && u.path().len() > 1
    })
}
fn cta(slot: &V, row: &V) -> V {
    let live = partner(text(slot, "url"))
        && slot["status"] != "pending_partner_link"
        && row["recall_flag"] != true
        && row["discontinued_flag"] != true;
    let keyword = slot["search_keyword"]
        .as_str()
        .or(row["search_query"].as_str())
        .or(row["product_name"].as_str())
        .unwrap_or("");
    let image_url = text(slot, "image_url");
    let safe_image = url::Url::parse(image_url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
    });
    json!({"image_url":if safe_image{image_url}else{""},"live":live,"url":if live{text(slot,"url")}else{""},"fallback_url":if live&&partner(text(slot,"fallback_url")){text(slot,"fallback_url")}else{""},"cta_label":slot["cta_label"].as_str().unwrap_or("쿠팡에서 현재가와 후기 보기"),"search_keyword":keyword})
}
#[derive(Default, Deserialize, serde::Serialize, Clone)]
#[serde(default)]
pub struct Filters {
    pub q: String,
    pub brand: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub famous_only: bool,
    pub page: Option<usize>,
    pub limit: Option<usize>,
    pub tab: String,
}
pub async fn overview() -> Json<V> {
    let d = &*DATA;
    Json(
        json!({"stats":d.stats,"sla_policy":d.sla_policy,"api_synced_at":d.api_synced_at,"api_age_days":age(&d.api_synced_at,today()),"recall_checked_at":d.recall_checked_at,"recall_age_days":age(&d.recall_checked_at,today()),"cost_verified_at":d.cost_verified_at,"cost_age_days":age(&d.cost_verified_at,today()),"brands":d.stats["pb_brands"],"costs":d.costs(&Filters::default()),"featured":d.pb_items.iter().filter(|r|r["featured"]==true).take(12).map(|r|d.snapshot(r,today())).collect::<Vec<_>>() }),
    )
}
pub async fn costs(Query(f): Query<Filters>) -> Json<Vec<V>> {
    Json(DATA.costs(&f))
}
pub async fn pb(Query(f): Query<Filters>) -> Json<V> {
    Json(DATA.pb(&f))
}
type Item = Result<Json<V>, StatusCode>;
pub async fn cost(Path(key): Path<String>) -> Item {
    DATA.detail(true, &key)
        .await
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}
pub async fn item(Path(key): Path<String>) -> Item {
    DATA.detail(false, &key)
        .await
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}
pub async fn factory(Path(key): Path<String>) -> Item {
    DATA.factory(&key).map(Json).ok_or(StatusCode::NOT_FOUND)
}
pub fn routes() -> axum::Router<Arc<AppState>> {
    use axum::routing::get;
    axum::Router::new()
        .route("/overview", get(overview))
        .route("/costs", get(costs))
        .route("/costs/{key}", get(cost))
        .route("/pb", get(pb))
        .route("/pb/{key}", get(item))
        .route("/factories/{key}", get(factory))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_clocks_are_independent_and_boundary_days_inclusive() {
        let now = today();
        for (days, visible, caveat) in [
            (89, true, "검수 기준가"),
            (90, true, "참고 기준가 (변동 가능)"),
            (180, true, "참고 기준가 (변동 가능)"),
            (181, false, "이전 기준가"),
        ] {
            let date = (now - Duration::days(days)).to_string();
            let row =
                json!({"price_verified_at":date,"api_synced_at":now.to_string(),"savings_pct":10});
            let result = DATA.snapshot(&row, now);
            assert_eq!(result["price_age_days"], days);
            assert_eq!(result["api_age_days"], 0);
            assert_eq!(result["price_caveat"], caveat);
            assert_eq!(result["savings_visible"], visible);
            assert_eq!(result["savings_pct"].is_number(), visible);
            assert_eq!(row["price_verified_at"], date);
            assert_eq!(
                DATA.snapshot(&json!({"cost_type":"A","cost_verified_at":date}), now)
                    ["cost_stale_warning"],
                days > 180
            );
        }
        for date in [V::Null, json!("invalid")] {
            let r = DATA.snapshot(&json!({"price_verified_at":date,"savings_pct":55}), now);
            assert_eq!(r["savings_visible"], false);
            assert!(r["savings_pct"].is_null());
        }
    }
    #[test]
    fn thumbnails_are_optional_and_https_only() {
        for (input, expected) in [
            (
                "https://images.example.org/food.jpg",
                "https://images.example.org/food.jpg",
            ),
            ("http://images.example.org/item", ""),
            ("/x", ""),
            ("https://user@example.org/x", ""),
            ("", ""),
        ] {
            assert_eq!(
                cta(&json!({"image_url":input}), &V::Null)["image_url"],
                expected
            );
        }
        assert_eq!(cta(&V::Null, &V::Null)["image_url"], "");
    }
    #[test]
    fn partner_slots_fail_closed_on_pending_missing_or_recalled() {
        let mut slot = json!({"url":"https://link.coupang.com/a/example","status":"ready"});
        let row = json!({"product_name":"테스트"});
        assert_eq!(cta(&slot, &row)["live"], true);
        assert_eq!(cta(&slot, &json!({"recall_flag":true}))["url"], "");
        slot["status"] = json!("pending_partner_link");
        assert_eq!(cta(&slot, &row)["live"], false);
        assert_eq!(cta(&V::Null, &row)["search_keyword"], "테스트");
        assert!(!partner("https://example.org/a/other"));
        assert!(!partner("http://link.coupang.com/a/example"));
    }
    #[test]
    fn all_public_keys_resolve_and_pages_do_not_overlap() {
        use std::collections::HashSet;
        let pbs = &DATA.pb_items;
        let factories = &DATA.factories;
        let keys: HashSet<_> = factories.iter().map(|v| text(v, "factory_key")).collect();
        assert_eq!(keys.len(), 143);
        assert_eq!(pbs.len(), 550);
        for r in pbs {
            assert!(keys.contains(text(r, "factory_key")));
        }
        let page = |p| {
            DATA.pb(&Filters {
                brand: "곰곰".into(),
                page: Some(p),
                ..Default::default()
            })
        };
        let first = page(1);
        let second = page(2);
        assert_eq!(first["total"], 217);
        let keys: HashSet<_> = array(&first["items"])
            .iter()
            .map(|v| text(v, "slug"))
            .collect();
        assert_eq!(keys.len(), 24);
        assert!(array(&second["items"])
            .iter()
            .all(|v| !keys.contains(text(v, "slug"))));
        assert_eq!(
            DATA.pb(&Filters {
                famous_only: true,
                ..Default::default()
            })["total"],
            348
        );
    }
}

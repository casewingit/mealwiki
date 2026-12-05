//! Read-only Partners search. A shared SQLite reservation makes the call budget survive restarts.
use crate::{
    config::AppConfig,
    db::{self, CoupangPriceRow},
    direction_c::{array, partner, safe_image, slots, text, tracks_side},
};
use chrono::Utc;
use hmac::{Hmac, Mac};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::Value as V;
use sqlx::SqlitePool;
use std::{collections::HashMap, time::Duration};
const PATH: &str = "/v2/providers/affiliate_open_api/apis/openapi/products/search";
const INTERVAL: i64 = 600;
const BACKOFF: i64 = 86400;
pub fn build_cea_authorization(
    method: &str,
    path: &str,
    query: &str,
    access_key: &str,
    secret_key: &str,
    signed_date: &str,
) -> String {
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret_key.as_bytes())
        .expect("HMAC supports arbitrary key lengths");
    for part in [signed_date, method, path, query] {
        mac.update(part.as_bytes())
    }
    format!("CEA algorithm=HmacSHA256, access-key={access_key}, signed-date={signed_date}, signature={}",hex::encode(mac.finalize().into_bytes()))
}
/// Recognize a single quantity followed by an optional explicit pack multiplier. Reject mixed bundles.
pub fn parse_weight_g(title: &str) -> Option<i64> {
    let s = title.trim().to_lowercase();
    if s.contains(['+', '~', '/']) {
        return None;
    }
    let mut i = 0;
    let b = s.as_bytes();
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
            i += 1;
        }
        let num = &s[start..i];
        let tail = s[i..].trim_start();
        let Some((unit, mult)) = [("kg", 1000.), ("ml", 1.), ("g", 1.)]
            .into_iter()
            .find(|(u, _)| tail.starts_with(u))
        else {
            continue;
        };
        let prefix = s[..start].trim_end();
        if prefix.ends_with(['-', '.', 'x', '×', '*'])
            || (prefix.ends_with(',')
                && prefix
                    .trim_end_matches(',')
                    .ends_with(|c: char| c.is_ascii_digit()))
            || prefix.contains("개입")
            || prefix.split([' ', ',']).any(|word| {
                word.strip_suffix('개')
                    .is_some_and(|n| n.parse::<u32>().is_ok())
            })
        {
            return None;
        }
        let grams = num.parse::<f64>().ok()? * mult;
        if grams.fract().abs() > 0.000001 {
            return None;
        }
        let suffix = tail[unit.len()..].trim().trim_start_matches(',').trim();
        let count = if suffix.is_empty() {
            1
        } else {
            let marked = suffix.starts_with(['x', '*', '×']);
            let t = suffix
                .strip_prefix(['x', '*', '×'])
                .unwrap_or(suffix)
                .trim();
            let n = t.strip_suffix('개').unwrap_or(t).trim_end();
            if !marked && !t.ends_with('개') {
                return None;
            }
            n.parse::<i64>().ok()?
        };
        let weight = (grams.round() as i64).checked_mul(count)?;
        return (10..=50000).contains(&weight).then_some(weight);
    }
    None
}
pub fn compute_unit_price_100g(price: i64, weight: Option<i64>) -> Option<i64> {
    let w = weight.filter(|w| (10..=50000).contains(w))?;
    if price <= 0 {
        return None;
    }
    Some(price.checked_mul(100)?.checked_add(w / 2)? / w)
}
pub fn compute_savings_pct(pb: i64, nb: i64) -> Option<i64> {
    (pb > 0 && nb > 0).then(|| ((1. - pb as f64 / nb as f64) * 100.).round() as i64)
}
#[derive(Clone)]
struct Slot {
    slug: String,
    side: String,
    key: String,
    keyword: String,
    weight: Option<i64>,
}
fn tracked(cfg: &V) -> Vec<Slot> {
    let mut out = vec![];
    for (kind, sides) in [("twins", &["pb", "nb"][..]), ("bulk", &["bulk"][..])] {
        if let Some(map) = cfg[kind].as_object() {
            for (slug, v) in map {
                for side in sides {
                    if !tracks_side(v, side) {
                        continue;
                    }
                    let p = if *side == "bulk" {
                        String::new()
                    } else {
                        format!("{side}_")
                    };
                    let keyword = text(v, &format!("{p}search_keyword")).trim();
                    if !keyword.is_empty() {
                        out.push(Slot {
                            slug: slug.clone(),
                            side: side.to_string(),
                            key: format!("{slug}:{side}"),
                            keyword: keyword.into(),
                            weight: v[format!("{p}weight_g")]
                                .as_i64()
                                .filter(|g| (10..=50000).contains(g)),
                        })
                    }
                }
            }
        }
    }
    out
}
fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
fn select(slot: &Slot, body: &V) -> Option<CoupangPriceRow> {
    let query = compact(&slot.keyword);
    let v = array(&body["data"]["productData"])
        .iter()
        .filter(|v| {
            compact(text(v, "productName"))
                .strip_prefix(&query)
                .is_some_and(|rest| {
                    rest.is_empty()
                        || (rest.starts_with(|c: char| c.is_ascii_digit())
                            && rest
                                .chars()
                                .all(|c| c.is_ascii_digit() || "kgmlx개팩입병봉".contains(c)))
                })
                && v["isSoldOut"] != true
                && v["isOutOfStock"] != true
                && v["productPrice"].as_i64().is_some_and(|p| p > 0)
                && partner(text(v, "productUrl"))
        })
        .min_by_key(|v| (v["isRocket"] != true, compact(text(v, "productName")).len()))?;
    let name = text(v, "productName");
    let price = v["productPrice"].as_i64()?;
    let weight = slot.weight.or_else(|| parse_weight_g(name));
    let img = text(v, "productImage");
    Some(CoupangPriceRow {
        cache_key: slot.key.clone(),
        slug: slot.slug.clone(),
        side: slot.side.clone(),
        keyword: slot.keyword.clone(),
        product_id: v["productId"].as_i64(),
        product_name: name.into(),
        product_price: price,
        weight_g: weight,
        unit_price_100g: compute_unit_price_100g(price, weight),
        product_image: if safe_image(img) {
            img.into()
        } else {
            String::new()
        },
        product_url: text(v, "productUrl").into(),
        is_rocket: v["isRocket"] == true,
        is_free_shipping: v["isFreeShipping"] == true,
        fetched_at: Utc::now().to_rfc3339(),
    })
}
fn delay(code: u16) -> i64 {
    if matches!(code, 429 | 403) {
        BACKOFF
    } else {
        INTERVAL
    }
}
async fn reserve(pool: &SqlitePool, now: i64, key: &str) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let changed = sqlx::query("UPDATE coupang_rate_gate SET next_at=? WHERE id=1 AND next_at<=?")
        .bind(now + BACKOFF)
        .bind(now)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        > 0;
    if changed {
        sqlx::query("INSERT OR REPLACE INTO coupang_attempts VALUES (?,?)")
            .bind(key)
            .bind(now)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(changed)
}
async fn tick(
    cfg: &AppConfig,
    pool: &SqlitePool,
    http: &reqwest::Client,
    origin: &str,
) -> Result<i64, sqlx::Error> {
    let now = Utc::now().timestamp();
    let next: i64 = sqlx::query_scalar("SELECT next_at FROM coupang_rate_gate WHERE id=1")
        .fetch_one(pool)
        .await?;
    if next > now {
        return Ok(next - now);
    }
    let attempts: HashMap<String, i64> =
        sqlx::query_as::<_, (String, i64)>("SELECT cache_key,attempted_at FROM coupang_attempts")
            .fetch_all(pool)
            .await?
            .into_iter()
            .collect();
    let Some(slot) = tracked(&slots().await)
        .into_iter()
        .min_by_key(|s| attempts.get(&s.key).copied().unwrap_or(0))
    else {
        return Ok(INTERVAL);
    };
    if !reserve(pool, now, &slot.key).await? {
        return Ok(INTERVAL);
    }
    let query = format!(
        "keyword={}&limit=5&subId={}",
        utf8_percent_encode(&slot.keyword, NON_ALPHANUMERIC),
        utf8_percent_encode(&cfg.coupang_sub_id, NON_ALPHANUMERIC)
    );
    let sig = build_cea_authorization(
        "GET",
        PATH,
        &query,
        cfg.coupang_access_key.as_deref().unwrap(),
        cfg.coupang_secret_key.as_deref().unwrap(),
        &Utc::now().format("%y%m%dT%H%M%SZ").to_string(),
    );
    let mut wait = INTERVAL;
    if let Ok(r) = http
        .get(format!("{origin}{PATH}?{query}"))
        .header("Authorization", sig)
        .send()
        .await
    {
        wait = delay(r.status().as_u16());
        if wait == BACKOFF {
            tracing::warn!("Coupang search suspended for 24 hours")
        } else if r.status().is_success() {
            if let Ok(body) = r.json::<V>().await {
                if let Some(p) = select(&slot, &body) {
                    db::upsert_coupang_price(pool, &p).await?;
                    let _ = db::upsert_coupang_stock_status(
                        pool,
                        &slot.slug,
                        &slot.side,
                        "in_stock",
                        0,
                        &p.fetched_at,
                    )
                    .await;
                }
            }
        }
    }
    sqlx::query("UPDATE coupang_rate_gate SET next_at=? WHERE id=1")
        .bind(Utc::now().timestamp() + wait)
        .execute(pool)
        .await?;
    Ok(wait)
}
pub fn spawn_worker(cfg: AppConfig, pool: SqlitePool, http: reqwest::Client) {
    if !cfg.coupang_api_enabled() {
        return;
    }
    tokio::spawn(async move {
        loop {
            let wait = tick(&cfg, &pool, &http, "https://api-gateway.coupang.com")
                .await
                .unwrap_or_else(|_| {
                    tracing::warn!("Coupang price scheduler unavailable");
                    INTERVAL
                });
            tokio::time::sleep(Duration::from_secs(wait as u64)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cea_vector() {
        assert_eq!(build_cea_authorization("GET","/search","q=a","test","secret","261202T010203Z"),"CEA algorithm=HmacSHA256, access-key=test, signed-date=261202T010203Z, signature=56dbdf16de0e2a127d54c948fb76b831cacd58106117c8bcc8ee233b0adc5aab");
    }
    #[test]
    fn korean_pack_weights() {
        for (s, n) in [
            ("곰곰 비엔나소시지, 300g, 2개", 600),
            ("맥케인 케이준 후라이 2kg", 2000),
            ("파스퇴르 우유 930ml x 2", 1860),
            ("180g*3", 540),
            ("1.2kg", 1200),
            ("500g", 500),
        ] {
            assert_eq!(parse_weight_g(s), Some(n))
        }
        for s in [
            "상품명만 있음",
            "100g + 200g",
            "500g 2팩 3개",
            "60kg",
            "1g",
            "1,200g",
            "200g x 2 x 3",
            "2개 200g",
            "2 x 200g",
            "200g*×3",
        ] {
            assert_eq!(parse_weight_g(s), None)
        }
    }
    #[test]
    fn offline_retail_slots_only_schedule_the_brand_side() {
        let cfg: V =
            serde_json::from_str(include_str!("../../config/direction_c_affiliates.json")).unwrap();
        let tracked = tracked(&cfg);
        let offline: Vec<_> = cfg["twins"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, slot)| slot["track_via_api"] == false)
            .collect();
        assert_eq!(offline.len(), 40);
        for (slug, slot) in offline {
            assert_eq!(slot["track_nb_via_api"], true);
            let sides: Vec<_> = tracked
                .iter()
                .filter(|s| s.slug == *slug)
                .map(|s| s.side.as_str())
                .collect();
            assert_eq!(sides, ["nb"], "{slug}");
            assert!(!tracks_side(slot, "bulk"));
        }
    }
    #[test]
    fn select_exact_product_before_shipping_preference() {
        use serde_json::json;
        let cfg = json!({"twins":{"sample":{"pb_search_keyword":"곰곰 로스구이 햄","track_via_api":true},"off":{"pb_search_keyword":"사용 안 함","track_via_api":false}}});
        let slots = tracked(&cfg);
        assert_eq!(slots.len(), 1);
        let row = json!({"productName":"곰곰 로스구이햄, 200g, 2개","productUrl":"https://link.coupang.com/a/unit","productPrice":4000,"productImage":"http://invalid.example/img","isRocket":false});
        let mut wrong = row.clone();
        wrong["productName"] = json!("곰곰 로스구이 햄 매운맛 200g");
        wrong["isRocket"] = json!(true);
        let mut sold = row.clone();
        sold["isSoldOut"] = json!(true);
        let mut bad_url = row.clone();
        bad_url["productUrl"] = json!("https://link.coupang.com.example.org/a/unit");
        let body = json!({"data":{"productData":[wrong,sold,bad_url,row]}});
        let p = select(&slots[0], &body).unwrap();
        assert!(!p.is_rocket && p.product_image.is_empty());
        assert_eq!(p.unit_price_100g, Some(1000));
        assert_eq!(
            select(
                &slots[0],
                &json!({"data":{"productData":[wrong,sold,bad_url]}})
            )
            .map(|p| p.product_price),
            None
        );
    }
    #[test]
    fn unit_and_savings() {
        assert_eq!(compute_unit_price_100g(9900, Some(600)), Some(1650));
        assert_eq!(compute_unit_price_100g(9900, None), None);
        assert_eq!(compute_savings_pct(800, 1000), Some(20));
        assert_eq!(compute_savings_pct(1200, 1000), Some(-20));
        assert_eq!(compute_savings_pct(0, 0), None);
    }
    #[tokio::test]
    async fn rate_gate_survives_worker_reentry() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::raw_sql(include_str!("price_cache.sql"))
            .execute(&pool)
            .await
            .unwrap();
        assert!(reserve(&pool, 100, "x").await.unwrap());
        assert!(!reserve(&pool, 699, "x").await.unwrap());
        assert_eq!([delay(403), delay(429), delay(200)], [86400, 86400, 600]);
        assert!(!reserve(&pool, 86499, "x").await.unwrap());
        assert!(reserve(&pool, 86500, "x").await.unwrap());
    }
}

#[cfg(test)]
mod worker_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    #[tokio::test]
    async fn worker_obeys_http_status_across_ticks() {
        let cfg = AppConfig {
            coupang_access_key: Some("fixture".into()),
            coupang_secret_key: Some("fixture".into()),
            coupang_sub_id: "test".into(),
            ..AppConfig::from_env()
        };
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for status in [200, 403, 429] {
            let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}", socket.local_addr().unwrap());
            let stub = tokio::spawn(async move {
                let (mut stream, _) = socket.accept().await.unwrap();
                let mut buf = [0; 8192];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(
                    req.starts_with(&format!("GET {PATH}?keyword="))
                        && req.contains("&limit=5&subId=test")
                );
                stream.write_all(format!("HTTP/1.1 {status} Stub\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").as_bytes()).await.unwrap();
            });
            let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
            sqlx::raw_sql(include_str!("price_cache.sql"))
                .execute(&pool)
                .await
                .unwrap();
            let wait = tick(&cfg, &pool, &client, &base).await.unwrap();
            assert_eq!(wait, delay(status));
            stub.await.unwrap();
            assert!(tick(&cfg, &pool, &client, &base).await.unwrap() >= wait - 1);
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM coupang_attempts")
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(count, 1);
            pool.close().await;
        }
    }
}

//! Direction C uses the same server-rendered document for direct requests and history navigation.
mod detail;
mod flags;
mod home;
mod policies;
mod recipes;
use super::{escape_html as esc, AppState};
use crate::direction_c::{array, find, text, Filters, DATA};
use axum::{
    extract::{OriginalUri, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
};
use serde_json::{json, Value as V};
use std::sync::{Arc, LazyLock};
static BRAND: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../frontend/src/constants/brand.json")).unwrap()
});
fn brand(key: &str) -> &str {
    text(&BRAND, key)
}
fn field(v: &V, k: &str) -> String {
    esc(text(v, k))
}
fn field_value(v: &V, k: &str) -> String {
    match &v[k] {
        V::Number(n) => n.as_f64().map(|f| f.to_string()).unwrap_or_default(),
        V::String(s) => esc(s),
        V::Array(a) => a
            .iter()
            .filter_map(V::as_str)
            .map(esc)
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}
fn path_for(kind: &str, v: &V) -> String {
    format!(
        "/{kind}/{}",
        field(v, if kind == "coupang" { "id" } else { "slug" })
    )
}
fn title(kind: &str, v: &V) -> String {
    match kind {
        "twins" => format!("{} ({} 대조)", field(v, "pb_name"), field(v, "nb_name")),
        "factories" => field(v, "display_factory"),
        _ => field(v, "title"),
    }
}
#[derive(Clone, Copy)]
enum IngredientMatch {
    List,
    Mostly,
    Some,
    Different,
}
impl IngredientMatch {
    fn from_pct(pct: f64) -> Self {
        if pct >= 99.9 {
            Self::List
        } else if pct >= 80.0 {
            Self::Mostly
        } else if pct >= 70.0 {
            Self::Some
        } else {
            Self::Different
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::List => "원재료 목록 일치",
            Self::Mostly => "원재료 대부분 일치",
            Self::Some => "원재료 일부 차이",
            Self::Different => "같은 제조사, 다른 레시피",
        }
    }
    fn pill(self) -> &'static str {
        match self {
            Self::List => "mw-pill-green",
            Self::Mostly => "mw-pill-blue",
            Self::Some => "mw-pill-amber",
            Self::Different => "mw-pill-neutral",
        }
    }
    fn summary(self, v: &V) -> String {
        let c = &v["common_count"];
        let u = &v["union_count"];
        match self {
            Self::List => format!("신고 원재료 {c}/{u}종 동일"),
            _ => format!("{u}종 중 {c}종 공통"),
        }
    }
}
fn section(title: &str, body: String) -> String {
    format!(
        r#"<section class="mw-sec"><div class="mw-sec-head"><h2>{title}</h2></div>{body}</section>"#
    )
}
fn page_of(title: &str, desc: &str, body: String) -> Page {
    Page {
        title: title.into(),
        desc: desc.into(),
        body,
        graph: vec![json!({"@type":"WebPage","name":title,"description":desc})],
    }
}
struct Page {
    title: String,
    desc: String,
    body: String,
    graph: Vec<V>,
}
fn document(p: Page, path: &str, base: &str, template: &str) -> String {
    let title = format!("{} | {}", brand("name"), esc(&p.title));
    let url = esc(&format!("{base}{path}"));
    let desc = esc(&p.desc);
    let ld = json!({"@context":"https://schema.org","@graph":p.graph})
        .to_string()
        .replace('<', "\\u003c");
    let meta = format!(
        r##"<title>{title}</title><meta name="description" content="{desc}"><meta name="theme-color" content="rgb(255, 212, 0)"><meta name="naver-site-verification" content="cd831fe999fbd08152df5020bfd74e9acc4e0240"><link rel="icon" href="/favicon.svg"><link rel="canonical" href="{url}"><meta property="og:type" content="website"><meta property="og:site_name" content="{}"><meta property="og:title" content="{title}"><meta property="og:description" content="{desc}"><meta property="og:url" content="{url}"><meta property="og:image" content="{}/og-card.svg"><meta name="twitter:card" content="summary_large_image"><script type="application/ld+json">{ld}</script>"##,
        brand("name"),
        esc(base)
    );
    let nav = [
        ("/", "홈"),
        ("/twins", "원재료 대조"),
        ("/#coupang", "쿠팡 자체상품"),
        ("/factories", "제조사별 목록"),
        ("/methodology", "데이터 기준"),
    ]
    .iter()
    .map(|(href, t)| {
        format!(
            r#"<a class="mw-nav-link" href="{href}" {}>{t}</a>"#,
            if *href == path {
                "aria-current=\"page\""
            } else {
                ""
            }
        )
    })
    .collect::<String>();
    let body = format!(
        r#"<div id="root"><div class="dc-page"><header class="mw-header"><div class="mw-wrap mw-header-bar"><a class="mw-brand-mark" href="/"><span class="mw-brand-icon">M</span>밀위키 <span class="mw-brand-tag">같은 공장, 다른 브랜드</span></a><nav class="mw-nav" aria-label="주 메뉴">{nav}</nav></div></header><main class="mw-wrap" tabindex="-1">{}</main><footer class="mw-footer"><div class="mw-wrap mw-footer-inner"><strong>밀위키 / MealWiki</strong><nav class="mw-footer-links"><a href="/calculator">기존 계산기</a><a href="/about">소개</a><a href="/methodology">데이터 기준</a><a href="/privacy">개인정보처리방침</a><a href="/terms">이용약관</a></nav></div></footer></div></div>"#,
        p.body
    );
    template
        .replace("<title>밀위키 | 같은 공장, 다른 브랜드</title>", "")
        .replace("<!--META_TAGS-->", &meta)
        .replace("<div id=\"root\"></div>", &body)
}
pub async fn page(State(state): State<Arc<AppState>>, OriginalUri(uri): OriginalUri) -> Response {
    let path = uri.path();
    let page = match path {
        "/" | "/twins" | "/factories" => {
            let Ok(Query(f)) = Query::<Filters>::try_from_uri(&uri) else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            Some(home::listing(path, &f, &state.pool).await)
        }
        "/recipes" => Some(recipes::listing()),
        "/about" | "/methodology" | "/privacy" | "/terms" => policies::policy(path),
        _ => match path.trim_start_matches('/').split_once('/') {
            Some(("recipes", slug)) => {
                let slots = crate::direction_c::slots().await;
                recipes::detail(slug, &slots)
            }
            Some(("twins", id)) => match DATA.detail_record("twins", id) {
                Some(mut v) => {
                    let slots = crate::direction_c::slots().await;
                    let prices = home::card_prices(&state.pool, &slots).await;
                    crate::direction_c::apply_commerce(&mut v, "twins", &slots, &prices);
                    Some(detail::build("twins", &v, &prices, &slots))
                }
                None => None,
            },
            Some((kind @ ("factories" | "coupang" | "bulk"), id)) => DATA
                .detail(kind, id, &state.pool)
                .await
                .map(|v| detail::build(kind, &v, &Default::default(), &V::Null)),
            Some((kind @ ("cost" | "factory"), id)) => {
                let dest = if kind == "cost" {
                    find(&DATA.bulk_items, "slug", id).map(|v| path_for("bulk", v))
                } else {
                    let key = id.strip_prefix("dom-").unwrap_or(id);
                    DATA.factory_hubs
                        .iter()
                        .find(|v| array(&v["lcns_nos"]).iter().any(|n| n == key))
                        .map(|v| path_for("factories", v))
                };
                if let Some(d) = dest {
                    return (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, d)])
                        .into_response();
                }
                None
            }
            _ => None,
        },
    };
    render(&state.cfg, path, page).await
}
pub async fn not_found(cfg: &crate::config::AppConfig, path: &str) -> Response {
    render(cfg, path, None).await
}
async fn render(cfg: &crate::config::AppConfig, path: &str, page: Option<Page>) -> Response {
    let status = if page.is_some() {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    };
    let p=page.unwrap_or_else(||Page{title:"페이지를 찾을 수 없습니다".into(),desc:"존재하지 않는 주소입니다.".into(),body:"<section class=\"mw-home-hero\"><small>404</small><h1>페이지를 찾을 수 없습니다</h1><p>주소를 확인하거나 검색을 다시 시작해 주세요.</p><a class=\"mw-btn-primary\" href=\"/\">홈으로 돌아가기</a></section>".into(),graph:vec![]});
    let shell=tokio::fs::read_to_string(cfg.static_dir.join("index.html")).await.unwrap_or_else(|_|"<!doctype html><html lang=\"ko\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><!--META_TAGS--></head><body><div id=\"root\"></div></body></html>".into());
    (
        status,
        Html(document(p, path, &cfg.public_base_url, &shell)),
    )
        .into_response()
}
pub async fn sitemap(State(s): State<Arc<AppState>>) -> impl IntoResponse {
    let base = esc(&s.cfg.public_base_url);
    let mut paths = vec![
        "/".into(),
        "/about".into(),
        "/methodology".into(),
        "/privacy".into(),
        "/terms".into(),
    ];
    paths.extend(["/twins".into(), "/factories".into()]);
    for (kind, rows) in collections() {
        paths.extend(rows.iter().map(|v| path_for(kind, v)));
    }
    paths.push("/recipes".into());
    paths.extend(recipes::all().iter().map(recipes::Recipe::path));
    let urls = paths
        .iter()
        .map(|p| format!("<url><loc>{base}{}</loc></url>\n", esc(p)))
        .collect::<String>();
    (
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">{urls}</urlset>"#
        ),
    )
}
pub async fn llms(State(s): State<Arc<AppState>>) -> impl IntoResponse {
    let b = &s.cfg.public_base_url;
    let mut out=format!("# 밀위키 | {}\n\n자체상품과 같은 제조사의 브랜드 제품을 식약처 신고 원재료로 대조합니다. 제조사 {}곳, 원재료 대조 {}건. 원재료 목록이 같아도 배합 비율은 다를 수 있습니다.\n",brand("tagline"),DATA.factory_hubs.len(),DATA.twins.len());
    for (kind, rows) in collections() {
        out += &format!("\n## {kind}\n");
        for v in rows {
            out += &format!("- [{}]({b}{})\n", title(kind, v), path_for(kind, v));
        }
    }
    out += &format!("\n## 장보기 모음\n- [레시피 전체 보기]({b}/recipes)\n");
    for recipe in recipes::all() {
        out += &format!("- [{}]({b}{})\n", recipe.title, recipe.path());
    }
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], out)
}
fn collections() -> [(&'static str, &'static [V]); 4] {
    [
        ("twins", &DATA.twins),
        ("factories", &DATA.factory_hubs),
        ("coupang", &DATA.coupang_categories),
        ("bulk", &DATA.bulk_items),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grade_boundaries_and_seed_labels_agree() {
        for (pct, label) in [
            (100.0, "원재료 목록 일치"),
            (99.9, "원재료 목록 일치"),
            (99.8, "원재료 대부분 일치"),
            (80., "원재료 대부분 일치"),
            (79.9, "원재료 일부 차이"),
            (70., "원재료 일부 차이"),
            (69.9, "같은 제조사, 다른 레시피"),
        ] {
            assert_eq!(IngredientMatch::from_pct(pct).label(), label);
        }
        for pair in &DATA.twins {
            assert_eq!(
                IngredientMatch::from_pct(pair["match_pct"].as_f64().unwrap()).label(),
                text(pair, "tier_label")
            );
        }
    }
}

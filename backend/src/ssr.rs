//! Direction C uses the same server-rendered document for direct requests and history navigation.
mod detail;
mod home;
mod policies;
mod visuals;
use super::{escape_html as esc, format_krw, AppState};
use crate::direction_c::{array, text, Filters, DATA};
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
fn label(v: &V, k: &str) -> String {
    let s = field(v, k);
    if s.is_empty() {
        "자료 없음".into()
    } else {
        s
    }
}
fn name(v: &V) -> &str {
    v["title"]
        .as_str()
        .or(v["product_name"].as_str())
        .unwrap_or("")
}
fn month(date: &str) -> String {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map(|d| d.format("%Y-%m").to_string())
        .unwrap_or_default()
}
fn factory_line(v: &V) -> String {
    format!(
        r#"<span class="mw-eq-op">=</span>&nbsp;{}"#,
        field(v, "display_factory")
    )
}
fn peer_note(v: &V, ending: &str) -> String {
    let peer = text(v, "display_peer");
    if peer.is_empty() {
        return String::new();
    }
    let consonant = peer
        .chars()
        .last()
        .map(|ch| ch as u32)
        .is_some_and(|n| (0xac00..=0xd7a3).contains(&n) && (n - 0xac00) % 28 != 0);
    format!(
        "<small>{}{} 같은 곳{ending}</small>",
        esc(peer),
        if consonant { "과" } else { "와" }
    )
}
fn item_path(v: &V) -> String {
    format!(
        "/{}/{}",
        if v["cost_type"].is_string() {
            "cost"
        } else {
            "pb"
        },
        text(v, "slug")
    )
}
fn link(url: &str, title: &str) -> String {
    format!("<a href=\"{}\">{}</a>", esc(url), esc(title))
}
fn drawer(title: &str, content: &str) -> String {
    format!("<details class=\"mw-drawer\"><summary>{title}</summary><div class=\"mw-drawer-body\">{content}</div></details>")
}
fn sla() -> String {
    let p = &DATA.sla_policy;
    format!("<dl class=\"mw-kv\"><div><dt>식약처 기록</dt><dd>{} (품목 {}, 회수 {})</dd></div><div><dt>PB 기준가</dt><dd>{}. 90일부터 참고 기준가로 표시합니다.</dd></div><div><dt>원물 환산가</dt><dd>{}. 180일 초과 시 이전 기준가로 표시합니다.</dd></div></dl>",field(p,"tier1_api"),esc(&DATA.api_synced_at),esc(&DATA.recall_checked_at),field(p,"tier2_pb_price"),field(p,"tier3_cost_snapshot"))
}
struct Page {
    title: String,
    desc: String,
    body: String,
    graph: Vec<V>,
}
fn document(p: Page, path: &str, base: &str, template: &str) -> String {
    let title = format!("{} | {}", esc(&p.title), brand("name"));
    let url = esc(&format!("{base}{path}"));
    let desc = esc(&p.desc);
    let ld = json!({"@context":"https://schema.org","@graph":p.graph})
        .to_string()
        .replace('<', "\\u003c");
    let meta = format!(
        r##"<title>{title}</title><meta name="description" content="{desc}"><meta name="theme-color" content="#FFD400"><link rel="icon" href="/favicon.svg"><link rel="canonical" href="{url}"><meta property="og:type" content="website"><meta property="og:site_name" content="{}"><meta property="og:title" content="{title}"><meta property="og:description" content="{desc}"><meta property="og:url" content="{url}"><meta property="og:image" content="{}/og-card.svg"><meta name="twitter:card" content="summary_large_image"><script type="application/ld+json">{ld}</script>"##,
        brand("name"),
        esc(base)
    );
    let ticker = if path == "/"
        || ["/cost/", "/pb/", "/factory/"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
    {
        visuals::ticker()
    } else {
        String::new()
    };
    let body = format!(
        r#"<div id="root"><div class="dc-page"><header class="mw-header"><div class="mw-wrap mw-header-bar"><a class="mw-brand-mark" href="/"><span class="mw-brand-icon">M</span>{}<span class="mw-brand-tag">먹거리 가격, 공장 찾기</span></a><nav aria-label="주 메뉴"><a class="mw-nav-link" href="/">홈</a><a class="mw-nav-link" href="/methodology">데이터 기준</a><a class="mw-nav-link" href="/about">소개</a></nav></div></header>{ticker}<main class="mw-wrap" tabindex="-1">{}</main><footer class="mw-footer"><div class="mw-wrap mw-footer-inner"><strong>{} / {}</strong><nav aria-label="이용 안내"><a href="/about">소개</a> <a href="/methodology">데이터 기준</a> <a href="/privacy">개인정보처리방침</a> <a href="/terms">이용약관</a></nav></div></footer></div></div>"#,
        brand("name"),
        p.body,
        brand("name"),
        brand("english")
    );
    template
        .replace("<!--META_TAGS-->", &meta)
        .replace("<div id=\"root\"></div>", &body)
}
pub async fn page(State(state): State<Arc<AppState>>, OriginalUri(uri): OriginalUri) -> Response {
    let base = &state.cfg.public_base_url;
    let path = uri.path();
    let page = match path {
        "/" => match Query::<Filters>::try_from_uri(&uri) {
            Ok(Query(f)) => Some(home::home(f, base)),
            Err(error) => return error.into_response(),
        },
        "/about" | "/methodology" | "/privacy" | "/terms" => policies::policy(path),
        _ => match path.strip_prefix('/').and_then(|p| p.split_once('/')) {
            Some((kind @ ("cost" | "pb"), key)) => DATA
                .detail(kind == "cost", key)
                .await
                .map(|v| detail::item(&v, kind == "cost", path, base)),
            Some(("factory", key)) => DATA.factory(key).map(|v| detail::factory(&v, path, base)),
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
    paths.extend(DATA.costs.iter().chain(&DATA.pb_items).map(item_path));
    paths.extend(
        DATA.factories
            .iter()
            .take(65)
            .map(|f| format!("/factory/{}", text(f, "factory_key"))),
    );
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
pub async fn llms(State(s): State<Arc<AppState>>) -> String {
    let b = &s.cfg.public_base_url;
    let mut out = format!(
        "# {}\n\n> {}\n\n동일 공장 ≠ 동일 레시피. 임의 레시피를 추정하지 않습니다. {}. {}.\n\n## 갱신 기준\n",
        brand("name"),
        brand("tagline"),
        brand("engine1"),
        brand("engine2")
    );
    for k in ["tier1_api", "tier2_pb_price", "tier3_cost_snapshot"] {
        out += &format!("- {}\n", text(&DATA.sla_policy, k));
    }
    out += "\n## 원물 환산\n";
    for v in &DATA.costs {
        out += &format!(
            "- [{}]({b}{}) / {} / {} / {} / {}\n",
            name(v),
            item_path(v),
            text(v, "type_label"),
            text(v, "mfds_product_name"),
            text(v, "mfds_manufacturer"),
            text(v, "mfds_report_no")
        );
    }
    out += "\n## 대표 PB와 공장\n";
    for v in DATA
        .pb_items
        .iter()
        .filter(|x| x["featured"] == true)
        .take(12)
    {
        out += &format!(
            "- [{}]({b}{}) / [{}]({b}/factory/{}) / {}\n",
            name(v),
            item_path(v),
            text(v, "manufacturer"),
            text(v, "factory_key"),
            text(v, "report_no")
        );
    }
    out
}

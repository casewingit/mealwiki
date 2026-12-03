use super::*;
use crate::{
    db::{load_all_coupang_prices, Prices},
    direction_c::{bulk_sector, contains},
};
pub(super) fn icon(kind: &str, v: &V) -> String {
    let id = match kind {
        "twins" => text(v, "icon_kind"),
        "coupang" => match text(v, "id") {
            "chicken" => "chicken",
            "meat" => "sausage",
            "dairy" => "dairy",
            "bakery" => "bakery",
            "drink" => "drink",
            _ => "dumpling",
        },
        "bulk" => match bulk_sector(v) {
            "fried" => "fries",
            "snack" => "nacho",
            "dairy" => "yogurt",
            "drink" => "drink",
            s => s,
        },
        _ => "bowl",
    };
    format!(
        r#"<img src="/icons/food/{}.svg" alt="" width="28" height="28">"#,
        esc(id)
    )
}
fn pair_card(v: &V, prices: &Prices) -> String {
    let slug = text(v, "slug");
    let unit = |side| {
        prices
            .get(&format!("{slug}:{side}"))
            .and_then(|p| p.unit_price_100g)
    };
    let grade = IngredientMatch::from_pct(v["match_pct"].as_f64().expect("graded pair"));
    let summary = match (unit("pb"), unit("nb")) {
        (Some(a), Some(b)) => format!("100g당 자체상품 {a}원, 브랜드 {b}원"),
        _ => grade.summary(v),
    };
    let retailer = if v["is_coupang"] == true {
        "쿠팡"
    } else {
        v["retailer"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("마트, 편의점")
    };
    format!(
        r#"<a class="mw-card mw-card-pair" href="{}"><div class="mw-card-top"><span class="mw-icon-box">{}</span><span class="mw-pill {}">{}</span></div><h3 class="mw-card-title">{}</h3><p class="mw-card-ref">비교 브랜드: {}</p><p class="mw-card-meta">{} 제조 / {summary}</p><div class="mw-card-foot">{} 자체상품<span class="mw-card-cta">자세히 보기 →</span></div></a>"#,
        path_for("twins", v),
        icon("twins", v),
        grade.pill(),
        grade.label(),
        field(v, "pb_name"),
        field(v, "nb_name"),
        esc(text(v, "display_factory").trim_end_matches(" 공장")),
        esc(retailer)
    )
}
pub(super) fn grid(
    kind: &str,
    rows: impl IntoIterator<Item = impl std::borrow::Borrow<V>>,
    prices: &Prices,
) -> String {
    let mut cards = String::new();
    for r in rows {
        let v = r.borrow();
        if kind == "twins" {
            cards += &pair_card(v, prices);
            continue;
        }
        let (badge, head, meta, foot) = match kind {
            "factories" => (
                format!("자체상품 {}개", v["total_pb"]),
                title(kind, v),
                field_value(v, "top_types"),
                format!("1:1 비교 {}건", v["twin_count"]),
            ),
            "coupang" => (
                format!("{}개 상품", v["total_count"]),
                title(kind, v),
                format!(
                    r#"대기업 공장 {}%<div class="mw-ratio-bar"><div class="mw-ratio-fill" style="width:{}%"></div></div>"#,
                    v["famous_ratio_pct"], v["famous_ratio_pct"]
                ),
                format!("1:1 비교 {}건", v["twin_count"]),
            ),
            _ => (
                field(v, "servings_badge"),
                title(kind, v),
                field(v, "pack_headline"),
                field(v, "pack_price_band"),
            ),
        };
        let meta_html = if meta.is_empty() {
            String::new()
        } else {
            format!(r#"<div class="mw-card-meta">{meta}</div>"#)
        };
        cards += &format!(
            r#"<a class="mw-card" href="{}"><div class="mw-card-top"><span class="mw-icon-box">{}</span><span class="mw-pill mw-pill-soft">{badge}</span></div><h3 class="mw-card-title">{head}</h3>{meta_html}<div class="mw-card-foot">{foot}<span class="mw-card-cta">자세히 보기 →</span></div></a>"#,
            path_for(kind, v),
            icon(kind, v)
        );
    }
    if cards.is_empty() {
        return "<p>일치하는 항목이 없습니다.</p>".into();
    }
    format!(r#"<div class="mw-grid-3">{cards}</div>"#)
}
fn chips(path: &str, f: &Filters) -> String {
    let mut out = String::new();
    for (k, val, label) in [
        ("filter", "", "전체"),
        ("filter", "coupang", "쿠팡 곰곰, 탐사"),
        ("filter", "twin", "원재료 대부분 일치 이상"),
        ("filter", "diff", "원재료 차이 있음"),
        ("category", "meat", "육가공"),
        ("category", "dairy", "유제품"),
        ("category", "meal", "만두, 간편식"),
        ("category", "chicken", "치킨"),
    ] {
        let mut q = url::form_urlencoded::Serializer::new(String::new());
        if !val.is_empty() {
            q.append_pair(k, val);
        }
        if !f.q.is_empty() {
            q.append_pair("q", &f.q);
        }
        let active = (if k == "filter" {
            &f.filter
        } else {
            &f.category
        }) == val
            && (!val.is_empty() || f.category.is_empty());
        out += &format!(
            r#"<a class="mw-fchip" href="{path}?{}#pairs" aria-current="{}">{label}</a>"#,
            esc(&q.finish()),
            if active { "true" } else { "false" }
        );
    }
    format!(r#"<nav class="mw-filter-chips">{out}</nav>"#)
}
pub(super) fn kpis(items: impl IntoIterator<Item = (&'static str, String)>) -> String {
    let cells=items.into_iter().map(|(k,v)|format!(r#"<div class="mw-kpi"><span class="mw-kpi-label">{k}</span><strong class="mw-kpi-val">{v}</strong></div>"#)).collect::<String>();
    format!(r#"<div class="mw-kpi-row">{cells}</div>"#)
}
pub(super) async fn card_prices(pool: &sqlx::SqlitePool) -> Prices {
    let mut prices = load_all_coupang_prices(pool).await.unwrap_or_default();
    if !prices.is_empty() {
        let slots = crate::direction_c::slots().await;
        prices.retain(|_, p| {
            let slot = &slots["twins"][&p.slug];
            slot["track_via_api"] == true
                && slot[format!("{}_search_keyword", p.side)] == p.keyword
                && crate::direction_c::partner(&p.product_url)
        });
    }
    prices
}
pub(super) async fn listing(path: &str, f: &Filters, pool: &sqlx::SqlitePool) -> Page {
    let prices = card_prices(pool).await;
    if path == "/factories" {
        return page_of(
            "제조사별 자체상품",
            "제조사별 자체상품 목록",
            format!(
                r#"<header class="mw-home-hero"><span class="mw-eyebrow">제조사 39곳</span><h1 class="mw-h1">제조사별 자체상품</h1></header>{}"#,
                grid("factories", &DATA.factory_hubs, &prices)
            ),
        );
    }
    let home = path == "/";
    let s = &DATA.stats;
    let eyebrow = if home {
        format!(
            "식약처 등록 자료 대조 ({}개 제조사, {}건 대조)",
            s["factory_hubs_count"], s["twins_total"]
        )
    } else {
        format!("식약처 신고 원재료 {}건 비교", s["twins_total"])
    };
    let heading = if home {
        "같은 공장, <mark>다른 브랜드</mark>"
    } else {
        "원재료 대조"
    };
    let desc = "이 자체상품, 어느 유명 제조사가 같은 원재료로 만들었을까? 식약처 신고 원재료와 영양성분으로 확인하세요.";
    let mut b = format!(
        r#"<section class="mw-home-hero"><span class="mw-eyebrow">{eyebrow}</span><h1 class="mw-h1">{heading}</h1><p class="mw-lead">{desc}</p><form class="mw-search-box" action="{path}" role="search"><input class="mw-search-input" name="q" type="search" aria-label="상품과 공장 검색" placeholder="상품이나 공장 이름 검색 (예: 로스구이 햄, 마니커)" value="{}"><button class="mw-search-btn">검색</button></form></section>"#,
        esc(&f.q)
    );
    let rows = DATA.twins_filtered(f);
    if home && !f.q.trim().is_empty() {
        let mut hits = String::new();
        for (kind, list) in [
            ("twins", &DATA.twins),
            ("coupang", &DATA.coupang_categories),
            ("factories", &DATA.factory_hubs),
        ] {
            let (keys, label): (&[&str], _) = match kind {
                "twins" => (&["pb_name", "nb_name", "display_factory"], "원재료 대조"),
                "factories" => (&["display_factory"], "제조사"),
                _ => (&[], "쿠팡 자체상품"),
            };
            let mut links = String::new();
            for v in list {
                if kind == "coupang" {
                    for item in array(&v["items"]).iter().filter(|r| {
                        contains(
                            r,
                            &f.q,
                            &["display_name", "product_name", "display_factory"],
                        )
                    }) {
                        links += &format!(
                            "<li><a href=\"{}\">{}</a></li>",
                            path_for(kind, v),
                            field(item, "display_name")
                        );
                    }
                } else if contains(v, &f.q, keys) {
                    links += &format!(
                        "<li><a href=\"{}\">{}</a></li>",
                        path_for(kind, v),
                        title(kind, v)
                    );
                }
            }
            if !links.is_empty() {
                hits += &format!("<h3>{label}</h3><ul>{links}</ul>");
            }
        }
        if hits.is_empty() {
            hits = "검색 결과가 없습니다.".into()
        }
        b += &section("통합 검색 결과", hits);
    }
    let mut pairs = chips(path, f);
    pairs += &grid(
        "twins",
        rows.into_iter().take(if home { 16 } else { usize::MAX }),
        &prices,
    );
    if home {
        pairs += &format!(
            "<a class=\"mw-more\" href=\"/twins\">전체 {}건 모두 보기 →</a>",
            s["twins_total"]
        );
    }
    b += &format!("<div id=\"pairs\">{}</div>", section("원재료 대조", pairs));
    if home {
        b += &format!(
            "<div id=\"coupang\">{}</div>",
            section(
                "쿠팡 자체상품 제조사",
                grid("coupang", &DATA.coupang_categories, &prices)
            )
        );
        b += &section(
            "제조사별 자체상품",
            grid("factories", DATA.factory_hubs.iter().take(12), &prices)
                + &format!(
                    "<a class=\"mw-more\" href=\"/factories\">전체 {}개 제조사 보기 →</a>",
                    s["factory_hubs_count"]
                ),
        );
    }
    page_of(
        if home {
            brand("tagline")
        } else {
            "원재료 대조"
        },
        desc,
        b,
    )
}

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
pub(super) fn grid(
    kind: &str,
    rows: impl IntoIterator<Item = impl std::borrow::Borrow<V>>,
    prices: &Prices,
) -> String {
    let mut cards = String::new();
    for r in rows {
        let v = r.borrow();
        let (badge, head, meta, foot) = match kind {
            "twins" => {
                let slug = text(v, "slug");
                let units = |side| {
                    prices
                        .get(&format!("{slug}:{side}"))
                        .and_then(|p| p.unit_price_100g)
                };
                let note = match (units("pb"), units("nb")) {
                    (Some(a), Some(b)) => format!("100g당 자체상품 {a}원 / 브랜드 {b}원"),
                    _ => format!(
                        "공통 {}종 / 자체상품에만 {}종 / 브랜드에만 {}종{}",
                        v["common_count"],
                        array(&v["only_pb_ingredients"]).len(),
                        array(&v["only_nb_ingredients"]).len(),
                        ["pb_nutrition", "nb_nutrition"]
                            .iter()
                            .find_map(|k| {
                                let n = &v[k];
                                let kcal = text(n, "kcal").parse::<f64>().ok()?;
                                Some(format!(
                                    " / {} {}당 {kcal}kcal",
                                    if *k == "pb_nutrition" {
                                        "자체상품"
                                    } else {
                                        "브랜드"
                                    },
                                    field(n, "serving_size")
                                ))
                            })
                            .unwrap_or_default()
                    ),
                };
                (
                    format!(
                        "원재료 {}% 일치 ({}/{})",
                        field_value(v, "match_pct"),
                        v["common_count"],
                        v["union_count"]
                    ),
                    format!(
                        "{}<small class=\"mw-versus\">vs</small>{}",
                        field(v, "pb_name"),
                        field(v, "nb_name")
                    ),
                    note,
                    field(v, "display_factory"),
                )
            }
            "factories" => (
                format!("마트 상품 {}개", v["total_pb"]),
                title(kind, v),
                field_value(v, "top_types"),
                format!("검수 비교 {}쌍", v["twin_count"]),
            ),
            "coupang" => (
                format!("{}개 상품", v["total_count"]),
                title(kind, v),
                format!(
                    r#"대기업 공장 {}%<div class="mw-ratio-bar"><div class="mw-ratio-fill" style="width:{}%"></div></div>"#,
                    v["famous_ratio_pct"], v["famous_ratio_pct"]
                ),
                format!("검수 비교 {}쌍", v["twin_count"]),
            ),
            _ => (
                field(v, "servings_badge"),
                title(kind, v),
                field(v, "pack_headline"),
                field(v, "pack_price_band"),
            ),
        };
        cards += &format!(
            r#"<a class="mw-card" href="{}"><div class="mw-card-top"><span class="mw-icon-box">{}</span><span class="mw-pill mw-pill-soft">{badge}</span></div><h3 class="mw-card-title">{head}</h3><div class="mw-card-meta">{meta}</div><div class="mw-card-foot">{foot}<span class="mw-card-cta">자세히 보기 →</span></div></a>"#,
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
        ("filter", "twin", "원재료 80%+"),
        ("filter", "diff", "레시피 차이 대조군"),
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
pub(super) async fn listing(path: &str, f: &Filters, pool: &sqlx::SqlitePool) -> Page {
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
    if path == "/factories" {
        return page_of(
            "공장 족보",
            "대기업 공장별 장보기 족보",
            format!(
                r#"<header class="mw-home-hero"><span class="mw-eyebrow">공장 39곳</span><h1 class="mw-h1">대기업 공장별 장보기 족보</h1></header>{}"#,
                grid("factories", &DATA.factory_hubs, &prices)
            ),
        );
    }
    let home = path == "/";
    let heading = if home {
        "같은 공장, <mark>다른 브랜드</mark>"
    } else {
        "검증된 1:1 쌍둥이 비교"
    };
    let desc = "마트 자체상품과 브랜드 제품, 식약처 신고 원재료로 어디까지 같은지 확인하세요.";
    let mut b = format!(
        r#"<section class="mw-home-hero"><span class="mw-eyebrow">식약처 등록 자료 대조</span><h1 class="mw-h1">{heading}</h1><p class="mw-lead">{desc}</p><form class="mw-search-box" action="{path}" role="search"><input class="mw-search-input" name="q" type="search" aria-label="상품과 공장 검색" placeholder="상품이나 공장 이름 검색 (예: 로스구이 햄, 마니커)" value="{}"><button class="mw-search-btn">검색</button></form></section>"#,
        esc(&f.q)
    );
    let rows = DATA.twins_filtered(f);
    if home && !f.q.trim().is_empty() {
        let mut hits = String::new();
        for (kind, list) in collections() {
            let (keys, label): (&[&str], _) = match kind {
                "twins" => (&["pb_name", "nb_name", "display_factory"], "쌍둥이 비교"),
                "factories" => (&["display_factory"], "공장"),
                "bulk" => (&["title", "raw_product"], "업소용"),
                _ => (&[], "쿠팡 상품"),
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
    if home {
        let s = &DATA.stats;
        b += &kpis([
            ("검수된 쌍둥이", format!("{}쌍", s["twins_total"])),
            ("쿠팡 곰곰, 탐사", format!("{}쌍", s["twins_coupang"])),
            ("대기업 공장", format!("{}곳", s["factory_hubs_count"])),
            ("업소용 쟁여템", format!("{}선", s["bulk_stockup_verified"])),
        ]);
    }
    let mut pairs = chips(path, f);
    pairs += &grid(
        "twins",
        rows.into_iter().take(if home { 16 } else { usize::MAX }),
        &prices,
    );
    if home {
        pairs += "<a class=\"mw-more\" href=\"/twins\">전체 77쌍 모두 보기 →</a>";
    }
    b += &format!(
        "<div id=\"pairs\">{}</div>",
        section("검증된 1:1 쌍둥이 비교", pairs)
    );
    if home {
        b += &format!(
            "<div id=\"coupang\">{}</div>",
            section(
                "쿠팡 곰곰, 탐사 종류별 전수조사",
                grid("coupang", &DATA.coupang_categories, &prices)
            )
        );
        b += &section(
            "대기업 공장별 장보기 족보",
            grid("factories", DATA.factory_hubs.iter().take(12), &prices)
                + "<a class=\"mw-more\" href=\"/factories\">전체 39개 공장 보기 →</a>",
        );
        b += &format!(
            "<div id=\"bulk\">{}</div>",
            section(
                "검증된 업소용 대용량 쟁여템 12선",
                grid("bulk", &DATA.bulk_items, &prices)
            )
        );
    }
    page_of(
        if home {
            brand("tagline")
        } else {
            "쌍둥이 비교"
        },
        desc,
        b,
    )
}

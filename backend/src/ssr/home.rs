use super::*;
use crate::{
    db::{load_all_coupang_prices, Prices},
    direction_c::{bulk_sector, contains, product_image, safe_image, tracked_price},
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
    food_icon(id)
}
fn food_icon(id: &str) -> String {
    format!(
        r#"<img src="/icons/food/{}.svg" alt="" width="28" height="28">"#,
        esc(id)
    )
}
// Specific preparations win over broad reporting types: a chicken nugget and a
// hamburger patty can both be registered as minced meat products.
fn food_photo(v: &V) -> &'static str {
    let names = [text(v, "slug"), text(v, "pb_name"), text(v, "nb_name")];
    let named = |words: &[&str]| names.iter().any(|n| words.iter().any(|w| n.contains(w)));
    if named(&["nugget", "너겟", "텐더"]) {
        return "/images/foods/food-nugget.jpg";
    }
    if named(&["우동", "전골", "삼계탕", "찌개"]) {
        return "/images/foods/food-udon.jpg";
    }
    if named(&["떡볶이", "볶음", "마라샹궈", "제육", "감바스", "장조림"]) {
        return "/images/foods/food-tteokbokki.jpg";
    }
    if named(&["닭다리"]) {
        return "/images/foods/food-wings.jpg";
    }
    match text(v, "product_type") {
        "프레스햄" | "햄" => "/images/foods/food-ham.jpg",
        "소시지" => "/images/foods/food-sausage.jpg",
        "베이컨류" => "/images/foods/food-bacon.jpg",
        "분쇄가공육제품" => "/images/foods/food-tteokgalbi.jpg",
        "양념육" => "/images/foods/food-wings.jpg",
        "만두" => "/images/foods/food-mandu.jpg",
        "가공유" | "발효유" | "농후발효유" => "/images/foods/food-milk.jpg",
        "가공두유" | "혼합음료" | "탄산음료" => "/images/foods/food-soymilk.jpg",
        "가공치즈" => "/images/foods/food-cheese.jpg",
        "빵류" => "/images/foods/food-bread.jpg",
        "김치" => "/images/foods/food-udon.jpg",
        "소스" => "/images/foods/food-tteokbokki.jpg",
        "즉석조리식품" | "어묵" => "/images/foods/food-gimmari.jpg",
        _ => match text(v, "category_id") {
            "meat" => "/images/foods/food-ham.jpg",
            "dairy" => "/images/foods/food-milk.jpg",
            "chicken" => "/images/foods/food-wings.jpg",
            "bakery" => "/images/foods/food-bread.jpg",
            "drink" => "/images/foods/food-soymilk.jpg",
            _ => "/images/foods/food-gimmari.jpg",
        },
    }
}

// The local representative photo stays beneath the optional package image.
pub(super) fn product_visual(v: &V, image: &str, class: &str) -> String {
    let photo = if safe_image(image) {
        format!(
            r#"<img class="{class}" data-photo src="{}" alt="" referrerpolicy="no-referrer" loading="lazy">"#,
            esc(image)
        )
    } else {
        String::new()
    };
    format!(
        r#"<span class="mw-product-art" aria-hidden="true"><img class="mw-studio-photo" src="{}" alt="" loading="lazy">{photo}</span>"#,
        food_photo(v)
    )
}

const FEATURED: [&str; 16] = [
    "gomgom-flat-tteokgalbi",
    "gomgom-prebiotics-milk",
    "gomgom-galbi-mandu",
    "gomgom-bear-nugget",
    "gomgom-roast-ham",
    "gomgom-cheddar-cheese",
    "gomgom-buffalo-wings",
    "gomgom-milk-bread",
    "gomgom-brunch-wurst",
    "sevenselect-strawberry-milk",
    "gomgom-beef-tteokbokki",
    "gomgom-namdo-tteokgalbi",
    "gomgom-frank-sausage",
    "gomgom-kimchi-udon-pot",
    "gomgom-garlic-ham",
    "gomgom-gimmari",
];
// Row-major cycle; each desktop lane receives one long, two medium and one square.
const ASPECTS: [&str; 16] = [
    "2/3", "1/1", "4/5", "4/5", "1/1", "4/5", "2/3", "1/1", "4/5", "2/3", "1/1", "4/5", "4/5",
    "4/5", "4/5", "2/3",
];

fn pair_card(v: &V, prices: &Prices, slot: &V, index: usize) -> String {
    let slug = text(v, "slug");
    let price = |side| prices.get(&format!("{slug}:{side}"));
    let image =
        |side| product_image(price(side), text(slot, &format!("{side}_image_url"))).unwrap_or("");
    let category = match text(v, "category_id") {
        "meat" => "육가공",
        "dairy" => "유제품",
        "meal" => "간편식",
        "chicken" => "치킨",
        "bakery" => "베이커리",
        "drink" => "음료",
        _ => "식품",
    };
    let label = match price("pb").and_then(|p| p.unit_price_100g) {
        Some(unit) => format!("100g당 {unit}원"),
        None => format!(
            r#"<time datetime="{0}">{0}</time>"#,
            esc(&DATA.api_synced_at)
        ),
    };
    format!(
        r#"<a class="mw-find-card" href="{}" style="--mw-find-ratio:{}"><span class="mw-find-media" aria-hidden="true">{}</span><span class="mw-find-title"><small>{category} / 기준 브랜드</small><strong>{}</strong></span><span class="mw-find-glass"><span class="mw-find-thumbs">{}{}</span><span class="mw-find-label">{label}</span><span aria-hidden="true">↗</span></span></a>"#,
        path_for("twins", v),
        ASPECTS[index % ASPECTS.len()],
        product_visual(v, image("nb"), "mw-find-photo"),
        field(v, "nb_name"),
        product_visual(v, image("nb"), "mw-product-photo"),
        product_visual(v, image("pb"), "mw-product-photo"),
    )
}

pub(super) fn discovery_grid<'a>(rows: impl IntoIterator<Item = &'a V>, prices: &Prices) -> String {
    discovery_with_slots(rows, prices, &V::Null)
}

fn discovery_with_slots<'a>(
    rows: impl IntoIterator<Item = &'a V>,
    prices: &Prices,
    slots: &V,
) -> String {
    let mut lanes = [const { String::new() }; 4];
    for (i, row) in rows.into_iter().enumerate() {
        lanes[i % 4] += &pair_card(row, prices, &slots["twins"][text(row, "slug")], i);
    }
    if lanes[0].is_empty() {
        return "<p>일치하는 항목이 없습니다.</p>".into();
    }
    // Two mobile stacks, each split into two independent lanes on wider screens.
    let stacks = lanes.as_chunks::<2>().0.iter().map(|cols| {
        format!(r#"<div class="mw-find-stack"><div class="mw-find-lane">{}</div><div class="mw-find-lane">{}</div></div>"#, cols[0], cols[1])
    }).collect::<String>();
    format!(r#"<div class="mw-find-grid">{stacks}</div>"#)
}

fn picks() -> String {
    let mut cards = String::new();
    for (href, title, desc, cover) in [
        (
            "/coupang/meat",
            "쿠팡 곰곰 육가공",
            "쿠팡 육가공을 만드는 제조사를 확인하세요.",
            "pick-meat.jpg",
        ),
        (
            "/twins?filter=twin",
            "목우촌과 파스퇴르 원재료 목록 일치",
            "두 브랜드의 신고 목록이 일치하는 대체품부터 살펴보세요.",
            "pick-match.jpg",
        ),
        (
            "/twins?filter=diff",
            "같은 제조사, 다른 레시피",
            "신고 원재료 차이를 먼저 확인할 품목을 모았어요.",
            "pick-diff.jpg",
        ),
    ] {
        cards += &format!(
            r#"<a class="mw-card mw-pick" href="{href}"><span class="mw-pick-visual" aria-hidden="true"><img src="/images/picks/{cover}" alt="" loading="lazy"></span><span class="mw-pick-copy"><strong class="mw-card-title">{title}</strong><span class="mw-card-meta">{desc}</span></span></a>"#
        );
    }
    section(
        "장보기 모음",
        format!(r#"<div class="mw-pick-grid">{cards}</div>"#),
    )
}
pub(super) fn grid(
    kind: &str,
    rows: impl IntoIterator<Item = impl std::borrow::Borrow<V>>,
) -> String {
    let mut cards = String::new();
    for r in rows {
        let v = r.borrow();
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
pub(super) async fn card_prices(pool: &sqlx::SqlitePool, slots: &V) -> Prices {
    let mut prices = load_all_coupang_prices(pool).await.unwrap_or_default();
    prices.retain(|_, p| {
        let slot = &slots["twins"][&p.slug];
        tracked_price(p, slot, text(slot, &format!("{}_search_keyword", p.side)))
    });
    prices
}
pub(super) async fn listing(path: &str, f: &Filters, pool: &sqlx::SqlitePool) -> Page {
    if path == "/factories" {
        return page_of(
            "제조사별 자체상품",
            "제조사별 자체상품 목록",
            format!(
                r#"<header class="mw-home-hero"><span class="mw-eyebrow">제조사 39곳</span><h1 class="mw-h1">제조사별 자체상품</h1></header>{}"#,
                grid("factories", &DATA.factory_hubs)
            ),
        );
    }
    let slots = crate::direction_c::slots().await;
    let prices = card_prices(pool, &slots).await;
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
        "익숙한 브랜드,<br><mark>같은 제조사의 대체품</mark>"
    } else {
        "원재료 대조"
    };
    let desc = "기준 상품을 찾고 신고 원재료를 나란히 비교하세요.";
    let mut b = format!(
        r#"<section class="mw-home-hero mw-search-hero"><span class="mw-eyebrow">{eyebrow}</span><h1 class="mw-h1">{heading}</h1><p class="mw-lead">{desc}</p><form class="mw-search-box" action="{path}" role="search"><input class="mw-search-input" name="q" type="search" aria-label="상품과 공장 검색" placeholder="상품명 또는 제조사 검색" value="{}"><button class="mw-search-btn">검색</button></form></section>"#,
        esc(&f.q)
    );
    if home {
        b += &picks();
    }
    let mut rows = DATA.twins_filtered(f);
    if home && f.q.trim().is_empty() && f.filter.is_empty() && f.category.is_empty() {
        rows.sort_by_key(|v| {
            FEATURED
                .iter()
                .position(|s| *s == text(v, "slug"))
                .unwrap_or(usize::MAX)
        });
    }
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
    let mut pairs = format!(
        r#"<p class="mw-card-meta">대표 식품 예시 이미지 (쿠팡 API 연동 시 실물 상품 사진 자동 반영)</p><div class="mw-filter-bar">{}<span class="mw-pill mw-pill-neutral">식약처 자료 확인 {}</span></div>"#,
        chips(path, f),
        esc(&DATA.api_synced_at)
    );
    pairs += &discovery_with_slots(
        rows.into_iter()
            .take(if home { FEATURED.len() } else { usize::MAX }),
        &prices,
        &slots,
    );
    if home {
        pairs += &format!(
            "<a class=\"mw-more\" href=\"/twins\">전체 {}건 모두 보기 →</a>",
            s["twins_total"]
        );
    }
    b += &format!("<div id=\"pairs\">{}</div>", section("발견 피드", pairs));
    if home {
        b += &format!(
            "<div id=\"coupang\">{}</div>",
            section(
                "쿠팡 자체상품 제조사",
                grid("coupang", &DATA.coupang_categories)
            )
        );
        b += &section(
            "제조사별 자체상품",
            grid("factories", DATA.factory_hubs.iter().take(12))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_images_without_api_tracking() {
        let slot = json!({"nb_image_url": "https://example.com/nb.jpg", "pb_image_url": "https://example.com/pb.jpg", "track_via_api": false});
        let pair = &DATA.twins[0];
        let card = pair_card(pair, &Prices::default(), &slot, 0);
        assert!(
            card.contains(r#"class="mw-find-photo" data-photo src="https://example.com/nb.jpg""#)
        );
        assert!(card
            .contains(r#"class="mw-product-photo" data-photo src="https://example.com/pb.jpg""#));
        let unsafe_slot = json!({"nb_image_url": "http://example.com/nb.jpg"});
        assert!(!pair_card(pair, &Prices::default(), &unsafe_slot, 0).contains("data-photo"));
    }
}

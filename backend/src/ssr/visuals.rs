//! Optional presentation blocks: callers can omit each without changing catalog data or routes.
use super::*;
mod flags;
mod icons;
pub(super) use flags::flag;
use icons::{category, icon};
pub(super) fn badge(v: &V) -> String {
    format!(r#"<span class="mw-cat-icon">{}</span>"#, icon(v, 20))
}
pub(super) fn thumbnail(v: &V) -> String {
    let src = field(&v["cta"], "image_url");
    let image = if src.is_empty() {
        String::new()
    } else {
        format!(
            r#"<img class="mw-cta-photo" src="{src}" alt="{} 상품 사진" loading="lazy" width="72" height="72" referrerpolicy="no-referrer">"#,
            field(v, "display_name")
        )
    };
    format!(
        r#"<div class="mw-cta-thumb"><span aria-hidden="true">{}<small>{}</small></span>{image}</div>"#,
        icon(v, 34),
        category(v)
    )
}
pub(super) fn units(v: &V) -> String {
    let (Some(a), Some(b)) = (
        v["store_price_krw"].as_f64(),
        v["home_unit_cost_krw"].as_f64(),
    ) else {
        return String::new();
    };
    let ratio = a / b.max(1.0);
    let svg = icon(v, 22);
    let mut badges = format!("<i>{svg}</i>").repeat(ratio.floor().clamp(1.0, 6.0) as usize);
    if ratio.fract() >= 0.25 {
        badges += &format!(r#"<i class="mw-unit-part">{svg}</i>"#);
    }
    format!(
        r#"<div class="mw-unit-visual"><div class="mw-unit-icons" aria-hidden="true">{badges}</div><p>사 먹는 값 1번으로 집에서 약 <b class="mw-unit-num">{ratio:.1}번</b> 먹어요</p></div>"#
    )
}
pub(super) fn nutrients(v: &V) -> String {
    let n = &v["nutrition"];
    if !n.is_object() {
        return String::new();
    };
    let mut cells = String::new();
    for (key, label, unit, reference) in [
        ("kcal", "열량", "kcal", 2000.),
        ("protein_g", "단백질", "g", 55.),
        ("sugar_g", "당류", "g", 100.),
        ("sodium_mg", "나트륨", "mg", 2000.),
    ] {
        let Some(value) = n[key]
            .as_f64()
            .or_else(|| text(n, key).parse::<f64>().ok())
            .filter(|x| x.is_finite() && *x >= 0.)
        else {
            continue;
        };
        cells += &format!(
            r#"<div><small>{label}</small><b class="mw-nutri-bar-val">{value}{unit}</b><span class="mw-nutri-track" title="{reference}{unit} 대비"><i style="width:{:.2}%"></i></span></div>"#,
            (value / reference * 100.).min(100.)
        );
    }
    if cells.is_empty() {
        return String::new();
    }
    format!(
        r#"<section class="mw-nutri-strip" aria-label="간단 영양정보"><small>{} 기준</small><div class="mw-nutri-cells">{cells}</div></section>"#,
        label(n, "serving_size")
    )
}
const PAIRS: [(&str, &str, &str, &str, &str); 7] = [
    (
        "momstouch-cajun-fries",
        "맘스터치 감튀",
        "gomgom-19860379001263",
        "곰곰 우유",
        "파스퇴르",
    ),
    (
        "cinema-nachos-ricos",
        "영화관 나초",
        "gomgom-19960262001848",
        "곰곰 윙봉",
        "마니커",
    ),
    (
        "cafe-plain-croffle-bridor",
        "카페 크로플",
        "gomgom-20000498027413",
        "곰곰 갈비만두",
        "사조오양",
    ),
    (
        "starbucks-americano-tall",
        "스벅 아메리카노",
        "oneuljoeun-20090476011192",
        "오늘좋은 그릭",
        "풀무원다논",
    ),
    (
        "mcdonalds-hashbrown",
        "맥도날드 해쉬브라운",
        "gomgom-19980476001318",
        "곰곰 비엔나",
        "농협목우촌",
    ),
    (
        "lotteria-cheese-stick",
        "롯데리아 치즈스틱",
        "gomgom-2013026219374",
        "곰곰 떡갈비",
        "오뚜기",
    ),
    (
        "cafe-vanilla-latte",
        "카페 바닐라라떼",
        "kirkland-impkirk002",
        "커클랜드 주스",
        "트리탑",
    ),
];
pub(super) fn ticker() -> String {
    let mut chips = String::new();
    for (c, cl, p, pl, m) in PAIRS {
        if let Some(v) = DATA.costs.iter().find(|v| v["slug"] == c) {
            let row = DATA.snapshot(v, crate::direction_c::today());
            let value = if row["cost_stale_warning"] == true {
                "이전 가격".into()
            } else {
                format!("{}%↓", v["savings_pct"])
            };
            chips += &ticker_chip(v, cl, &value);
        }
        if let Some(v) = DATA
            .pb_items
            .iter()
            .find(|v| v["slug"] == p && v["recall_flag"] != true && v["discontinued_flag"] != true)
        {
            let maker = text(v, "display_factory");
            chips += &ticker_chip(
                v,
                pl,
                &format!("= {}", if maker.contains(m) { m } else { maker }),
            );
        }
    }
    if chips.is_empty() {
        return String::new();
    }
    let clone = chips.replace("<a ", "<a tabindex=\"-1\" ");
    format!(
        r#"<nav class="mw-ticker-bar" aria-label="가격과 공장 한눈에 보기"><div class="mw-wrap mw-ticker-inner"><div class="mw-ticker-viewport"><div class="mw-ticker-track"><div class="mw-ticker-group">{chips}</div><div class="mw-ticker-group mw-ticker-clone" aria-hidden="true">{clone}</div></div></div><button type="button" class="mw-ticker-toggle" aria-label="롤링 일시정지" aria-pressed="false"></button></div></nav>"#
    )
}
fn ticker_chip(v: &V, label: &str, val: &str) -> String {
    format!(
        r#"<a class="mw-ticker-chip" href="{}">{}{label} <b class="mw-ticker-val">{}</b></a>"#,
        esc(&item_path(v)),
        icon(v, 16),
        esc(val)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ticker_pairs_alternate_and_clone_is_not_keyboard_focusable() {
        let html = ticker();
        let (primary, clone) = html.split_once("mw-ticker-clone").unwrap();
        assert_eq!(primary.matches("class=\"mw-ticker-chip\"").count(), 14);
        assert_eq!(clone.matches("tabindex=\"-1\"").count(), 14);
        for (c, _, p, _, _) in PAIRS {
            assert!(
                primary.contains(&format!("/cost/{c}")) && primary.contains(&format!("/pb/{p}"))
            );
        }
    }
    #[test]
    fn category_fallback_flags_and_bounded_quantity_icons() {
        let row = &DATA.costs[0];
        assert_eq!(category(row), "감튀");
        assert_eq!(category(&V::Null), "먹거리");
        assert_ne!(flag(row), flag(&V::Null));
        let html = units(row);
        assert!(html.contains("5.3번"));
        assert_eq!(html.matches("mw-food-img").count(), 6);
        let mut row = row.clone();
        row["store_price_krw"] = json!(1234567);
        assert!(units(&row).matches("mw-food-img").count() <= 7);
    }
    #[test]
    fn gauges_only_render_measured_values_and_never_overfill() {
        assert!(nutrients(&V::Null).is_empty());
        let row = DATA
            .pb_items
            .iter()
            .find(|r| r["slug"] == "gomgom-19860379001263")
            .unwrap();
        let html = nutrients(row);
        assert_eq!(html.matches("mw-nutri-track").count(), 4);
        assert!(html.contains("100mL 기준"));
        assert!(nutrients(&json!({"nutrition":{"sugar_g":"125"}})).contains("width:100.00%"));
    }
    #[test]
    fn token_contrast_and_catalog_namespace_regression() {
        // Compute contrast from the actual shipped tokens, not copied color constants.
        let css = include_str!("../../../frontend/src/index.css");
        let palette = css
            .split_once(":root {")
            .unwrap()
            .1
            .split_once('}')
            .unwrap()
            .0;
        let lum = |name: &str| {
            let value = palette
                .split_once(&format!("--mw-{name}: #"))
                .unwrap()
                .1
                .split_once(';')
                .unwrap()
                .0;
            [0.2126, 0.7152, 0.0722]
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let n = u8::from_str_radix(&value[2 * i..2 * i + 2], 16).unwrap() as f64 / 255.;
                    w * if n <= 0.04045 {
                        n / 12.92
                    } else {
                        ((n + 0.055) / 1.055).powf(2.4)
                    }
                })
                .sum::<f64>()
        };
        for bg in ["wash", "paper"] {
            for color in ["muted", "danger", "ink"] {
                assert!((lum(bg) + 0.05) / (lum(color) + 0.05) >= 4.5);
            }
        }
        for name in ["mw-pages", "mw-policy", "mw-recall"] {
            assert!(css.contains(&format!(".{name} {{")));
        }
    }
}

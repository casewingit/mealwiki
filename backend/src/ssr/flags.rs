//! Country flag SVGs from lipis/flag-icons (MIT License), matching tripwiki family style.
//! Served locally from `/icons/flags/*.svg` (bundled via `frontend/public/icons/flags/`).
use super::*;

pub(crate) fn flag(v: &V) -> String {
    let country = v["origin_country"]
        .as_str()
        .unwrap_or_else(|| text(v, "mfds_country"));
    let code = match country {
        "대한민국" => Some("kr"),
        "미국" => Some("us"),
        "프랑스" => Some("fr"),
        "태국" => Some("th"),
        "네덜란드" => Some("nl"),
        "베트남" => Some("vn"),
        "스페인" => Some("es"),
        "캐나다" => Some("ca"),
        "이탈리아" => Some("it"),
        "캄보디아" => Some("kh"),
        "인도네시아" => Some("id"),
        "멕시코" => Some("mx"),
        "호주" => Some("au"),
        "벨기에" => Some("be"),
        "폴란드" => Some("pl"),
        "뉴질랜드" => Some("nz"),
        "칠레" => Some("cl"),
        _ => None,
    };
    match code {
        Some(cc) => format!(
            r#"<img class="mw-flag" src="/icons/flags/{cc}.svg" width="18" height="13" alt="" aria-hidden="true" decoding="async">"#
        ),
        None => r#"<svg class="mw-flag" width="18" height="13" viewBox="0 0 18 12" aria-hidden="true"><g fill="none" stroke="currentColor"><circle cx="9" cy="6" r="5"/><ellipse cx="9" cy="6" rx="2" ry="5"/><path d="M4 6h10"/></g></svg>"#.into(),
    }
}

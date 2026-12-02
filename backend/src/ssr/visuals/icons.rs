use super::*;
// Draw from the same 24-unit grid at ticker, card and thumbnail sizes.
struct Glyph(&'static str, &'static [&'static str], &'static str);
const GLYPHS: &[Glyph] = &[
    Glyph(
        "감자",
        &["감자튀김", "감튀", "해쉬", "어니언링"],
        "M6 12V5h3v6m1 0V3h3v8m2 0V5h3v7 M4 10l3 11h10l3-11q-8 5-16 0Z",
    ),
    Glyph(
        "치킨",
        &["치킨", "윙", "봉", "너겟", "텐더", "삼계탕", "닭"],
        "M11 13C6 7 12 2 16 3c6 0 7 8 2 11-2 2-5 2-7-1Z M11 13l-5 4c-4-1-5 3-2 4 1 2 4 1 4-2l5-5",
    ),
    Glyph(
        "나초",
        &["나초", "과자", "칩", "스낵"],
        "M3 18 13 3q1-1 2 1l6 15q0 2-2 2L4 20q-2 0-1-2Z M9 15h1m4-5h1m1 7h1",
    ),
    Glyph(
        "빵",
        &[
            "크로플",
            "크루아상",
            "베이글",
            "빵",
            "핫도그",
            "피자",
            "약과",
        ],
        "M5 12c-4-2-3-7 1-8q6-3 12 0c4 2 4 6 1 8v8H5Z M9 7l-1 3m6-4-1 3",
    ),
    Glyph(
        "커피",
        &["아메리카노", "라떼", "커피", "원두"],
        "M3 8h13v5a6 6 0 0 1-13 0Zm13 1h2c5 0 4 6-2 6 M3 21h16M7 5V3m5 2V2",
    ),
    Glyph(
        "음료",
        &[
            "에이드",
            "주스",
            "쥬스",
            "탄산",
            "아이스티",
            "소다",
            "두유",
            "차",
            "음료",
        ],
        "M5 7h14l-2 14H7Zm8 0 2-5h4 M7 12q3 2 6 0t5 0",
    ),
    Glyph(
        "유제품",
        &["우유", "가공유", "요거트", "아이스크림"],
        "M5 9l3-5V2h9v3l2 4v12H5Zm0 0h14M8 4h9m-3 1 1 4v12M7 13h5v4H7Z",
    ),
    Glyph(
        "치즈",
        &["치즈"],
        "M3 11 18 4q4 1 3 7v9H3Zm0 0h18M7 15h1m5 2h1m3-3h1",
    ),
    Glyph(
        "고기",
        &[
            "폭립",
            "소시지",
            "베이컨",
            "햄",
            "떡갈비",
            "삼겹살",
            "포장육",
        ],
        "M3 12q0-7 7-8c5-2 3 4 8 5 6 1 3 10-2 11-6 3-13-1-13-8Zm5-1c-2 3 1 5 3 3s0-5-3-3Z",
    ),
    Glyph(
        "한 끼",
        &["만두", "면", "국수", "볶음밥", "즉석조리", "밀키트"],
        "M2 16Q4 5 12 5t10 11q-10 8-20 0Z M7 9l2 4m3-7v5m5-3-2 5",
    ),
    Glyph(
        "소스",
        &["소스", "드레싱", "참치액", "조림장"],
        "M9 3h6v4l3 3v11H6V10l3-3Zm0 4h6M6 12h12v5H6Z",
    ),
    Glyph(
        "먹거리",
        &[],
        "M2 11h20q-1 9-10 9T2 11Zm6 10h8M8 7l1-4m4 4 1-5",
    ),
];
fn glyph(v: &V) -> &'static Glyph {
    for k in ["display_name", "product_type"] {
        let name = text(v, k);
        if let Some(g) = GLYPHS
            .iter()
            .find(|g| g.1.iter().any(|word| name.contains(word)))
        {
            return g;
        }
    }
    GLYPHS.last().unwrap()
}
pub(super) fn icon(v: &V, size: u8) -> String {
    format!(
        r#"<svg width="{size}" height="{size}" viewBox="0 0 24 24" aria-hidden="true" fill="var(--mw-brand)" stroke="var(--mw-ink)" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"><path d="{}"/></svg>"#,
        glyph(v).2
    )
}
pub(super) fn category(v: &V) -> &'static str {
    glyph(v).0
}

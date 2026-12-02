//! Food category icons from Microsoft Fluent UI Emoji Flat (MIT License).
//! Served locally from `/icons/food/*.svg` (bundled via `frontend/public/icons/food/`).
use super::*;

struct FoodIcon(&'static str, &'static str, &'static [&'static str]);

const ICONS: &[FoodIcon] = &[
    FoodIcon("fries", "감튀", &["감자튀김", "감튀"]),
    FoodIcon("hashbrown", "감자", &["해쉬", "해시브라운", "어니언링"]),
    FoodIcon(
        "chicken",
        "치킨",
        &["치킨", "윙", "봉", "너겟", "텐더", "삼계탕", "닭"],
    ),
    FoodIcon("nacho", "스낵", &["나초", "나쵸", "과자", "칩", "스낵"]),
    FoodIcon("croffle", "크로플", &["크로플", "크루아상"]),
    FoodIcon("bagel", "베이글", &["베이글"]),
    FoodIcon("hotdog", "핫도그", &["핫도그"]),
    FoodIcon("pizza", "피자", &["피자"]),
    FoodIcon("bakery", "빵", &["빵", "버거번", "약과", "도나스", "호빵"]),
    FoodIcon("coffee", "커피", &["아메리카노", "라떼", "커피", "원두"]),
    FoodIcon(
        "drink",
        "음료",
        &[
            "에이드",
            "주스",
            "쥬스",
            "탄산",
            "아이스티",
            "소다",
            "두유",
            "꿀물",
            "차",
            "음료",
        ],
    ),
    FoodIcon("yogurt", "디저트", &["요거트", "아이스크림", "아사이"]),
    FoodIcon("dairy", "우유", &["우유", "가공유"]),
    FoodIcon("cheese", "치즈", &["치즈"]),
    FoodIcon(
        "sausage",
        "소시지",
        &["소시지", "베이컨", "햄", "프랑크", "부어스트"],
    ),
    FoodIcon(
        "meat",
        "고기",
        &["폭립", "떡갈비", "삼겹살", "포장육", "양념육", "분쇄가공육"],
    ),
    FoodIcon("dumpling", "만두", &["만두", "왕교자", "교자"]),
    FoodIcon(
        "noodle",
        "한 끼",
        &[
            "냉면",
            "면",
            "국수",
            "칼국수",
            "우동",
            "볶음밥",
            "리조또",
            "즉석조리",
            "밀키트",
            "곰탕",
            "해장국",
            "마라샹궈",
        ],
    ),
    FoodIcon("sauce", "소스", &["소스", "드레싱", "참치액", "조림장", "양념"]),
    FoodIcon("bowl", "먹거리", &[]),
];

fn lookup(v: &V) -> &'static FoodIcon {
    for k in ["display_name", "product_type"] {
        let name = text(v, k);
        if let Some(entry) = ICONS
            .iter()
            .find(|g| g.2.iter().any(|word| name.contains(word)))
        {
            return entry;
        }
    }
    ICONS.last().unwrap()
}

pub(super) fn icon(v: &V, size: u8) -> String {
    let file = lookup(v).0;
    format!(
        r#"<img class="mw-food-img" src="/icons/food/{file}.svg" width="{size}" height="{size}" alt="" aria-hidden="true" decoding="async">"#
    )
}

pub(super) fn category(v: &V) -> &'static str {
    lookup(v).1
}

use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Catalog {
    trend_window: String,
    trend_basis: String,
    image_notice: String,
    recipes: Vec<Recipe>,
}

#[derive(Deserialize)]
pub(super) struct Recipe {
    pub(super) slug: String,
    pub(super) title: String,
    badge: String,
    source: String,
    summary: String,
    cook_time: String,
    servings: String,
    featured_on_home: bool,
    core_items: Vec<Item>,
    #[serde(default)]
    optional_items: Vec<String>,
    pantry_items: Vec<String>,
    steps: [String; 4],
}

#[derive(Deserialize)]
struct Item {
    name: String,
    twin_slug: Option<String>,
}

static RECIPES: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/recipes.json")).expect("valid recipe catalog")
});

pub(super) fn all() -> &'static [Recipe] {
    &RECIPES.recipes
}

impl Recipe {
    pub(super) fn path(&self) -> String {
        format!("/recipes/{}", esc(&self.slug))
    }

    fn cover(&self, lazy: bool) -> String {
        format!(
            r#"<img src="/images/recipes/recipe-{}.jpg" width="960" height="540" alt=""{}>"#,
            esc(&self.slug),
            if lazy { r#" loading="lazy""# } else { "" }
        )
    }

    fn badge(&self) -> String {
        format!(
            r#"<span class="mw-pill mw-pill-soft">{}</span>"#,
            esc(&self.badge)
        )
    }
}

fn cards(rows: impl IntoIterator<Item = &'static Recipe>, variant: &str) -> String {
    let cards = rows.into_iter().map(|r| format!(
        r#"<a class="mw-card mw-pick" href="{}"><span class="mw-pick-visual">{}</span><span class="mw-pick-copy">{}<strong class="mw-card-title">{}</strong><span class="mw-card-meta">핵심 구매 품목 {}개 / {}</span></span></a>"#,
        r.path(), r.cover(true), r.badge(), esc(&r.title), r.core_items.len(), esc(&r.summary),
    )).collect::<String>();
    format!(r#"<div class="mw-pick-grid mw-recipe-cards {variant}">{cards}</div>"#)
}

fn trend() -> String {
    format!(
        "{} ({})",
        esc(&RECIPES.trend_basis),
        esc(&RECIPES.trend_window)
    )
}

pub(super) fn home_picks() -> String {
    format!(
        r#"<section class="mw-sec"><div class="mw-sec-head"><h2>장보기 모음</h2><a class="mw-more" href="/recipes">전체 {}개 보기 →</a></div><p class="mw-card-meta mw-recipe-notice">{}</p>{}</section>"#,
        all().len(),
        esc(&RECIPES.image_notice),
        cards(
            all().iter().filter(|r| r.featured_on_home),
            "mw-recipe-home"
        )
    )
}

pub(super) fn listing() -> Page {
    let description = "식품사와 방송 등 1차 출처에 소개된 레시피를 장보기 목록으로 정리했습니다.";
    page_of(
        "장보기 모음",
        description,
        format!(
            r#"<section class="mw-home-hero"><span class="mw-eyebrow">1차 출처 레시피 / Tier 1</span><h1 class="mw-h1">장보기 모음</h1><p class="mw-lead">{description}</p><div class="mw-hero-note mw-recipe-notice"><p>{}</p><p>{}</p></div></section>{}"#,
            trend(),
            esc(&RECIPES.image_notice),
            cards(all(), "mw-recipe-list")
        ),
    )
}

pub(super) fn detail(slug: &str, slots: &V) -> Option<Page> {
    let r = all().iter().find(|r| r.slug == slug)?;
    let mut body = format!(
        r#"<article class="mw-recipe-detail"><nav class="mw-crumb" aria-label="현재 위치"><a href="/">홈</a> / <a href="/recipes">장보기 모음</a> / <span aria-current="page">{title}</span></nav><header class="mw-recipe-hero"><div class="mw-pick-visual">{cover}</div><div class="mw-recipe-intro">{badge}<h1 class="mw-h1">{title}</h1><p class="mw-lead">{summary}</p><p class="mw-card-meta">1차 출처: {source}</p>{facts}</div></header>"#,
        title = esc(&r.title),
        cover = r.cover(false),
        badge = r.badge(),
        summary = esc(&r.summary),
        source = esc(&r.source),
        facts = home::kpis([
            ("조리 시간", esc(&r.cook_time)),
            ("인분", esc(&r.servings)),
            ("핵심 구매 품목", format!("{}개", r.core_items.len()))
        ]),
    );
    let mut has_partner_link = false;
    let items = r
        .core_items
        .iter()
        .map(|i| {
            let mut actions = String::new();
            if let Some(slug) = i.twin_slug.as_ref() {
                actions += &format!(
                    r#"<a href="/twins/{}">같은 제조사 원재료 대조 보기 →</a>"#,
                    esc(slug)
                );
            }
            let raw_url = text(&slots["recipe_items"][&i.name], "url");
            if crate::direction_c::partner(raw_url) {
                has_partner_link = true;
                actions += &format!(
                    r#"<a class="mw-qchip mw-recipe-buy" href="{}" target="_blank" rel="sponsored noopener noreferrer">구매하기 ↗</a>"#,
                    esc(raw_url)
                );
            }
            let actions_html = if actions.is_empty() {
                String::new()
            } else {
                format!(r#"<span class="mw-recipe-actions">{actions}</span>"#)
            };
            format!(
                r#"<li><label><input type="checkbox"><span>{}</span></label>{actions_html}</li>"#,
                esc(&i.name)
            )
        })
        .collect::<String>();
    let optional = if r.optional_items.is_empty() {
        String::new()
    } else {
        format!(
            r#"<p class="mw-card-meta mw-recipe-optional">선택 구매: {}</p>"#,
            r.optional_items
                .iter()
                .map(|i| esc(i))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    body += &section(
        "장보기 목록 (핵심 구매 품목)",
        format!(r#"<ul class="mw-recipe-checklist">{items}</ul>{optional}"#),
    );
    body += &section(
        "기본 양념 (집에 흔한 재료)",
        format!(
            r#"<ul class="mw-recipe-pantry">{}</ul>"#,
            r.pantry_items
                .iter()
                .map(|i| format!(r#"<li class="mw-pill mw-pill-neutral">{}</li>"#, esc(i)))
                .collect::<String>()
        ),
    );
    body += &section(
        "조리 순서 요약",
        format!(
            r#"<ol class="mw-recipe-steps">{}</ol>"#,
            r.steps
                .iter()
                .map(|s| format!("<li>{}</li>", esc(s)))
                .collect::<String>()
        ),
    );
    let partner_notice = if has_partner_link {
        let d = text(slots, "disclosure");
        if d.is_empty() {
            "이 페이지는 쿠팡 파트너스 활동의 일환으로, 이에 따른 일정액의 수수료를 제공받을 수 있습니다."
        } else {
            d
        }
    } else {
        "쿠팡 개별 상품 링크는 파트너스 발급 후 연동 예정입니다."
    };
    body += &section(
        "출처 및 표지 안내",
        format!(
            r#"<div class="mw-hero-note"><p><strong>1차 공식 출처:</strong> {}</p><p>{}</p><p>{}</p><p>{}</p></div>"#,
            esc(&r.source),
            trend(),
            esc(&RECIPES.image_notice),
            esc(partner_notice)
        ),
    );
    body += &section(
        "다른 장보기 레시피",
        cards(
            all().iter().filter(|other| other.slug != r.slug).take(3),
            "mw-recipe-list",
        ),
    );
    body += "</article>";
    Some(page_of(&r.title, &r.summary, body))
}

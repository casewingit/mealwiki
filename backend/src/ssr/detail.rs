use super::home::{bars, card, peers};
use super::*;
fn crumb(title: &str, path: &str, base: &str) -> V {
    json!({"@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"name":brand("name"),"item":format!("{base}/")},{"@type":"ListItem","position":2,"name":title,"item":format!("{base}{path}")}]})
}
fn kv(entries: &[(&str, String)]) -> String {
    format!(
        "<dl class=\"mw-kv\">{}</dl>",
        entries
            .iter()
            .map(|(k, v)| format!("<div><dt>{k}</dt><dd>{v}</dd></div>"))
            .collect::<String>()
    )
}
fn purchase(v: &V) -> String {
    let c = &v["cta"];
    if v["recall_flag"] == true {
        return "<strong class=\"recall\">회수 기록이 있습니다. 구매 안내를 중단합니다.</strong>"
            .into();
    }
    if v["discontinued_flag"] == true {
        return "<p>생산중단 기록이 있어 구매 안내를 중단합니다.</p>".into();
    }
    if c["live"] == true {
        return format!(
            r#"<div class="mw-hero-actions"><a class="mw-btn-primary" href="{}" rel="sponsored noopener noreferrer" target="_blank">{} →</a></div><p class="mw-disclosure">쿠팡 파트너스 활동의 일환으로 일정액의 수수료를 제공받을 수 있습니다.</p>"#,
            field(c, "url"),
            field(c, "cta_label")
        );
    }
    format!(
        r#"<div class="mw-hero-actions" data-copy="{}"><span class="mw-btn-primary">쿠팡 검색어: {}</span></div><p class="mw-disclosure">쿠팡 파트너스 링크 연결 준비 중 / 현재는 비제휴 안내입니다.</p>"#,
        field(c, "search_keyword"),
        field(c, "search_keyword")
    )
}
fn evidence(v: &V, cost: bool) -> String {
    let keys = if cost {
        [
            "mfds_api",
            "mfds_product_name",
            "mfds_report_no",
            "mfds_lcns_no",
            "mfds_manufacturer",
            "mfds_importer",
            "mfds_country",
        ]
    } else {
        [
            "source_api",
            "product_name",
            "report_no",
            "lcns_no",
            "manufacturer",
            "importer",
            "origin_country",
        ]
    };
    let mut rows: Vec<_> = [
        "자료 출처",
        "등록 제품명",
        "품목보고번호",
        "인허가번호",
        "제조원",
        "수입원",
        "제조국",
    ]
    .into_iter()
    .zip(keys)
    .map(|(title, k)| (title, label(v, k)))
    .collect();
    if v["factory"].is_object() {
        rows[4].1 = link(
            &format!("/factory/{}", text(&v["factory"], "factory_key")),
            text(v, keys[4]),
        );
    }
    if !cost {
        rows.extend([
            (
                "HACCP 기록",
                v["haccp_count"]
                    .as_u64()
                    .map(|n| format!("{n}건"))
                    .unwrap_or_else(|| "미확인".into()),
            ),
            (
                "회수 대조",
                format!(
                    "{} 기준 {}",
                    esc(&DATA.recall_checked_at),
                    if v["recall_flag"] == true {
                        "회수 기록 있음"
                    } else {
                        "일치 기록 0건"
                    }
                ),
            ),
            (
                "생산중단",
                if v["discontinued_flag"] == true {
                    "중단 기록 있음"
                } else {
                    "스냅샷에 중단 기록 없음 (전체 품목 조사 아님)"
                }
                .into(),
            ),
        ]);
    }
    let mut s = drawer("식약처 공식 등록 및 수입 영수증", &kv(&rows));
    if cost {
        s += &drawer(
            "원물 환산 근거",
            &kv(&[
                ("매장 기준량", label(v, "store_serving")),
                ("비교 원물", label(v, "home_raw_name")),
                ("원물 단위 기준가", label(v, "home_pack_spec")),
                ("환산 시 주의", label(v, "caveat")),
            ]),
        );
    } else {
        let price = |key: &str| {
            v[key]
                .as_f64()
                .filter(|_| v["price_verified_at"].is_string())
                .map(|n| format!("{n}원"))
                .unwrap_or_else(|| "미검수".into())
        };
        s += &drawer(
            "PB와 NB 기준가",
            &kv(&[
                ("가격 기준일", label(v, "price_verified_at")),
                ("PB 단위 기준가", price("pb_price_100")),
                ("NB 단위 기준가", price("nb_baseline_price_100")),
                ("가격 검수 상태", field(v, "price_caveat")),
            ]),
        );
        s += &drawer(
            "동일 공장 NB 형제 품목",
            &if peers(v, 6).is_empty() {
                "확인된 비교 품목이 없습니다.".into()
            } else {
                peers(v, 6)
            },
        );
    }
    let ingredients = [
        "ingredients_raw",
        "korlabel_excerpt",
        "mfds_korlabel_excerpt",
    ]
    .iter()
    .map(|k| field(v, k))
    .find(|s| !s.is_empty())
    .unwrap_or_else(|| "원재료 표시 자료 미수록".into());
    s += &drawer(
        "원재료 및 한글 표시사항",
        &format!(
            "<p>{ingredients}</p><small>{}</small>",
            brand("ingredients")
        ),
    );
    let n = &v["nutrition"];
    if n.is_object() {
        let mut rows = String::new();
        for (k, t) in [
            ("kcal", "열량 (kcal)"),
            ("protein_g", "단백질 (g)"),
            ("fat_g", "지방 (g)"),
            ("carb_g", "탄수화물 (g)"),
            ("sugar_g", "당류 (g)"),
            ("sodium_mg", "나트륨 (mg)"),
        ] {
            rows += &format!(
                "<tr><th scope=\"row\">{t}</th><td>{}</td></tr>",
                label(n, k)
            );
        }
        s += &drawer(
            "영양성분표",
            &format!(
                "<table><caption>{} 기준</caption><tbody>{rows}</tbody></table>",
                label(n, "serving_size")
            ),
        );
    }
    s
}
pub(super) fn item(v: &V, cost: bool, path: &str, base: &str) -> Page {
    let title = name(v);
    let caution = brand(if cost { "engine1" } else { "engine2" });
    let mode = if cost {
        "매장가 vs 원물 환산"
    } else {
        "PB 같은 공장 DB"
    };
    let tag = if cost {
        field(v, "type_label")
    } else {
        field(v, "pb_brand")
    };
    let date = if cost {
        field(v, "cost_verified_at")
    } else {
        field(v, "api_synced_at")
    };
    let headline = if cost {
        format!(
            "{} <mark>약 {}% 절감</mark>",
            field(v, "home_raw_name"),
            v["savings_pct"]
        )
    } else {
        format!("<mark>=</mark> {}", field(v, "manufacturer"))
    };
    let comp = if cost {
        format!(
            "{}{}",
            bars(v),
            if v["cost_stale_warning"] == true {
                "<strong>이전 기준가 / 검수 후 180일 초과 또는 기준일 없음</strong>"
            } else {
                ""
            }
        )
    } else {
        let mut t = format!(
            "<p>같은 공장 품목 / {}</p><small>{}</small>",
            if peers(v, 2).is_empty() {
                "대표 품목 미확인".into()
            } else {
                peers(v, 2)
            },
            field(v, "price_caveat")
        );
        if v["savings_visible"] == true {
            t += &format!(" <mark>기준가 {}% 절감</mark>", v["savings_pct"]);
        }
        t
    };
    let mut body = format!(
        r##"<nav class="mw-crumb"><a href="/">홈</a> / {mode}</nav><section class="mw-hero-box"><div class="mw-hero-top"><span class="mw-soft-pill">{tag}</span><small>기준 스냅샷 {date}</small></div><h1 class="mw-hero-product">{}</h1><p class="mw-hero-big">{headline}</p>{comp}<p class="mw-hero-caveat">{caution}</p>{}<div class="mw-trust-seal"><strong>식약처 등록 확인 / {}</strong><a href="#evidence">근거 서랍 보기 ↓</a></div></section><section><div class="mw-block-head"><h2>함께 대조해 보세요</h2></div><div class="mw-card-grid">"##,
        esc(title),
        purchase(v),
        label(
            v,
            if cost {
                "mfds_manufacturer"
            } else {
                "manufacturer"
            }
        )
    );
    for r in array(&v["related"]) {
        body += &card(r);
    }
    body+="</div><aside class=\"mw-ad-slot\" aria-label=\"광고 예약 영역\">광고 영역</aside></section><section id=\"evidence\" class=\"mw-evidence-section\"><h2>자료와 대조 근거</h2>";
    body += &evidence(v, cost);
    let qa = [
        (
            if cost {
                "매장 원가 또는 이익률인가요?"
            } else {
                "같은 공장이면 성분도 같은가요?"
            },
            caution,
        ),
        (
            "실제 판매가와 같나요?",
            "검수 시점의 비교 자료입니다. 결제 전 판매처의 용량과 현재가를 다시 확인하세요.",
        ),
    ];
    let mut faq = String::new();
    let mut entries = vec![];
    for (q, a) in qa {
        faq += &format!("<h3>{q}</h3><p>{a}</p>");
        entries.push(
            json!({"@type":"Question","name":q,"acceptedAnswer":{"@type":"Answer","text":a}}),
        );
    }
    body += &drawer("자주 묻는 질문", &faq);
    body += "</section>";
    let desc = if cost {
        format!(
            "매장가 {}원 / 원물 환산 {}원. {caution}",
            v["store_price_krw"], v["home_unit_cost_krw"]
        )
    } else {
        format!("제조원 {}. {caution}", text(v, "manufacturer"))
    };
    Page {
        title: title.into(),
        desc: desc.clone(),
        body,
        graph: vec![
            json!({"@type":"Product","name":title,"description":desc,"url":format!("{base}{path}")}),
            json!({"@type":"FAQPage","mainEntity":entries}),
            crumb(title, path, base),
        ],
    }
}
pub(super) fn factory(v: &V, path: &str, base: &str) -> Page {
    let title = text(v, "manufacturer");
    let items = array(&v["items"]);
    let desc = format!(
        "{}의 등록 PB {}건과 같은 공장의 NB 품목을 확인하세요.",
        title,
        items.len()
    );
    let mut body=format!("<nav class=\"mw-crumb\"><a href=\"/?tab=pb\">PB 같은 공장 DB</a> / 제조공장</nav><section class=\"mw-hero-box\"><small>공장 대조 기록</small><h1>{}</h1><p>{}</p>{}<p>{}</p></section><h2 class=\"mw-block-head\">이 공장의 PB {}건</h2><div class=\"mw-card-grid\">",esc(title),brand("engine2"),kv(&[("인허가번호",label(v,"lcns_no")),("제조국",label(v,"origin_country")),("HACCP 기록",v["haccp_count"].as_u64().map(|n|format!("{n}건")).unwrap_or_else(||"미확인".into()))]),peers(v,6),items.len());
    let mut list = vec![];
    for (i, r) in items.iter().enumerate() {
        body += &card(r);
        list.push(json!({"@type":"ListItem","position":i+1,"url":format!("{base}{}",item_path(r)),"name":name(r)}));
    }
    body += "</div>";
    Page {
        title: title.into(),
        desc,
        body,
        graph: vec![
            json!({"@type":"Organization","name":title,"url":format!("{base}{path}")}),
            json!({"@type":"ItemList","itemListElement":list}),
            crumb(title, path, base),
        ],
    }
}

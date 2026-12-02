use super::*;
fn href(f: &Filters) -> String {
    let mut s = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in [
        ("tab", &f.tab),
        ("q", &f.q),
        ("brand", &f.brand),
        ("type", &f.kind),
    ] {
        if !v.is_empty() {
            s.append_pair(k, v);
        }
    }
    if f.famous_only {
        s.append_pair("famous_only", "true");
    }
    if let Some(p) = f.page {
        s.append_pair("page", &p.to_string());
    }
    format!("/?{}", esc(&s.finish()))
}
fn chip(f: &Filters, t: &str, on: bool) -> String {
    format!(
        r#"<a class="mw-chip-btn" href="{}" aria-current="{on}">{}</a>"#,
        href(f),
        esc(t)
    )
}
pub(super) fn bars(v: &V) -> String {
    let store = v["store_price_krw"].as_i64().unwrap_or(0);
    let raw = v["home_unit_cost_krw"].as_i64().unwrap_or(0);
    let max = store.max(raw).max(1);
    let mut s = String::from("<div class=\"mw-price-compare\">");
    for (k, n, cl) in [("매장가", store, "store"), ("원물 환산", raw, "home")] {
        s += &format!(
            r#"<div class="mw-bar-row"><span>{k}</span><div class="mw-bar-track"><div class="mw-bar-fill-{cl}" style="width:{}%"></div></div><b>{}원</b></div>"#,
            100 * n / max,
            format_krw(n as i32)
        );
    }
    s + "</div>"
}
pub(super) fn card(v: &V) -> String {
    let cost = v["cost_type"].is_string();
    let (k, mid, foot) = if cost {
        (
            field(v, "type_label"),
            bars(v),
            format!("식약처 확인 / {}", label(v, "mfds_manufacturer")),
        )
    } else {
        (
            format!("{} / {}", field(v, "pb_brand"), field(v, "product_type")),
            format!(
                "<p class=\"mw-eq-answer\"><mark>=</mark> {}</p><small>{}</small>",
                field(v, "manufacturer"),
                peers(v, 2)
            ),
            format!(
                "{} / {}",
                if v["nutrition"].is_object() {
                    "영양성분 확인"
                } else {
                    "영양 미수록"
                },
                if v["haccp_count"].as_u64().unwrap_or(0) > 0 {
                    "HACCP 기록 있음"
                } else {
                    "HACCP 기록 미확인"
                }
            ),
        )
    };
    let badge = if v["recall_flag"] == true {
        "<span class=\"recall\">회수 경고</span>".into()
    } else if cost && v["cost_stale_warning"] == true {
        "이전 기준가".into()
    } else if (cost || v["savings_visible"] == true) && v["savings_pct"].is_number() {
        format!(
            "<span class=\"mw-save-pill\">약 {}% 절감</span>",
            v["savings_pct"]
        )
    } else {
        String::new()
    };
    format!(
        r#"<a class="mw-cost-card" href="{}"><div><div class="mw-card-top"><small>{k}</small>{badge}</div><h3 class="mw-card-title">{}</h3>{mid}</div><div class="mw-card-foot"><span>{foot}</span><b>대조 보기 →</b></div></a>"#,
        esc(&item_path(v)),
        esc(name(v))
    )
}
pub(super) fn peers(v: &V, n: usize) -> String {
    array(&v["same_factory_nb_peers"])
        .iter()
        .filter_map(V::as_str)
        .take(n)
        .map(esc)
        .collect::<Vec<_>>()
        .join(", ")
}
pub(super) fn home(mut f: Filters, base: &str) -> Page {
    f.limit = Some(24);
    let costs = DATA.costs(&f);
    let pb = DATA.pb(&f);
    let total = pb["total"].as_u64().unwrap_or(0);
    let is_pb = f.tab == "pb" || (f.tab.is_empty() && costs.is_empty() && total > 0);
    let mut body = format!(
        r#"<section class="mw-home-hero"><span class="mw-home-eyebrow">{} 기준 스냅샷 / 식약처 등록 자료</span><h1 class="mw-home-title">{}</h1><p class="mw-home-sub">매장 메뉴의 동일 중량 원물 환산 비용과 마트 PB의 실제 제조공장, 성분을 한 곳에서 확인합니다.</p><form class="mw-search-row" action="/" role="search"><input class="mw-search-input" name="q" type="search" aria-label="먹거리 통합 검색" placeholder="메뉴, PB명, 브랜드 검색 (예: 맘스터치, 곰곰, 파스퇴르)" value="{}"><button class="mw-search-btn">찾기</button></form><nav class="mw-mode-tabs" aria-label="탐색 모드">"#,
        esc(&DATA.api_synced_at),
        esc(brand("tagline")).replace(", ", ",<br>"),
        esc(&f.q)
    );
    for (tab, label, on, count) in [
        ("cost", "매장가 vs 원물 환산", !is_pb, costs.len()),
        ("pb", "PB 같은 공장 DB", is_pb, total as usize),
    ] {
        body += &format!(
            r#"<a class="mw-mode-tab" href="{}" aria-current="{on}">{label} <span class="mw-mode-count">{count}</span></a>"#,
            href(&Filters {
                tab: tab.into(),
                page: None,
                ..f.clone()
            })
        );
    }
    body += "</nav></section>";
    body+=&format!("<section aria-label=\"검색 결과\"><div class=\"mw-block-head\"><h2>{}</h2><span>{}</span></div><nav class=\"mw-chip-bar\" aria-label=\"결과 필터\">",if is_pb{"PB 같은 공장 대조"}else{"매장가 vs 동일 원물 환산"},if is_pb{brand("engine2")}else{brand("engine1")});
    let mut next = Filters {
        page: None,
        tab: if is_pb { "pb" } else { "cost" }.into(),
        ..f.clone()
    };
    if is_pb {
        for b in std::iter::once("").chain(
            array(&DATA.stats["pb_brands"])
                .iter()
                .map(|v| text(v, "brand")),
        ) {
            next.brand = b.into();
            let all = format!("전체 {}", DATA.pb_items.len());
            body += &chip(&next, if b.is_empty() { &all } else { b }, b == f.brand);
        }
        next.brand = f.brand.clone();
        next.famous_only = !f.famous_only;
        body += &chip(&next, "유명 NB 공장만 보기", f.famous_only);
    } else {
        for (k, label) in [
            ("", "전체"),
            ("A_SINGLE_ITEM", "단일 원물"),
            ("B_TOPPING_COMBO", "토핑 조합"),
            ("C_OFFICIAL_RATIO_RMR", "공식 희석/RMR"),
        ] {
            next.kind = k.into();
            body += &chip(&next, label, f.kind == k);
        }
    }
    body += "</nav><div class=\"mw-card-grid\">";
    let items = if is_pb { array(&pb["items"]) } else { &costs };
    if items.is_empty() {
        body += "<p>검색 결과가 없습니다. 다른 상품명이나 제조원으로 찾아보세요.</p>";
    }
    for v in items {
        body += &card(v);
    }
    body += "</div>";
    if is_pb {
        let page = f.page.unwrap_or(1).max(1);
        body += "<nav class=\"pages\" aria-label=\"결과 페이지\">";
        for (p, label) in [
            (page.saturating_sub(1), "이전 24건"),
            (page.saturating_add(1), "다음 24건"),
        ] {
            if p >= 1 && (p < page || p <= total.div_ceil(24) as usize) {
                body += &chip(
                    &Filters {
                        tab: "pb".into(),
                        page: Some(p),
                        ..f.clone()
                    },
                    label,
                    false,
                );
            }
        }
        body += "</nav>";
    }
    body += "</section><section class=\"mw-evidence-section\">";
    body += &drawer("세 가지 자료의 갱신 기준", &sla());
    body += "</section>";
    Page {
        title: brand("tagline").into(),
        desc: "매장가와 원물 환산 비용, PB와 같은 공장의 제품을 찾아보세요.".into(),
        body,
        graph: vec![
            json!({"@type":"WebSite","name":brand("name"),"url":base,"potentialAction":{"@type":"SearchAction","target":format!("{base}/?q={{search_term_string}}"),"query-input":"required name=search_term_string"}}),
        ],
    }
}

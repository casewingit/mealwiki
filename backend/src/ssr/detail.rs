use super::*;
use home::{discovery_grid, grid, icon, kpis, product_visual};
use std::collections::BTreeSet;
const AD: &str =
    r#"<aside class="mw-ad-slot mw-slot-box" aria-label="광고 영역">광고 영역</aside>"#;
fn table(headers: &[&str], rows: impl IntoIterator<Item = (String, Vec<String>)>) -> String {
    let head = headers
        .iter()
        .map(|h| format!("<th scope=\"col\">{h}</th>"))
        .collect::<String>();
    let mut out = format!(
        r#"<div class="mw-table-wrap"><table class="mw-table"><thead><tr>{head}</tr></thead><tbody>"#
    );
    for (attrs, cells) in rows {
        out += &format!("<tr {attrs}>");
        for (i, (label, cell)) in headers.iter().zip(cells).enumerate() {
            out += &format!(
                r#"<td data-label="{label}" class="{}"><span>{}</span></td>"#,
                if i == 0 {
                    "mw-td-primary mw-td-name"
                } else {
                    ""
                },
                if cell.is_empty() { "확인 전" } else { &cell }
            );
        }
        out += "</tr>"
    }
    out + "</tbody></table></div>"
}
fn evidence(v: &V, fields: &[(&str, &str)]) -> String {
    let mut cells = String::new();
    for (k, l) in fields {
        let val = field_value(v, k);
        if !val.is_empty() {
            cells += &format!("<div><dt>{l}</dt><dd>{val}</dd></div>");
        }
    }
    format!(
        r#"<details id="evidence" class="mw-drawer"><summary>식약처 등록 근거 보기</summary><div class="mw-drawer-body"><dl class="mw-kv">{cells}<div><dt>자료 확인일</dt><dd>{}</dd></div><div><dt>회수 대조일</dt><dd>{}</dd></div></dl></div></details>"#,
        esc(&DATA.api_synced_at),
        esc(&DATA.recall_checked_at)
    )
}
fn stock_badge(v: &V, side: &str) -> String {
    let status = text(v, &format!("{side}_stock_status"));
    if status.is_empty() || status == "in_stock" {
        return String::new();
    }
    let streak = v[format!("{side}_miss_streak")].as_i64().unwrap_or(0);
    let checked = field(v, "stock_checked_at");
    let suffix = if checked.is_empty() {
        String::new()
    } else {
        format!(" ({checked} 확인)")
    };
    match status {
        "out_of_stock" => format!(
            r#"<span class="mw-pill mw-pill-amber">쿠팡 품절{suffix}</span>"#
        ),
        "not_found" if streak >= 4 => format!(
            r#"<span class="mw-pill mw-pill-neutral">장기 미판매{suffix}</span>"#
        ),
        "not_found" => format!(
            r#"<span class="mw-pill mw-pill-neutral">쿠팡 미판매 또는 품절{suffix}</span>"#
        ),
        _ => String::new(),
    }
}
fn commerce(kind: &str, v: &V) -> String {
    let mut boxes = String::new();
    for (side, label) in if kind == "bulk" {
        &[("bulk", "업소용 상품")][..]
    } else {
        &[("pb", "자체상품"), ("nb", "브랜드 상품")][..]
    } {
        let url = field(v, &format!("{side}_url"));
        if url.is_empty() {
            continue;
        }
        let p = &v[format!("{side}_price")];
        let is_fallback = v[format!("{side}_is_fallback")] == true;
        let details = if p.is_object() {
            let unit = p["unit_price_100g"]
                .as_i64()
                .map(|n| format!(" / 100g당 {n}원"))
                .unwrap_or_default();
            format!(
                "<b>{}원{unit}</b><small>{} 가격 확인 {}</small>",
                p["product_price"],
                if p["is_rocket"] == true {
                    "로켓배송 /"
                } else {
                    ""
                },
                field(p, "fetched_at")
            )
        } else if is_fallback {
            "<small>개별 상품 미확인으로 검색 결과로 연결됩니다. 품절 시 다른 제조사 상품이 보일 수 있으니 상세페이지의 제조원을 확인하세요.</small>".into()
        } else {
            "<small>현재 판매가는 쿠팡에서 확인하세요.</small>".into()
        };
        let cta = if is_fallback {
            "쿠팡에서 상품 검색 →"
        } else {
            "쿠팡에서 가격 확인 →"
        };
        let img = field(v, &format!("{side}_image_url"));
        let photo = if img.is_empty() {
            String::new()
        } else {
            format!(
                r#"<img data-photo src="{img}" width="64" height="64" alt="상품 사진" referrerpolicy="no-referrer">"#
            )
        };
        let badge = stock_badge(v, side);
        boxes += &format!(
            r#"<div class="mw-peer-box"><span class="mw-photo">{}{photo}</span><strong>{label}</strong>{badge}{details}<a class="mw-more" href="{url}" target="_blank" rel="sponsored noopener noreferrer">{cta}</a></div>"#,
            icon(kind, v)
        );
    }
    if boxes.is_empty() {
        return "<aside class=\"mw-slot-box\"><strong>실시간 쿠팡 가격 연동 준비 중</strong>식약처 등록 자료와 비교 결과를 먼저 확인하세요.</aside>".into();
    }
    let diff = v["savings_pct"]
        .as_i64()
        .map(|p| {
            format!(
                "<strong>100g 기준 자체상품이 {}% {}</strong>",
                p.unsigned_abs(),
                if p < 0 { "비싸요" } else { "저렴해요" }
            )
        })
        .unwrap_or_default();
    format!(
        r#"<div class="mw-grid-2">{boxes}</div>{diff}<p>{}</p>"#,
        field(v, "disclosure")
    )
}
fn item_purchase(v: &V, side: &str) -> String {
    let url = field(v, &format!("{side}_url"));
    let p = &v[format!("{side}_price")];
    if url.is_empty() {
        return r#"<p class="mw-card-meta">가격 및 구매 링크 미연동</p>"#.into();
    }
    let is_fallback = v[format!("{side}_is_fallback")] == true;
    let mut price = String::new();
    if let Some(amount) = p["product_price"].as_i64() {
        price += &format!("<strong>{amount}원</strong>");
        if let Some(unit) = p["unit_price_100g"].as_i64() {
            price += &format!("<small>100g당 {unit}원</small>");
        }
        price += &format!(
            "<small>{}가격 확인 {}</small>",
            if p["is_rocket"] == true {
                "로켓배송 / "
            } else {
                ""
            },
            field(p, "fetched_at")
        );
    } else if is_fallback {
        price += "<small>현재 개별 상품 미확인으로 검색 결과로 연결됩니다. 품절 시 다른 제조사 상품이 보일 수 있으니 상세페이지의 제조원을 확인하세요.</small>";
    } else {
        price += "<small>현재 판매가는 쿠팡에서 확인하세요.</small>";
    }
    let cta = if is_fallback {
        "쿠팡에서 상품 검색 ↗"
    } else {
        "쿠팡에서 가격 확인 ↗"
    };
    let badge = stock_badge(v, side);
    format!(
        r#"<div class="mw-item-buy">{badge}{price}<a class="mw-qchip" href="{url}" target="_blank" rel="sponsored noopener noreferrer">{cta}</a></div>"#
    )
}

fn alternative(v: &V, current: bool) -> String {
    let grade = IngredientMatch::from_pct(v["match_pct"].as_f64().expect("graded pair"));
    let name = field(v, "pb_name");
    let (state, title) = if current {
        (
            " is-current",
            format!(
                r#"<h3 class="mw-card-title">{name}</h3><span class="mw-pill mw-pill-soft" aria-current="true">비교 중</span>"#
            ),
        )
    } else {
        (
            "",
            format!(
                r#"<h3 class="mw-card-title"><a href="{}">{name}</a></h3>"#,
                path_for("twins", v)
            ),
        )
    };
    format!(
        r#"<article class="mw-alternative{state}"><div class="mw-alternative-media">{}</div><div class="mw-alternative-copy"><span class="mw-pill {}">{}</span>{title}<p class="mw-card-meta">{}<br>{}</p>{}</div></article>"#,
        product_visual(v, text(v, "pb_image_url"), "mw-product-photo"),
        grade.pill(),
        grade.label(),
        field(v, "display_factory"),
        grade.summary(v),
        item_purchase(v, "pb")
    )
}

fn twin(v: &V, prices: &crate::db::Prices, slots: &V) -> String {
    let factory = find(&DATA.factory_hubs, "slug", text(v, "factory_slug"));
    let factory_tag = match factory {
        Some(f) => format!(
            r#"<a class="mw-qchip" href="{}">{}</a>"#,
            path_for("factories", f),
            field(v, "display_factory")
        ),
        None => format!(
            r#"<span class="mw-pill mw-pill-neutral">{}</span>"#,
            field(v, "display_factory")
        ),
    };
    let haccp = if factory.is_some_and(|f| f["haccp_verified"] == true) {
        " / HACCP 확인"
    } else {
        ""
    };
    let mut b = format!(
        r##"<div class="mw-twin-layout"><section class="mw-hero-box mw-anchor"><div class="mw-anchor-row"><div class="mw-anchor-media">{}</div><div class="mw-anchor-copy"><span class="mw-eyebrow">{} / 기준 브랜드</span><h1 class="mw-h1">{}</h1><div class="mw-pill-row">{factory_tag}<span class="mw-pill mw-pill-green">회수 {}건{haccp}</span></div><p class="mw-card-meta">식약처 자료 확인 <time datetime="{date}">{date}</time></p>{}</div></div><a class="mw-qchip mw-evidence-link" href="#evidence">신고 원재료 근거 보기 ↓</a></section>"##,
        product_visual(v, text(v, "nb_image_url"), "mw-product-photo"),
        field(v, "product_type"),
        field(v, "nb_name"),
        v["recall_count"],
        item_purchase(v, "nb"),
        date = esc(&DATA.api_synced_at)
    );
    let report = text(v, "nb_report_no");
    let manufacturer = text(v, "manufacturer");
    let siblings = DATA
        .twins
        .iter()
        .filter(|r| {
            !report.is_empty()
                && !manufacturer.is_empty()
                && r["slug"] != v["slug"]
                && r["nb_report_no"] == report
                && r["manufacturer"] == manufacturer
        })
        .collect::<Vec<_>>();
    let count = siblings.len() + 1;
    let mut results = alternative(v, true);
    let mut has_link = ["pb_url", "nb_url"].iter().any(|k| !text(v, k).is_empty());
    for row in siblings {
        let mut row = row.clone();
        crate::direction_c::apply_commerce(&mut row, "twins", slots, prices);
        has_link |= !text(&row, "pb_url").is_empty();
        results += &alternative(&row, false);
    }
    let savings = v["savings_pct"]
        .as_i64()
        .map(|p| {
            format!(
                "<p><strong>비교 중인 자체상품은 100g 기준 {}% {}</strong></p>",
                p.unsigned_abs(),
                if p < 0 { "비싸요" } else { "저렴해요" }
            )
        })
        .unwrap_or_default();
    let disclosure = if has_link {
        format!("<p>{}</p>", field(v, "disclosure"))
    } else {
        String::new()
    };
    b += &section(
        "같은 제조사 대체품",
        format!(
            r#"<p>같은 제조사 대체품 {count}개를 확인했어요.</p><div class="mw-alternative-grid">{results}</div><div class="mw-hero-note">{}<p>배합 비율과 중량은 브랜드마다 다를 수 있으며, 자체상품은 시기나 용량에 따라 제조 공장이 추가 또는 변경될 수 있으니 구매 전 상품 상세페이지의 제조원을 확인하세요.</p>{savings}{disclosure}</div>"#,
            field(v, "verdict")
        ),
    );
    let cells = [
        ("common_ingredients", "공통 원재료"),
        ("only_pb_ingredients", "자체상품에만 있는 원재료"),
        ("only_nb_ingredients", "브랜드에만 있는 원재료"),
    ]
    .iter()
    .map(|(k, t)| {
        let a = array(&v[k]);
        let list = a
            .iter()
            .filter_map(V::as_str)
            .map(|s| format!("<li>{}</li>", esc(s)))
            .collect::<String>();
        format!(
            r#"<div class="mw-tip-card"><h3>{t} ({}종)</h3><ul>{}</ul></div>"#,
            a.len(),
            if list.is_empty() {
                "<li>없음</li>"
            } else {
                &list
            }
        )
    })
    .collect::<String>();
    b += &section(
        "신고 원재료 비교",
        format!(r#"<div class="mw-tip-grid">{cells}</div>"#),
    );
    let (p, n) = (&v["pb_nutrition"], &v["nb_nutrition"]);
    if p.is_object() || n.is_object() {
        let rows = [
            ("serving_size", "기준량"),
            ("kcal", "열량 (kcal)"),
            ("protein_g", "단백질 (g)"),
            ("fat_g", "지방 (g)"),
            ("carb_g", "탄수화물 (g)"),
            ("sugar_g", "당류 (g)"),
            ("sodium_mg", "나트륨 (mg)"),
        ]
        .iter()
        .map(|(k, l)| {
            (
                String::new(),
                vec![l.to_string(), field_value(p, k), field_value(n, k)],
            )
        });
        b += &section(
            "100g 또는 100mL당 영양성분",
            table(&["영양성분", "자체상품", "브랜드 상품"], rows),
        );
    }
    b += AD;
    b += &evidence(
        v,
        &[
            ("pb_report_no", "자체상품 품목보고번호"),
            ("nb_official_name", "브랜드 등록명"),
            ("nb_report_no", "브랜드 품목보고번호"),
            ("manufacturer", "제조원"),
            ("lcns_no", "인허가번호"),
            ("c_svc", "식약처 서비스"),
        ],
    );
    b + "</div>"
}
fn filters(v: &V, key: &str, label: &str) -> String {
    let values: BTreeSet<_> = array(&v["items"])
        .iter()
        .map(|i| text(i, key))
        .filter(|s| !s.is_empty())
        .collect();
    let mut chips = String::from(
        r#"<button class="mw-fchip" type="button" aria-pressed="true" data-value="">전체</button>"#,
    );
    for s in values {
        let s = esc(s);
        chips += &format!(
            r#"<button type="button" class="mw-fchip" aria-pressed="false" data-value="{s}">{s}</button>"#
        )
    }
    format!(
        r#"<div class="mw-filter-chips" data-filter-group="{key}" role="group" aria-label="{label}"><b>{label}</b>{chips}</div>"#
    )
}
fn hub(kind: &str, v: &V) -> String {
    let factory = kind == "factories";
    let heading = if factory {
        format!(
            "{}에서 만드는 <mark>마트 상품 {}종</mark>",
            field(v, "display_factory"),
            v["total_pb"]
        )
    } else {
        title(kind, v)
    };
    let lead = if factory {
        field_value(v, "top_types")
    } else {
        field(v, "short_sub")
    };
    let mut b = format!(
        r#"<section class="mw-hero-box"><span class="mw-eyebrow">{} {}</span><h1 class="mw-h1">{heading}</h1><p class="mw-lead">{lead}</p>"#,
        flags::flag(v),
        if factory {
            "제조사별 자체상품"
        } else {
            "쿠팡 자체상품 제조사"
        }
    );
    if factory {
        if v["haccp_verified"] == true {
            b += "<span class=\"mw-pill mw-pill-green\">HACCP 확인</span>";
        }
        b += &format!(
            "<span class=\"mw-pill mw-pill-neutral\">{}</span>",
            field(v, "origin_country")
        );
        b += &kpis([
            ("등록 자체상품", format!("{}개", v["total_pb"])),
            ("쿠팡 상품", format!("{}개", v["coupang_pb"])),
            ("1:1 비교", format!("{}건", v["twin_count"])),
            ("회수 대조", format!("{}건", v["recall_count"])),
        ]);
        let peers = field_value(v, "strict_same_category_peers");
        if !peers.is_empty() {
            b+=&format!("<div class=\"mw-peer-box\"><strong>같은 식품유형의 브랜드 제품</strong><p>{peers}</p></div>");
        }
        b += "<p class=\"mw-hero-note\">같은 공장이어도 레시피와 배합 비율은 다를 수 있습니다.</p>";
    } else {
        b += &format!(
            "<strong>전체 {}개 중 대기업 공장 {}개 ({}%)</strong><div class=\"mw-share-list\">",
            v["total_count"], v["famous_count"], v["famous_ratio_pct"]
        );
        for r in array(&v["top_factories"]) {
            let pct = 100. * r["count"].as_f64().unwrap_or_default()
                / v["total_count"].as_f64().unwrap_or(1.);
            b += &format!(
                r#"<div class="mw-share-row"><span class="mw-share-name">{}</span><div class="mw-share-track"><div class="mw-share-fill" style="width:{pct:.1}%"></div></div><b class="mw-share-val">{}개</b></div>"#,
                field(r, "factory"),
                r["count"]
            );
        }
        b += "</div>";
    }
    b += "</section>";
    let mut list = if factory {
        filters(v, "pb_brand", "브랜드") + &filters(v, "product_type", "식품유형")
    } else {
        filters(v, "display_factory", "공장")
    };
    let items = array(&v["items"]);
    let headers = [
        "상품명",
        if factory { "브랜드" } else { "제조공장" },
        "식품유형",
        "소비기한",
        "비교 브랜드 및 원재료 대조",
    ];
    list += &format!(
        "<p class=\"mw-table-count\" aria-live=\"polite\">{}개 상품</p>",
        items.len()
    );
    list += &table(
        &headers,
        items.iter().map(|r| {
            let slug = field(r, "twin_slug");
            let matched = if slug.is_empty() {
                "1:1 비교 없음".into()
            } else {
                format!(
                    r#"<a href="/twins/{slug}">{} ({})</a>"#,
                    field(r, "twin_nb_name"),
                    IngredientMatch::from_pct(
                        r["twin_match_pct"].as_f64().expect("graded hub pair")
                    )
                    .label()
                )
            };
            let attrs = format!(
                r#"data-row data-pb_brand="{}" data-product_type="{}" data-display_factory="{}""#,
                field(r, "pb_brand"),
                field(r, "product_type"),
                field(r, "display_factory")
            );
            let name = format!(
                "{}<small class=\"mw-td-sub\">{}</small>",
                field(r, "display_name"),
                field(r, "report_no")
            );
            (
                attrs,
                vec![
                    name,
                    field(
                        r,
                        if factory {
                            "pb_brand"
                        } else {
                            "display_factory"
                        },
                    ),
                    field(r, "product_type"),
                    field(r, "shelf_life"),
                    matched,
                ],
            )
        }),
    );
    b += &section("등록 상품 대조표", list);
    b += &evidence(
        v,
        &[
            ("manufacturers", "등록 제조원"),
            ("lcns_nos", "인허가번호"),
            ("origin_country", "국가"),
        ],
    );
    b
}
fn bulk(v: &V) -> String {
    let mut b = format!(
        r#"<section class="mw-hero-box"><span class="mw-eyebrow">{} 업소용 대용량 / {}</span><h1 class="mw-h1">{}</h1><p class="mw-lead">{}</p><div class="mw-pack-strip">"#,
        flags::flag(v),
        field(v, "servings_badge"),
        field(v, "title"),
        field(v, "pack_headline")
    );
    for (k, l) in [
        ("raw_product", "비교 제품"),
        ("pack_price_band", "한 팩 참고 가격"),
        ("store_reference", "매장 기준"),
    ] {
        b += &format!(
            "<div class=\"mw-pack-cell\"><span>{l}</span><strong>{}</strong></div>",
            field(v, k)
        );
    }
    b += "</div>";
    if !text(v, "myth_bust").is_empty() {
        b += &format!(
            "<p class=\"mw-myth-box\"><b>사기 전 확인</b><br>{}</p>",
            field(v, "myth_bust")
        );
    }
    b += "</section>";
    if !array(&v["comparison_rows"]).is_empty() {
        b += &section(
            "식약처 수입 등록 제품 비교",
            table(
                &[
                    "제품",
                    "제조원 / 국가",
                    "감자 함량 (%)",
                    "100g당 열량",
                    "포장 단위",
                    "수입원",
                ],
                array(&v["comparison_rows"]).iter().map(|r| {
                    (
                        String::new(),
                        vec![
                            field(r, "name"),
                            format!("{} / {}", field(r, "mfg"), field(r, "country")),
                            field_value(r, "potato_pct"),
                            field(r, "kcal_100g"),
                            field(r, "pack"),
                            field(r, "importer"),
                        ],
                    )
                }),
            ),
        );
    }
    let tips=[("활용하기",field(v,"practical_tip")),("분량 확인",field(v,"pack_headline")),("보관 전 확인","제품 포장의 보관 온도와 개봉 후 섭취 기한을 확인하세요.".into())].iter().enumerate().map(|(i,(l,t))|format!(r#"<div class="mw-tip-card"><span class="mw-tip-num">{}</span><h3>{l}</h3><p>{t}</p></div>"#,i+1)).collect::<String>();
    b += &section(
        "구매 전 확인할 세 가지",
        format!(r#"<div class="mw-tip-grid">{tips}</div>"#),
    );
    b += &section("구매 안내", commerce("bulk", v));
    b += AD;
    b += &evidence(
        v,
        &[
            ("mfds_api", "식약처 서비스"),
            ("mfds_product_name", "등록 제품명"),
            ("mfds_manufacturer", "제조원"),
            ("mfds_report_no", "품목보고번호"),
            ("mfds_importer", "수입원"),
            ("mfds_korlabel_excerpt", "표시사항 발췌"),
        ],
    );
    b
}
pub(super) fn build(kind: &str, v: &V, prices: &crate::db::Prices, slots: &V) -> Page {
    let (label, href) = match kind {
        "twins" => ("원재료 대조", "/twins"),
        "factories" => ("제조사별 자체상품", "/factories"),
        "bulk" => ("업소용 대용량", "/"),
        _ => ("쿠팡 자체상품", "/#coupang"),
    };
    let name = title(kind, v);
    let mut b = format!(
        r#"<nav class="mw-crumb"><a href="/">홈</a> / <a href="{href}">{label}</a> / {}</nav>"#,
        if kind == "twins" {
            field(v, "display_factory")
        } else {
            name.clone()
        }
    );
    b += &match kind {
        "twins" => twin(v, prices, slots),
        "bulk" => bulk(v),
        _ => hub(kind, v),
    };
    if !array(&v["related"]).is_empty() {
        b += &section(
            &format!("함께 볼 {label}"),
            if kind == "twins" {
                discovery_grid(array(&v["related"]), prices)
            } else {
                grid(kind, array(&v["related"]))
            },
        );
    }
    page_of(
        &name,
        text(
            v,
            match kind {
                "twins" => "verdict",
                "bulk" => "pack_headline",
                "factories" => "display_factory",
                _ => "short_sub",
            },
        ),
        b,
    )
}

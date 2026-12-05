// Included inside integration_tests to reuse the original isolated test router.
async fn read_page(app: &Router, path: &str) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(with_conn_info(
            HttpRequest::builder()
                .uri(path)
                .body(Body::empty())
                .unwrap(),
        ))
        .await
        .unwrap();
    (
        response.status(),
        String::from_utf8(
            response
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .to_vec(),
        )
        .unwrap(),
    )
}

#[tokio::test]
async fn option_c_documents_and_catalog() {
    let (app, state, path) = test_app().await;
    for (url, expected) in [
        ("/", "원재료 대조"),
        ("/twins", "원재료 대조"),
        ("/twins/gomgom-roast-ham", "19980476001352"),
        ("/twins/gomgom-namdo-tteokgalbi", "원재료"),
        ("/factories", "제조사 39곳"),
        ("/factories/maniker", "비교 브랜드 및 원재료 대조"),
        ("/coupang/meat", "mw-share-list"),
        ("/bulk/momstouch-cajun-fries", "15110214"),
        ("/methodology", "Jaccard"),
        ("/about", "밀위키 소개"),
        ("/terms", "이용약관"),
        ("/privacy", "개인정보처리방침"),
    ] {
        let (status, html) = read_page(&app, url).await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains(expected), "{url}");
        assert!(!html.contains('\u{b7}'));
        for removed in [
            concat!("data-", "copy"),
            concat!("mw-ticker", "-bar"),
            "mw-quickbar",
            "쌍둥이",
            "족보",
            "쟁여템",
            "전수조사",
        ] {
            assert!(!html.contains(removed), "{url} leaked {removed}");
        }
        let ld = html
            .split_once("application/ld+json\">")
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert!(serde_json::from_str::<Value>(ld).unwrap()["@graph"].is_array());
    }
    let api = async |path| {
        let (status, body) = read_page(&app, path).await;
        assert_eq!(status, StatusCode::OK);
        serde_json::from_str::<Value>(&body).unwrap()
    };
    assert_eq!(api("/api/v2/overview").await["stats"]["twins_total"], 77);
    assert_eq!(api("/api/v2/twins?filter=coupang").await["total"], 37);
    assert_eq!(api("/api/v2/twins").await["total"], 77);
    let rows = api("/api/v2/twins?category=meat&filter=diff").await;
    assert!(rows["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["category_id"] == "meat" && v["tier"] == "diff"));
    assert_eq!(api("/api/v2/factories").await["total"], 39);
    assert_eq!(api("/api/v2/bulk").await["total"], 12);
    let (_, xml) = read_page(&app, "/sitemap.xml").await;
    let urls: Vec<_> = xml
        .split("<loc>")
        .skip(1)
        .map(|part| {
            part.split_once("</loc>")
                .unwrap()
                .0
                .strip_prefix(&state.cfg.public_base_url)
                .unwrap()
        })
        .collect();
    assert_eq!(urls.len(), 148);
    for url in urls {
        let (status, html) = read_page(&app, url).await;
        assert_eq!(status, StatusCode::OK, "{url}");
        for retired in [
            concat!("100%", " 일치"),
            concat!("mw-", "versus"),
            concat!(">", "vs", "<"),
            "\u{b7}",
            "쌍둥이",
            "족보",
            "쟁여템",
            "전수조사",
        ] {
            assert!(!html.contains(retired), "{url}");
        }
    }
    for url in ["/", "/?q=2kg"] {
        let (_, html) = read_page(&app, url).await;
        for retired in ["id=\"bulk\"", "/#bulk", "href=\"/bulk/"] {
            assert!(!html.contains(retired), "{url}");
        }
    }
    let (_, home) = read_page(&app, "/").await;
    assert_eq!(home.matches("class=\"mw-find-card\"").count(), 16);
    assert_eq!(home.matches("class=\"mw-find-lane\"").count(), 4);
    assert_eq!(home.matches("class=\"mw-card mw-pick\"").count(), 3);
    assert!(!home.contains("class=\"mw-find-photo\""));
    assert!(home.contains("대표 식품 예시 이미지"));
    for (slug, food) in [
        ("gomgom-bite-tteokgalbi", "tteokgalbi"),
        ("gomgom-samgyeop-bacon", "bacon"),
        ("gomgom-galbi-mandu", "mandu"),
        ("gomgom-old-whole-chicken", "wings"),
        ("gomgom-smoke-ham", "ham"),
        ("gomgom-cheddar-cheese", "cheese"),
        ("gomgom-buffalo-wings", "wings"),
        ("gomgom-milk-bread", "bread"),
        ("gomgom-brunch-wurst", "sausage"),
        ("sevenselect-strawberry-milk", "milk"),
        ("gomgom-vienna-sausage", "sausage"),
        ("gomgom-namdo-tteokgalbi", "tteokgalbi"),
        ("gomgom-frank-sausage", "sausage"),
        ("gomgom-light-bacon", "bacon"),
        ("gomgom-chicken-breast-ham", "ham"),
        ("gomgom-gimmari", "gimmari"),
    ] {
        let card = home
            .split_once(&format!(r#"class="mw-find-card" href="/twins/{slug}""#))
            .unwrap()
            .1
            .split_once("</a>")
            .unwrap()
            .0;
        let img = format!(r#"class="mw-studio-photo" src="/images/foods/food-{food}.jpg""#);
        assert_eq!(card.matches(&img).count(), 3, "{slug}");
        assert!(!card.contains(".svg"));
    }
    assert!(home.contains("식약처 자료 확인 2026-12-02"));
    let (_, listing) = read_page(&app, "/twins").await;
    assert_eq!(listing.matches("class=\"mw-find-card\"").count(), 77);
    assert!(!listing.contains("장보기 모음"));
    let (_, filtered) = read_page(&app, "/twins?filter=coupang").await;
    assert_eq!(filtered.matches("class=\"mw-find-card\"").count(), 37);
    let (_, grouped) = read_page(&app, "/twins/gomgom-flat-tteokgalbi").await;
    assert_eq!(
        grouped.matches("<article class=\"mw-alternative").count(),
        2
    );
    assert!(grouped.contains("mw-alternative is-current"));
    assert!(grouped.contains("곰곰 납작한 떡갈비</h3>"));
    assert!(grouped.contains("/twins/gomgom-bite-tteokgalbi\">곰곰 한입 떡갈비"));
    assert!(grouped.contains("<details id=\"evidence\" class=\"mw-drawer\">"));
    assert!(read_page(&app, "/llms.txt")
        .await
        .1
        .contains("같은 공장, 다른 브랜드"));
    for p in [
        "/twins/missing",
        "/cost/missing",
        "/factory/missing",
        "/api/v2/twins/missing",
        "/not-found",
    ] {
        assert_eq!(read_page(&app, p).await.0, StatusCode::NOT_FOUND);
    }
    for (p, dest) in [
        ("/cost/momstouch-cajun-fries", "/bulk/momstouch-cajun-fries"),
        ("/factory/dom-19830262001", "/factories/sajo-oyang"),
    ] {
        let res = app
            .clone()
            .oneshot(HttpRequest::builder().uri(p).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::MOVED_PERMANENTLY);
        assert_eq!(res.headers()[header::LOCATION], dest);
    }
    drop(app);
    state.pool.close().await;
    std::fs::remove_file(path).unwrap();
}
#[tokio::test]
async fn comparison_reads_price_cache_without_network() {
    let (app, state, path) = test_app().await;
    assert!(!state.cfg.coupang_api_enabled());
    let slug = "gomgom-smoke-ham";
    for (slug, side, keyword, unit, image) in [
        (slug, "pb", "곰곰 스모크햄", 800, "test-pb.jpg"),
        (slug, "nb", "목우촌 알뜨레 불고기 스모크햄", 1000, "test-nb.jpg"),
        (
            "sevenselect-strawberry-milk",
            "nb",
            "동원 덴마크 딸기우유",
            500,
            "retail-nb.jpg",
        ),
        (
            "sevenselect-strawberry-milk",
            "pb",
            "세븐셀렉트 딸기우유",
            400,
            "retail-pb.jpg",
        ),
        (
            "gomgom-bite-tteokgalbi",
            "pb",
            "곰곰 한입 떡갈비",
            900,
            "test-sibling.jpg",
        ),
    ] {
        db::upsert_coupang_price(
            &state.pool,
            &db::CoupangPriceRow {
                cache_key: format!("{slug}:{side}"),
                slug: slug.into(),
                side: side.into(),
                keyword: keyword.into(),
                product_id: Some(123),
                product_name: keyword.into(),
                product_price: unit * 2,
                weight_g: Some(200),
                unit_price_100g: Some(unit),
                product_url: "https://link.coupang.com/a/test".into(),
                product_image: format!("https://thumbnail.coupangcdn.com/{image}"),
                is_rocket: true,
                is_free_shipping: false,
                fetched_at: "2026-12-02T12:00:00Z".into(),
            },
        )
        .await
        .unwrap();
    }
    let (_, body) = read_page(&app, &format!("/api/v2/twins/{slug}")).await;
    let row: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(row["savings_pct"], 20);
    assert!(row["related"]
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["category_id"] == row["category_id"]));
    let (_, html) = read_page(&app, &format!("/twins/{slug}")).await;
    assert!(html.contains("100g당 800원") && html.contains("20% 저렴") && html.contains("수수료"));
    let (_, home) = read_page(&app, "/").await;
    assert!(home.contains(r#"class="mw-find-label">100g당 800원</span>"#));
    let base =
        r#"<img class="mw-studio-photo" src="/images/foods/food-ham.jpg" alt="" loading="lazy">"#;
    assert!(home.contains(&format!(r#"{base}<img class="mw-find-photo" data-photo"#)));
    assert!(html.contains(&format!(
        r#"{base}<img class="mw-product-photo" data-photo"#
    )));
    let retail_slug = "sevenselect-strawberry-milk";
    let (_, retail_api) = read_page(&app, &format!("/api/v2/twins/{retail_slug}")).await;
    let retail: Value = serde_json::from_str(&retail_api).unwrap();
    assert!(retail["pb_price"].is_null() && retail["pb_image_url"].is_null());
    assert_eq!(
        retail["nb_image_url"],
        "https://thumbnail.coupangcdn.com/retail-nb.jpg"
    );
    let retail_card = home
        .split_once(&format!(
            r#"class="mw-find-card" href="/twins/{retail_slug}""#
        ))
        .unwrap()
        .1
        .split_once("</a>")
        .unwrap()
        .0;
    assert!(retail_card.contains(
        r#"class="mw-find-photo" data-photo src="https://thumbnail.coupangcdn.com/retail-nb.jpg""#
    ));
    let glass = retail_card
        .split_once(r#"class="mw-find-glass">"#)
        .unwrap()
        .1;
    assert!(glass.contains(r#"class="mw-find-label">비슷한 제품 4종</span>"#));
    assert!(!glass.contains("<time"));
    assert!(!home.contains("retail-pb.jpg"));
    for (side, home_class) in [("nb", "mw-find-photo"), ("pb", "mw-product-photo")] {
        let image = format!("https://thumbnail.coupangcdn.com/test-{side}.jpg");
        let img = |class: &str| {
            format!(
                r#"<img class="{class}" data-photo src="{image}" alt="" referrerpolicy="no-referrer" loading="lazy">"#
            )
        };
        assert_eq!(row[format!("{side}_image_url")], image);
        assert!(home.contains(&img(home_class)), "home {side}");
        assert!(html.contains(&img("mw-product-photo")), "detail {side}");
    }
    let (_, grouped) = read_page(&app, "/twins/gomgom-flat-tteokgalbi").await;
    // Only the sibling has a cached PB image; do not leak its purchase data onto the selected card.
    let (_, sibling) = grouped
        .split_once("<article class=\"mw-alternative\">")
        .unwrap();
    assert!(sibling.contains("test-sibling.jpg") && sibling.contains("100g당 900원"));
    assert_eq!(grouped.matches("test-sibling.jpg").count(), 1);
    drop(app);
    state.pool.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn homepage_serves_editorial_jpegs() {
    let (app, state, path) = test_app().await;
    let (_, home) = read_page(&app, "/").await;
    let (_, listing) = read_page(&app, "/twins").await;
    let (_, detail) = read_page(&app, "/twins/gomgom-flat-tteokgalbi").await;
    let panel = detail
        .split_once("mw-anchor-media")
        .unwrap()
        .1
        .split_once("mw-anchor-copy")
        .unwrap()
        .0;
    let results = detail
        .split_once("mw-alternative-grid")
        .unwrap()
        .1
        .split_once("mw-hero-note")
        .unwrap()
        .0;
    let studio = r#"class="mw-studio-photo" src="/images/foods/food-tteokgalbi.jpg""#;
    assert!(panel.contains(studio) && !panel.contains(".svg"));
    assert_eq!(results.matches(studio).count(), 2);
    assert!(!results.contains(".svg"));
    let (_, recipes) = read_page(&app, "/recipes").await;
    let llms = read_page(&app, "/llms.txt").await.1;
    let cases = [
        ("edward-lee-shin-ramen", 8, &["gomgom-cheddar-cheese"][..]),
        ("ryu-galbae-jeyuk", 5, &[][..]),
        ("yano-shiokonbu-egg", 5, &[][..]),
        ("ottogi-sundubu-yeulramen", 4, &[][..]),
        ("ryu-manwon-dakbokkeumtang", 6, &[][..]),
        (
            "nongshim-shin-toowoomba",
            6,
            &[
                "gomgom-prebiotics-milk",
                "gomgom-cheddar-cheese",
                "gomgom-samgyeop-bacon",
            ][..],
        ),
    ];
    assert_eq!(
        recipes.matches("class=\"mw-card mw-pick\"").count(),
        cases.len()
    );
    assert!(home.contains("href=\"/recipes\">전체 6개 보기"));
    assert_eq!(
        read_page(&app, "/recipes/missing").await.0,
        StatusCode::NOT_FOUND
    );
    let mut urls = Vec::new();
    for (index, (slug, count, expected_links)) in cases.iter().enumerate() {
        let route = format!("/recipes/{slug}");
        let url = format!("/images/recipes/recipe-{slug}.jpg");
        assert!(recipes.contains(&url) && llms.contains(&route));
        assert_eq!(home.contains(&url), index < 3);
        let (status, page) = read_page(&app, &route).await;
        assert_eq!(status, StatusCode::OK);
        assert!(page.contains(&url) && page.contains("레시피 대표 표지는 생성형 이미지입니다."));
        assert!(page.contains("2026-11-21 ~ 2026-12-04"));
        assert_eq!(page.matches("type=\"checkbox\"").count(), *count);
        assert_eq!(
            page.matches("같은 제조사 원재료 대조 보기").count(),
            expected_links.len()
        );
        for twin in *expected_links {
            assert!(page.contains(&format!(r#"href="/twins/{twin}""#)));
        }
        let steps = page
            .split_once("class=\"mw-recipe-steps\"")
            .unwrap()
            .1
            .split_once("</ol>")
            .unwrap()
            .0;
        assert_eq!(steps.matches("<li>").count(), 4);
        assert_eq!(page.matches("class=\"mw-card mw-pick\"").count(), 3);
        assert!(!page.contains(&format!(r#"class="mw-card mw-pick" href="{route}""#)));
        urls.push(url);
    }
    for food in [
        "tteokgalbi",
        "milk",
        "mandu",
        "nugget",
        "ham",
        "cheese",
        "wings",
        "bread",
        "sausage",
        "soymilk",
        "tteokbokki",
        "udon",
        "gimmari",
        "bacon",
    ] {
        let url = format!("/images/foods/food-{food}.jpg");
        assert!(listing.contains(&format!(r#"class="mw-studio-photo" src="{url}""#)));
        urls.push(url);
    }
    for url in urls {
        let response = app
            .clone()
            .oneshot(with_conn_info(
                HttpRequest::builder()
                    .uri(&url)
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{url}");
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/jpeg");
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        assert!(bytes.starts_with(&[0xff, 0xd8, 0xff]) && bytes.ends_with(&[0xff, 0xd9]));
    }
    drop(app);
    state.pool.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn recipe_buy_buttons_and_product_fallback_links() {
    let (app, state, path) = test_app().await;

    // 1. Every recipe page renders right-side Coupang buy buttons and disclosure
    for (slug, expected_buy_count) in [
        ("edward-lee-shin-ramen", 8),
        ("ryu-galbae-jeyuk", 5),
        ("yano-shiokonbu-egg", 5),
        ("ottogi-sundubu-yeulramen", 4),
        ("ryu-manwon-dakbokkeumtang", 6),
        ("nongshim-shin-toowoomba", 6),
    ] {
        let (status, html) = read_page(&app, &format!("/recipes/{slug}")).await;
        assert_eq!(status, StatusCode::OK, "{slug}");
        assert_eq!(
            html.matches("class=\"mw-qchip mw-recipe-buy\"").count(),
            expected_buy_count,
            "{slug}"
        );
        assert!(html.contains("구매하기 ↗"), "{slug}");
        assert!(html.contains("https://link.coupang.com/"), "{slug}");
        assert!(html.contains("수수료를 제공받을 수 있습니다"), "{slug}");
        assert!(!html.contains("파트너스 발급 후 연동 예정"), "{slug}");
    }

    // 2. apply_commerce prefers exact product link and exposes fallback search link without duplication
    let slots = json!({
        "twins": {
            "sample-pair": {
                "pb_search_keyword": "곰곰 샘플",
                "nb_search_keyword": "브랜드 샘플",
                "pb_url": "https://link.coupang.com/a/exactPb1",
                "pb_fallback_url": "https://link.coupang.com/a/fallbackPb1",
                "nb_url": "",
                "nb_fallback_url": "https://link.coupang.com/a/fallbackNb1",
                "track_via_api": true
            }
        }
    });
    let mut row = json!({ "slug": "sample-pair" });
    direction_c::apply_commerce(&mut row, "twins", &slots, &db::Prices::default());
    assert_eq!(row["pb_url"], "https://link.coupang.com/a/exactPb1");
    assert_eq!(row["pb_fallback_url"], "https://link.coupang.com/a/fallbackPb1");
    assert_eq!(row["pb_is_fallback"], false);
    // When nb_url is empty (sold out / unmatched), nb_url falls back to nb_fallback_url with is_fallback=true
    assert_eq!(row["nb_url"], "https://link.coupang.com/a/fallbackNb1");
    assert!(row["nb_fallback_url"].is_null());
    assert_eq!(row["nb_is_fallback"], true);

    // 3. Fallback-only PB page clearly distinguishes search link and shows stock status badge
    let (_, fallback_page) = read_page(&app, "/twins/gomgom-prebiotics-milk").await;
    assert!(fallback_page.contains("쿠팡에서 상품 검색 ↗"));
    assert!(fallback_page.contains("품절 시 다른 제조사 상품이 보일 수 있으니"));
    assert!(fallback_page.contains("쿠팡 미판매 또는 품절 (2026-12-05 확인)"));
    let (_, exact_page) = read_page(&app, "/twins/gomgom-frank-sausage").await;
    assert!(exact_page.contains("쿠팡에서 가격 확인 ↗"));
    assert!(!exact_page.contains("쿠팡에서 상품 검색 ↗"));
    assert!(!exact_page.contains("쿠팡 미판매 또는 품절"));

    // 4. SQLite coupang_stock_status sync stores slot statuses cleanly
    let live_slots = direction_c::slots().await;
    let synced = db::sync_stock_status_from_slots(&state.pool, &live_slots)
        .await
        .unwrap();
    assert!(synced >= 120, "expected >=120 synced stock rows, got {synced}");
    let (status, streak): (String, i64) = sqlx::query_as(
        "SELECT stock_status, miss_streak FROM coupang_stock_status WHERE cache_key = 'gomgom-prebiotics-milk:pb'",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!(status, "not_found");
    assert_eq!(streak, 1);

    drop(app);
    state.pool.close().await;
    std::fs::remove_file(path).unwrap();
}

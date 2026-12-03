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
        ("/", "같은 공장 1:1 비교"),
        ("/twins", "같은 공장 1:1 비교"),
        ("/twins/gomgom-roast-ham", "19980476001352"),
        ("/twins/gomgom-namdo-tteokgalbi", "원재료"),
        ("/factories", "제조사 39곳"),
        ("/factories/maniker", "비교 브랜드 및 일치율"),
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
    assert_eq!(
        read_page(&app, "/sitemap.xml")
            .await
            .1
            .matches("<url>")
            .count(),
        141
    );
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
    let slug = "gomgom-roast-ham";
    for (side, keyword, unit) in [
        ("pb", "곰곰 로스구이 햄", 800),
        ("nb", "목우촌 주부9단 로스구이햄", 1000),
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
                product_image: String::new(),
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
    drop(app);
    state.pool.close().await;
    std::fs::remove_file(path).unwrap();
}

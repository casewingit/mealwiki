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
async fn direction_c_documents_and_indexes_without_javascript() {
    let (app, state, db) = test_app().await;
    for (path, expected) in [
        ("/", "SearchAction"),
        ("/cost/momstouch-cajun-fries", "FAQPage"),
        ("/pb/gomgom-19860379001263", "동일 공장 ≠ 동일 레시피"),
        ("/factory/dom-19860379001", "Organization"),
        ("/about", "밀위키 소개"),
        ("/methodology", "레시피"),
        ("/privacy", "개인정보처리방침"),
        ("/terms", "이용약관"),
    ] {
        let (status, html) = read_page(&app, path).await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            html.contains("<h1") && html.contains(expected),
            "{path}: {expected}"
        );
        assert!(!html.contains('\u{00b7}'));
        let ld = html
            .split_once("<script type=\"application/ld+json\">")
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        let json: Value = serde_json::from_str(ld).unwrap();
        assert!(json["@graph"].is_array());
        if path.starts_with("/cost/") || path.starts_with("/pb/") {
            for needle in [
                "Product",
                "FAQPage",
                "BreadcrumbList",
                "<details",
                "data-copy",
                "mw-ad-slot",
                "비제휴",
            ] {
                assert!(html.contains(needle));
            }
        }
    }
    let (_, xml) = read_page(&app, "/sitemap.xml").await;
    assert_eq!(xml.matches("<url>").count(), 638);
    assert_eq!(xml.matches("/factory/").count(), 65);
    let (_, md) = read_page(&app, "/llms.txt").await;
    assert_eq!(md.matches("/cost/").count(), 18);
    assert!(md.contains("/pb/") && md.contains("/factory/"));
    drop(app);
    state.pool.close().await;
    std::fs::remove_file(db).unwrap();
}
#[tokio::test]
async fn v2_filters_detail_factory_and_real_404() {
    let (app, state, db) = test_app().await;
    for path in [
        "/bad",
        "/cost/non-existent-slug",
        "/pb/missing",
        "/factory/unknown",
        "/api/v2/costs/bad",
        "/api/v2/pb/bad",
        "/api/v2/factories/bad",
        "/menu/missing",
        "/share/missing",
    ] {
        assert_eq!(
            read_page(&app, path).await.0,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
    let get = |path| {
        let r = app.clone();
        async move {
            let (status, text) = read_page(&r, path).await;
            assert_eq!(status, StatusCode::OK);
            serde_json::from_str::<Value>(&text).unwrap()
        }
    };
    let o = get("/api/v2/overview").await;
    assert_eq!(o["featured"].as_array().unwrap().len(), 12);
    assert_eq!(o["costs"].as_array().unwrap().len(), 18);
    assert_eq!(
        get("/api/v2/costs?type=B_TOPPING_COMBO")
            .await
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(get("/api/v2/pb?q=missing-name").await["total"], 0);
    let pb = get("/api/v2/pb/gomgom-19860379001263").await;
    assert_eq!(pb["related"].as_array().unwrap().len(), 4);
    assert_eq!(pb["savings_visible"], false);
    assert_eq!(pb["factory"]["factory_key"], "dom-19860379001");
    assert_eq!(pb["cta"]["live"], false);
    let f = get("/api/v2/factories/dom-19860379001").await;
    assert_eq!(
        f["items"].as_array().unwrap().len(),
        f["pb_slugs"].as_array().unwrap().len()
    );
    drop(app);
    state.pool.close().await;
    std::fs::remove_file(db).unwrap();
}

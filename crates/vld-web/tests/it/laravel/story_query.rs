//! Stories of `VldQuery`: the query string validated by vld in a Laravel
//! handler.

use laravel::http::Json;
use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use serde_json::json;
use vld_web::laravel::{VldInput, VldQuery};

use super::{Order, app};

vld::schema! {
    #[derive(Debug)]
    pub struct Search {
        pub q: Option<String> => vld::string().optional(),
        pub page: i64 => vld::number().int().min(1).with_default(1),
        pub tag: Vec<String> => vld::array(vld::string()).with_default(vec![]),
        pub flag: bool => vld::boolean().with_default(false),
    }
}

fn reply(s: &Search) -> serde_json::Value {
    json!({"q": s.q, "page": s.page, "tag": s.tag, "flag": s.flag})
}

fn api(route: &mut Router) {
    route.get("/search", |VldQuery(s): VldQuery<Search>| async move {
        Json(reply(&s))
    });
    route.post(
        "/orders",
        |VldQuery(s): VldQuery<Search>, VldInput(o): VldInput<Order>| async move {
            Json(json!({"page": s.page, "name": o.name}))
        },
    );
}

fn web(route: &mut Router) {
    route.get("/search", |VldQuery(s): VldQuery<Search>| async move {
        Json(reply(&s))
    });
}

fn query_app() -> laravel::Application {
    app(api, web, |_| {})
}

/// `VldQuery` before `VldInput` in one handler: both run.
#[tokio::test]
async fn query_and_body_together() {
    query_app()
        .post("/api/orders?page=3")
        .json(json!({"name": "al@ex.com", "items": []}))
        .await
        .assert_ok()
        .assert_exact_json(json!({"page": 3, "name": "al@ex.com"}));
}

/// vld's query rules: repeated keys are a list, `q=123` stays text for a
/// string, `flag=on` is `true`.
#[tokio::test]
async fn query_rules() {
    query_app()
        .get("/api/search?tag=a&tag=b&q=123&flag=on")
        .await
        .assert_ok()
        .assert_exact_json(json!({"q": "123", "page": 1, "tag": ["a", "b"], "flag": true}));
}

/// An invalid query is a 422 with the field errors, like every vld adapter:
/// JSON on an API route, a redirect back on a web route.
#[tokio::test]
async fn invalid_query_is_422() {
    let app = query_app();
    let response = app.get("/api/search?page=0").await;
    response.assert_status(422).assert_invalid(&["page"]);
    assert!(response.json()["message"].is_string());
    app.get("/search?page=0")
        .from("/page")
        .await
        .assert_redirect_back_with_errors(&["page"]);
}

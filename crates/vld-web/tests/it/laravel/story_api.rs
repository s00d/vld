//! Stories of a JSON API built on Laravel's `api` routes with `VldInput`,
//! `VldRequestExt::vld` and `invalid_input`.

use laravel::http::{Json, Request};
use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use laravel::validation::ValidationError;
use serde_json::{Value, json};
use vld_web::laravel::{VldInput, VldRequestExt, invalid_input};

use super::{Items, Order, StrictPost, app};

fn api(route: &mut Router) {
    route.post("/orders", |VldInput(o): VldInput<Order>| async move {
        Json(json!({"name": o.name, "items": o.items.len()}))
    });
    route.post(
        "/items",
        |VldInput(Items(items)): VldInput<Items>| async move { format!("{} items", items.len()) },
    );
    route.post("/strict", |VldInput(p): VldInput<StrictPost>| async move {
        Json(p.0)
    });
    route.post("/manual", |request: Request| async move {
        match request.vld::<Order>() {
            Ok(o) => Ok(format!("{} from {}", o.name, request.ip())),
            Err(ValidationError::Invalid(e)) => Ok(format!("fix {} fields", e.errors().len())),
            Err(ValidationError::Failed(e)) => Err(e),
        }
    });
    route.post("/raw", |request: Request| async move {
        let body: Value = request.json()?;
        let order = Order::parse_value(&body).map_err(laravel::Error::from)?; // what `?` does in a `laravel::Result` handler: a 500
        Ok::<_, laravel::Error>(order.name)
    });
    route.post("/bridged", |request: Request| async move {
        let body: Value = request.json()?;
        let order = Order::parse_value(&body).map_err(invalid_input)?;
        Ok::<_, laravel::Error>(order.name)
    });
}

fn api_app() -> laravel::Application {
    app(api, |_| {}, |_| {})
}

/// Given a valid JSON order, when it is posted, then the handler gets the
/// values as sent (Laravel's `TrimStrings` ran on the object).
#[tokio::test]
async fn valid_json_reaches_the_handler() {
    api_app()
        .post("/api/orders")
        .json(json!({"name": " al@ex.com ", "items": [{"sku": "abc", "qty": 2}]}))
        .await
        .assert_ok()
        .assert_exact_json(json!({"name": "al@ex.com", "items": 1}));
}

/// Given an invalid order, when it is posted, then Laravel answers 422
/// `{message, errors}` with dotted keys; a field keeps all its messages.
#[tokio::test]
async fn invalid_json_is_laravels_422() {
    let response = api_app()
        .post("/api/orders")
        .json(json!({"name": "ab", "items": [{"sku": "x", "qty": 0}]}))
        .await;
    response
        .assert_status(422)
        .assert_invalid(&["name", "items.0.sku", "items.0.qty"]);
    let body = response.json();
    assert_eq!(
        body["errors"]["name"].as_array().unwrap().len(),
        2,
        "{body}"
    );
    let first = body["errors"]["name"][0].as_str().unwrap();
    assert_eq!(
        body["message"],
        format!("{first} (and 3 more errors)"),
        "{body}"
    );
}

/// JSON values are not coerced: `"42"` is no number, `"on"` no boolean.
#[tokio::test]
async fn json_is_validated_as_sent() {
    api_app()
        .post("/api/orders")
        .json(json!({"name": "al@ex.com", "items": [{"sku": "abc", "qty": "42"}]}))
        .await
        .assert_status(422)
        .assert_invalid(&["items.0.qty"]);
}

/// A JSON root list: its items' keys are `0.sku`; an object where the list
/// belongs is an error at `input`.
#[tokio::test]
async fn root_list_errors() {
    let app = api_app();
    app.post("/api/items")
        .json(json!([{"sku": "abc", "qty": 1}, {"sku": "abc", "qty": 1}]))
        .await
        .assert_ok()
        .assert_see("2 items");
    app.post("/api/items")
        .json(json!([{"sku": "x", "qty": 1}]))
        .await
        .assert_status(422)
        .assert_invalid(&["0.sku"]);
    app.post("/api/items")
        .json(json!({"sku": "abc"}))
        .await
        .assert_status(422)
        .assert_invalid(&["input"]);
}

/// Laravel's own form fields `_token`, `_method`, `_form` never reach the
/// schema, so a `strict()` schema accepts a body that carries them.
#[tokio::test]
async fn reserved_fields_are_dropped() {
    api_app()
        .post("/api/strict")
        .json(json!({"title": "Hi", "_token": "t", "_method": "PUT", "_form": "f"}))
        .await
        .assert_ok();
    api_app()
        .post("/api/strict")
        .json(json!({"title": "Hi", "extra": 1}))
        .await
        .assert_status(422);
}

/// An empty JSON body is `{}` (required errors); malformed JSON is
/// Laravel's 400; a body over Laravel's 2 MB limit is its 413.
#[tokio::test]
async fn empty_malformed_and_oversized_bodies() {
    let app = api_app();
    app.post("/api/orders")
        .header("content-type", "application/json")
        .await
        .assert_status(422)
        .assert_invalid(&["name", "items"]);
    app.post("/api/orders")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_status(400);
    let pad = "x".repeat(3 * 1024 * 1024);
    app.post("/api/orders")
        .json(json!({"name": pad, "items": []}))
        .await
        .assert_status(413);
}

/// `request.vld()` in a handler that also reads the request: `Invalid` can
/// be rendered by hand.
#[tokio::test]
async fn request_extension() {
    let app = api_app();
    app.post("/api/manual")
        .json(json!({"name": "al@ex.com", "items": []}))
        .await
        .assert_ok()
        .assert_see("al@ex.com from 127.0.0.1");
    app.post("/api/manual")
        .json(json!({"name": "x", "items": [{}]}))
        .await
        .assert_ok()
        .assert_see("fix 3 fields");
}

/// The footgun, pinned: `?` on a raw `VldError` is a 500; `invalid_input`
/// first makes it Laravel's 422.
#[tokio::test]
async fn raw_vld_error_is_a_500() {
    let app = api_app();
    let bad = json!({"name": "x", "items": []});
    app.post("/api/raw").json(&bad).await.assert_status(500);
    app.post("/api/bridged")
        .json(&bad)
        .await
        .assert_status(422)
        .assert_invalid(&["name"]);
}

/// With serde_json's `arbitrary_precision` on (laravel-rust turns it on),
/// a number cannot be spoofed with serde_json's private key: Laravel's JSON
/// reader does not turn it into a number, so the field is invalid (422).
#[tokio::test]
async fn private_number_key_is_not_a_number() {
    api_app()
        .post("/api/orders")
        .header("content-type", "application/json")
        .body(r#"{"name":"al@ex.com","items":[{"sku":"abc","qty":{"$serde_json::private::Number":"5"}}]}"#)
        .await
        .assert_status(422)
        .assert_invalid(&["items.0.qty"]);
}

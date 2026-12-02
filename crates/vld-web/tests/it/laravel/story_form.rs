//! Stories of browser forms on Laravel's `web` routes: redirect back with
//! errors and old input, form lists, checkboxes, multipart text fields.

use laravel::http::client::Attachment;
use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use serde_json::json;
use vld_web::laravel::{VldInput, invalid_input};

use super::{Order, Signup, app};

vld::schema! {
    #[derive(Debug)]
    pub struct Account {
        pub email: String => vld::string().email(),
        pub password: String => vld::string().min(8),
    }
}

vld::schema! {
    #[derive(Debug)]
    pub struct Nested {
        pub account: Account => vld::nested(Account::parse_value),
    }
}

fn web(route: &mut Router) {
    route.post("/signup", |VldInput(s): VldInput<Signup>| async move {
        laravel::http::Json(json!({
            "agree": s.agree, "news": s.news, "nick": s.nick, "note": s.note,
            "age": s.age, "zip": s.zip,
        }))
    });
    route.post("/orders", |VldInput(o): VldInput<Order>| async move {
        format!("{} items", o.items.len())
    });
    route.post("/nested", |VldInput(_): VldInput<Nested>| async { "ok" });
    route.post("/billing", |request: laravel::http::Request| async move {
        let body: serde_json::Value = request
            .parse::<serde_json::Map<String, serde_json::Value>>()?
            .into();
        Order::parse_value(&body).map_err(|e| invalid_input(e).for_form("billing"))?;
        Ok::<_, laravel::Error>("ok")
    });
}

fn web_app() -> laravel::Application {
    app(|_| {}, web, |_| {})
}

/// Given an invalid form from `/page`, when it is posted, then the browser
/// is sent back with the errors and the old input; the top-level password
/// is not flashed (Laravel drops it).
#[tokio::test]
async fn invalid_form_redirects_back() {
    web_app()
        .post("/signup")
        .from("/page")
        .form([("email", "nope"), ("password", "short"), ("agree", "on")])
        .await
        .assert_redirect_back_with_errors(&["email", "password"])
        .assert_session_has_input("email", "nope")
        .assert_session_missing_input("password");
}

/// A nested password field is flashed unless the error handler lists it in
/// `dont_flash`.
#[tokio::test]
async fn nested_password_and_dont_flash() {
    let form = [
        ("account[email]", "nope"),
        ("account[password]", "secret12"),
    ];
    web_app()
        .post("/nested")
        .from("/page")
        .form(form)
        .await
        .assert_redirect_back_with_errors(&["account.email"])
        .assert_session_has_input("account.password", "secret12");
    app(
        |_| {},
        web,
        |errors| {
            errors.dont_flash(["account.password"]);
        },
    )
    .post("/nested")
    .from("/page")
    .form(form)
    .await
    .assert_redirect_back_with_errors(&["account.email"])
    .assert_session_missing_input("account.password");
}

/// `_form=login` files the errors under that form; `for_form("billing")`
/// from a handler under `billing`.
#[tokio::test]
async fn named_forms() {
    web_app()
        .post("/signup")
        .from("/page")
        .form([("_form", "login"), ("email", "nope")])
        .await
        .assert_invalid_in("login", &["email"]);
    web_app()
        .post("/billing")
        .from("/page")
        .form([("name", "x")])
        .await
        .assert_invalid_in("billing", &["name"]);
}

/// Form rows: `items[0]`, `items[5]` (a row removed in the page) are a list
/// whose errors keep the submitted keys; dense rows are a plain list.
#[tokio::test]
async fn form_lists_keep_submitted_keys() {
    let app = web_app();
    app.post("/orders")
        .from("/page")
        .form([
            ("name", "al@ex.com"),
            ("items[0][sku]", "abc"),
            ("items[0][qty]", "1"),
            ("items[5][sku]", "x"),
            ("items[5][qty]", "2"),
        ])
        .await
        .assert_redirect_back_with_errors(&["items.5.sku"]);
    app.post("/orders")
        .header("accept", "application/json")
        .form([
            ("name", "al@ex.com"),
            ("items[0][sku]", "abc"),
            ("items[0][qty]", "1"),
            ("items[1][sku]", "abd"),
            ("items[1][qty]", "1"),
            ("items[2][sku]", "abe"),
            ("items[2][qty]", "3"),
        ])
        .await
        .assert_ok()
        .assert_see("3 items");
}

/// Checkboxes and text: `agree=on` / `agree=1` are `true`, an absent
/// checkbox takes its default, `nick=on` stays text, `note=` is null
/// (`None`), `age=42` a number, `zip=01234` text.
#[tokio::test]
async fn checkboxes_and_text() {
    let app = web_app();
    for agree in ["on", "1", "yes"] {
        app.post("/signup")
            .header("accept", "application/json")
            .form([
                ("email", "al@ex.com"),
                ("password", "secret12"),
                ("agree", agree),
                ("nick", "on"),
                ("note", ""),
                ("age", "42"),
                ("zip", "01234"),
            ])
            .await
            .assert_ok()
            .assert_exact_json(json!({
                "agree": true, "news": false, "nick": "on", "note": null, "age": 42, "zip": "01234",
            }));
    }
    app.post("/signup")
        .header("accept", "application/json")
        .form([
            ("email", "al@ex.com"),
            ("password", "secret12"),
            ("agree", "off"),
        ])
        .await
        .assert_ok()
        .assert_json_path("agree", false);
}

/// Multipart: the text fields are validated, the file field is ignored.
#[tokio::test]
async fn multipart_text_fields() {
    web_app()
        .post("/signup")
        .header("accept", "application/json")
        .attach(
            "avatar",
            Attachment::from_data(b"\x89PNG".to_vec(), "a.png"),
        )
        .form([
            ("email", "al@ex.com"),
            ("password", "secret12"),
            ("agree", "on"),
        ])
        .await
        .assert_ok()
        .assert_json_path("agree", true);
}

/// JSON posted by a browser (`accept: text/html`) is sent back with errors
/// too, as Laravel's own `Valid` does.
#[tokio::test]
async fn json_from_a_browser_redirects_back() {
    web_app()
        .post("/orders")
        .from("/page")
        .json(json!({"name": "x", "items": []}))
        .header("accept", "text/html") // after `json`, which asks for JSON
        .await
        .assert_redirect_back_with_errors(&["name"]);
}

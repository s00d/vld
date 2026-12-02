//! Stories of `VldRule`: a vld schema as a Laravel field rule.

use laravel::http::client::Attachment;
use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use laravel::validation::{Rule, Rules, Valid, ValidationError, ValidationRule};
use serde_json::json;
use vld_web::laravel::VldRule;

use super::app;

#[laravel::input]
#[validate(anyone)]
struct Profile {
    #[validate(required, VldRule::new(vld::string().email()))]
    email: String,
    #[validate(required, VldRule::new(vld::string().min(5)).message("Pick a longer :attribute."))]
    nick: String,
    #[validate(each(VldRule::new(vld::string().uuid())))]
    ids: Vec<String>,
    #[validate(VldRule::new(vld::number().min(1.0)))]
    score: Option<serde_json::Value>,
}

#[laravel::input]
#[validate(anyone)]
struct Upload {
    #[validate(VldRule::new(vld::string()))]
    doc: Option<laravel::http::UploadedFile>,
}

fn api(route: &mut Router) {
    route.post("/profile", |Valid(_): Valid<Profile>| async { "ok" });
    route.post("/upload", |Valid(_): Valid<Upload>| async { "ok" });
}

fn api_app() -> laravel::Application {
    app(api, |_| {}, |_| {})
}

const UUID: &str = "550e8400-e29b-41d4-a716-446655440000";

/// The rule rejects with vld's first message; `.message(..)` replaces it;
/// `each(..)` puts the error at the item's key.
#[tokio::test]
async fn rule_messages_and_keys() {
    let app = api_app();
    app.post("/api/profile")
        .json(json!({"email": "al@ex.com", "nick": "alexa", "ids": [UUID], "score": 3}))
        .await
        .assert_ok();
    let response = app
        .post("/api/profile")
        .json(json!({"email": "nope", "nick": "al", "ids": [UUID, "x"], "score": 3}))
        .await;
    response
        .assert_status(422)
        .assert_invalid(&["email", "nick", "ids.1"]);
    let body = response.json();
    assert_eq!(
        body["errors"]["nick"],
        json!(["Pick a longer nick."]),
        "{body}"
    );
    let email = vld::string().email();
    let vld_message = vld::schema::VldSchema::parse_value(&email, &json!("nope"))
        .unwrap_err()
        .issues[0]
        .message
        .clone();
    assert_eq!(body["errors"]["email"], json!([vld_message]), "{body}");
}

/// A missing optional field is not checked (the rule is not implicit); a
/// JSON number passes a number schema, a JSON string does not.
#[tokio::test]
async fn missing_and_typed_values() {
    assert!(!VldRule::new(vld::string()).implicit());
    let app = api_app();
    app.post("/api/profile")
        .json(json!({"email": "al@ex.com", "nick": "alexa", "ids": []}))
        .await
        .assert_ok();
    app.post("/api/profile")
        .json(json!({"email": "al@ex.com", "nick": "alexa", "ids": [], "score": "3"}))
        .await
        .assert_status(422)
        .assert_invalid(&["score"]);
    app.post("/api/profile")
        .json(json!({"email": "al@ex.com", "nick": "alexa", "ids": [], "score": 0}))
        .await
        .assert_status(422)
        .assert_invalid(&["score"]);
}

/// `Rule::custom(VldRule::new(..))` in code, outside a request.
#[tokio::test]
async fn rules_in_code() {
    let rules = Rules::new().field(
        "iban",
        [
            Rule::required(),
            Rule::custom(VldRule::new(vld::string().min(15))),
        ],
    );
    let input = |v: serde_json::Value| v.as_object().unwrap().clone();
    rules
        .validate(&input(json!({"iban": "DE89370400440532013000"})))
        .await
        .unwrap();
    match rules.validate(&input(json!({"iban": "DE89"}))).await {
        Err(ValidationError::Invalid(e)) => assert!(e.errors().contains_key("iban"), "{e:?}"),
        other => panic!("{other:?}"),
    }
}

/// An uploaded file is rejected by the rule.
#[tokio::test]
async fn files_are_rejected() {
    let response = api_app()
        .post("/api/upload")
        .header("accept", "application/json")
        .attach("doc", Attachment::from_data(b"hello".to_vec(), "a.txt"))
        .await;
    response.assert_status(422);
    assert_eq!(
        response.json()["errors"]["doc"],
        json!(["The doc field must not be a file."])
    );
}

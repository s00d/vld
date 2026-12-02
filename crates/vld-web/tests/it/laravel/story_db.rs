//! Stories of `VldRequestExt::vld_with`: a vld schema plus Laravel rules vld
//! can't check (database `unique` / `exists`), one set of errors.

use std::sync::Mutex;

use laravel::Application;
use laravel::config::Env;
use laravel::config::database::ConnectionConfig;
use laravel::db::{self, sqlx::AssertSqlSafe};
use laravel::http::Request;
use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use laravel::validation::{DatabaseRules, Field, Rule, RuleError, Rules, ValidationRule};
use serde_json::json;
use vld_web::laravel::VldRequestExt;

use super::app;

vld::schema! {
    #[derive(Debug)]
    pub struct NewUser {
        pub name: String => vld::string().min(2),
        pub email: String => vld::string().email(),
        pub team_id: Option<i64> => vld::number().int().min(1).optional(),
    }
}

/// Every value the stand-in "database" rule was asked about.
static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Stands in for `unique`: an async rule that "queries" a table holding
/// `taken@ex.com` and records what it was asked.
struct Taken;

impl ValidationRule for Taken {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        tokio::task::yield_now().await;
        let value = field
            .value
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        ASKED.lock().unwrap().push(value.clone());
        if value == "taken@ex.com" {
            Err(field.reject("The :attribute has already been taken."))
        } else {
            Ok(())
        }
    }
}

fn custom_rules() -> Rules {
    Rules::new()
        .field("email", [Rule::custom(Taken)])
        .field("terms", [Rule::accepted()])
}

async fn store(request: Request) -> laravel::Result<String> {
    let user: NewUser = request.vld_with(custom_rules()).await?;
    Ok(user.email)
}

fn routes(route: &mut Router) {
    route.post("/users", store);
}

fn asked(value: &str) -> bool {
    ASKED.lock().unwrap().iter().any(|v| v == value)
}

/// Given a schema and a stand-in database rule, when input passes both, the
/// handler gets the vld value; a taken email is Laravel's error at `email`.
#[tokio::test]
async fn rules_run_after_the_schema() {
    let app = app(routes, |_| {}, |_| {});
    app.post("/api/users")
        .json(json!({"name": "Ada", "email": "ada@ex.com", "terms": true}))
        .await
        .assert_ok()
        .assert_see("ada@ex.com");
    let response = app
        .post("/api/users")
        .json(json!({"name": "Ada", "email": "taken@ex.com", "terms": true}))
        .await;
    response.assert_status(422);
    assert_eq!(
        response.json()["errors"],
        json!({"email": ["The email has already been taken."]})
    );
}

/// Errors of both merge into one 422: vld's keys first, then Laravel's;
/// a field vld rejected is not handed to the database rule.
#[tokio::test]
async fn errors_merge_and_rejected_fields_are_not_queried() {
    let app = app(routes, |_| {}, |_| {});
    let response = app
        .post("/api/users")
        .json(json!({"name": "A", "email": "not-an-email"}))
        .await;
    response.assert_status(422);
    let errors = response.json()["errors"].clone();
    let keys: Vec<&str> = errors
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["name", "email", "terms"], "{errors}");
    assert_eq!(
        errors["email"],
        json!(["Invalid email address"]),
        "{errors}"
    );
    assert!(!asked("not-an-email"));

    let response = app
        .post("/api/users")
        .json(json!({"name": "A", "email": "taken@ex.com", "terms": true}))
        .await;
    assert_eq!(
        response.json()["errors"],
        json!({"name": ["String must be at least 2 characters"], "email": ["The email has already been taken."]})
    );
}

/// A form: the rule sees the text as submitted; a browser is sent back with
/// both error sets.
#[tokio::test]
async fn form_input_redirects_back_with_both() {
    app(|_| {}, routes, |_| {})
        .post("/users")
        .from("/signup")
        .form([("name", "A"), ("email", "taken@ex.com"), ("terms", "on")])
        .await
        .assert_redirect_back_with_errors(&["name", "email"]);
    assert!(asked("taken@ex.com"));
}

// --- Laravel's own database rules on an in-memory SQLite ----------------

fn db_app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .with_config(|config, _| {
            config.database.default = "primary".into();
            config
                .database
                .add_connection("primary", ConnectionConfig::new("sqlite::memory:"));
        })
        .with_routing(|routing, _| {
            routing.api(|route: &mut Router| {
                route.post("/users", |request: Request| async move {
                    let rules = Rules::new()
                        .field("email", [Rule::unique_in::<String>("users", "email")])
                        .field("team_id", [Rule::exists_in::<i64>("teams", "id")]);
                    let user: NewUser = request.vld_with(rules).await?;
                    Ok::<_, laravel::Error>(user.email)
                });
                route.post("/users/ignore-user", |request: Request| async move {
                    let rules = Rules::new().field(
                        "email",
                        [Rule::unique_in::<String>("users", "email").ignore_user()],
                    );
                    let user: NewUser = request.vld_with(rules).await?;
                    Ok::<_, laravel::Error>(user.email)
                });
            });
        })
        .create()
}

async fn seed(app: &Application) {
    app.scope(async || {
        let connection = db::default_connection()?;
        for sql in [
            "CREATE TABLE users (id BIGINT PRIMARY KEY, email VARCHAR(255) NOT NULL)",
            "CREATE TABLE teams (id BIGINT PRIMARY KEY)",
            "INSERT INTO users (id, email) VALUES (1, 'taylor@example.com')",
            "INSERT INTO teams (id) VALUES (2)",
        ] {
            connection.query(AssertSqlSafe(sql)).statement().await?;
        }
        Ok::<_, laravel::Error>(())
    })
    .await
    .unwrap();
}

/// `unique` and `exists` against a real table, merged with vld's errors.
#[tokio::test]
async fn unique_and_exists_on_sqlite() {
    let app = db_app();
    seed(&app).await;
    app.post("/api/users")
        .json(json!({"name": "Ada", "email": "ada@example.com", "team_id": 2}))
        .await
        .assert_ok();
    let response = app
        .post("/api/users")
        .json(json!({"name": "A", "email": "taylor@example.com", "team_id": 9}))
        .await;
    response.assert_status(422);
    assert_eq!(
        response.json()["errors"],
        json!({
            "name": ["String must be at least 2 characters"],
            "email": ["The email has already been taken."],
            "team_id": ["The selected team id is invalid."],
        })
    );
    // `team_id: 0` fails the schema (`min(1)`): only vld's message.
    let response = app
        .post("/api/users")
        .json(json!({"name": "Ada", "email": "ada@example.com", "team_id": 0}))
        .await;
    assert_eq!(
        response.json()["errors"],
        json!({"team_id": ["Number must be at least 1"]})
    );
}

/// A rule that needs the request (`ignore_user`) can't run without it: 500.
#[tokio::test]
async fn request_rules_fail() {
    let app = db_app();
    seed(&app).await;
    app.post("/api/users/ignore-user")
        .json(json!({"name": "Ada", "email": "ada@example.com"}))
        .await
        .assert_status(500);
}

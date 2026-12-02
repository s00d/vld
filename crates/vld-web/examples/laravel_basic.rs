//! Laravel for Rust example: vld extractors and a vld field rule in a Laravel
//! application.
//!
//! Run:
//! ```sh
//! cargo run -p vld-web --features laravel --example laravel_basic -- serve --port 8000
//! ```
//!
//! Then:
//! ```sh
//! curl -X POST localhost:8000/api/users -H 'content-type: application/json' \
//!      -d '{"name":"A","email":"bad"}'                  # 422 {message, errors}
//! curl 'localhost:8000/api/users?page=0'               # 422 errors.page
//! curl -X POST localhost:8000/api/users -H 'content-type: application/json' \
//!      -d '{"name":"Ada","email":"ada@example.com"}'   # 200
//! ```

use std::process::ExitCode;

use laravel::http::Json;
use laravel::prelude::*;
use laravel::validation::Valid;
use serde_json::json;
use vld_web::laravel::prelude::*;

vld::schema! {
    #[derive(Debug)]
    pub struct CreateUser {
        pub name: String => vld::string().min(2).max(50),
        pub email: String => vld::string().email(),
        pub age: Option<i64> => vld::number().int().min(0).max(150).optional(),
    }
}

vld::schema! {
    #[derive(Debug)]
    pub struct ListUsers {
        pub page: i64 => vld::number().int().min(1).with_default(1),
        pub active: bool => vld::boolean().with_default(true),
    }
}

/// A Laravel input type using a vld schema as one of its field rules.
#[laravel::input]
#[validate(anyone)]
struct Invite {
    #[validate(required, VldRule::new(vld::string().email()))]
    email: String,
}

/// `POST /api/users` — the JSON body (or a form) validated by vld.
async fn create_user(VldInput(user): VldInput<CreateUser>) -> Json<serde_json::Value> {
    Json(json!({"status": "created", "name": user.name, "email": user.email, "age": user.age}))
}

/// `GET /api/users?page=2&active=on` — the query string validated by vld.
async fn list_users(VldQuery(q): VldQuery<ListUsers>) -> Json<serde_json::Value> {
    Json(json!({"page": q.page, "active": q.active}))
}

/// `POST /api/invites` — Laravel's own validation with a vld rule.
async fn invite(Valid(invite): Valid<Invite>) -> String {
    format!("invited {}", invite.email)
}

fn api(route: &mut Router) {
    route.post("/users", create_user);
    route.get("/users", list_users);
    route.post("/invites", invite);
}

fn main() -> ExitCode {
    Application::configure()
        .with_routing(|routing, _| {
            routing.api(api);
        })
        .run()
}

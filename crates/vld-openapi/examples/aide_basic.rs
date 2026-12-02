//! An aide router documents a vld-validated request body.
//!
//! Run: cargo run -p vld-openapi --example aide_basic --features aide

use axum::Json;
use vld_openapi::aide::aide::axum::{ApiRouter, routing::post_with};
use vld_openapi::aide::aide::openapi::OpenApi;
use vld_openapi::aide::aide::transform::TransformOperation;
use vld_openapi::aide::impl_json_schema;

#[derive(Debug, serde::Serialize, serde::Deserialize, vld::Validate)]
struct CreateUser {
    #[vld(vld::string().min(2).max(100))]
    name: String,
    #[vld(vld::string().email())]
    email: String,
    #[vld(vld::number().int().min(13).max(150).optional())]
    age: Option<i64>,
}
impl_json_schema!(CreateUser);

async fn create_user(Json(body): Json<CreateUser>) -> Json<serde_json::Value> {
    // aide's Json only deserializes: run the vld rules here.
    match CreateUser::validate(&body) {
        Ok(_) => Json(serde_json::json!({"created": body.name})),
        Err(e) => Json(serde_json::json!({"error": e.to_string()})),
    }
}

fn create_user_docs(op: TransformOperation) -> TransformOperation {
    op.summary("Create a user")
}

fn main() {
    let mut api = OpenApi::default();
    let _app: axum::Router = ApiRouter::new()
        .api_route("/users", post_with(create_user, create_user_docs))
        .finish_api(&mut api);
    println!("{}", serde_json::to_string_pretty(&api).unwrap());
}

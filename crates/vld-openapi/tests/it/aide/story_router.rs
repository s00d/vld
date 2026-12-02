//! A real `aide::axum::ApiRouter`, finished into an `OpenApi` document.

use axum::Json;
use serde_json::{Value, json};
use vld_openapi::aide::aide::axum::{ApiRouter, routing::post};
use vld_openapi::aide::aide::openapi::OpenApi;
use vld_openapi::aide::impl_json_schema;

vld::schema! {
    #[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
    pub struct RouterAddress {
        pub city: String => vld::string().min(1),
        pub zip: String => vld::string().min(5).max(10),
    }
}
impl_json_schema!(RouterAddress);

#[derive(Debug, serde::Serialize, serde::Deserialize, vld::Validate)]
#[serde(rename_all = "camelCase")]
struct RouterOrder {
    #[vld(vld::string().min(2).max(50))]
    full_name: String,
    #[vld(vld::string().email().optional())]
    contact_email: Option<String>,
    #[vld(vld::nested!(RouterAddress))]
    ship_to: RouterAddress,
}
impl_json_schema!(RouterOrder);

async fn create_order(Json(order): Json<RouterOrder>) -> Json<String> {
    Json(order.full_name)
}

fn document() -> Value {
    let mut api = OpenApi::default();
    let _router: axum::Router = ApiRouter::new()
        .api_route("/orders", post(create_order))
        .finish_api(&mut api);
    serde_json::to_value(&api).unwrap()
}

/// Given a route taking `Json<RouterOrder>`, when aide finishes the router,
/// then the request body refers to the `RouterOrder` component, which carries
/// the vld rules under the wire names, and the nested address is a component
/// of its own.
#[test]
fn the_document_carries_the_vld_rules() {
    let doc = document();
    let body =
        &doc["paths"]["/orders"]["post"]["requestBody"]["content"]["application/json"]["schema"];
    assert_eq!(body["$ref"], "#/components/schemas/RouterOrder", "{doc:#}");

    let schemas = &doc["components"]["schemas"];
    let order = &schemas["RouterOrder"];
    let p = &order["properties"];
    assert_eq!(
        (
            p["fullName"]["minLength"].clone(),
            p["fullName"]["maxLength"].clone()
        ),
        (json!(2), json!(50))
    );
    assert_eq!(p["contactEmail"]["format"], "email");
    assert_eq!(p["shipTo"]["$ref"], "#/components/schemas/RouterAddress");
    let mut required: Vec<&str> = order["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    required.sort();
    assert_eq!(required, ["fullName", "shipTo"]);

    let zip = &schemas["RouterAddress"]["properties"]["zip"];
    assert_eq!(
        (zip["minLength"].clone(), zip["maxLength"].clone()),
        (json!(5), json!(10))
    );
}

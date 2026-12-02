//! `vld_web::laravel` behaviour tests, through Laravel's own test client
//! (`MakesHttpRequests`): no server, no socket. Routes live in Laravel's
//! `api` group (JSON answers), `web` group (session, redirect back with
//! errors and old input) and the bare `routes` (conformance suite).

mod conformance;
mod corpus_paths;
mod story_api;
mod story_db;
mod story_form;
mod story_query;
mod story_rule;

use laravel::Application;
use laravel::config::Env;
use laravel::config::session::Driver;
use laravel::crypt::{Cipher, Encrypter};
use laravel::errors::Errors;
use laravel::routing::Router;
use serde_json::Value;
use vld::error::VldError;
use vld::schema::{VldParse, VldSchema};

vld::schema! {
    #[derive(Debug, Clone)]
    pub struct Item {
        pub sku: String => vld::string().min(3),
        pub qty: i64 => vld::number().int().min(1),
    }
}

vld::schema! {
    #[derive(Debug, Clone)]
    pub struct Order {
        pub name: String => vld::string().min(5).email(),
        pub items: Vec<Item> => vld::array(vld::nested(Item::parse_value)),
    }
}

vld::schema! {
    #[derive(Debug, Clone)]
    pub struct Signup {
        pub email: String => vld::string().email(),
        pub password: String => vld::string().min(8),
        pub agree: bool => vld::boolean(),
        pub news: bool => vld::boolean().with_default(false),
        pub nick: Option<String> => vld::string().optional(),
        pub note: Option<String> => vld::string().optional(),
        pub age: Option<i64> => vld::number().int().optional(),
        pub zip: Option<String> => vld::string().optional(),
    }
}

/// A JSON root list of items (`[{"sku": ..}]`).
#[derive(Debug)]
pub struct Items(pub Vec<Item>);

impl VldParse for Items {
    fn vld_parse_value(value: &Value) -> Result<Self, VldError> {
        vld::array(vld::nested(Item::parse_value))
            .parse_value(value)
            .map(Items)
    }
}

/// `{title}` and nothing else (a `strict()` object).
#[derive(Debug)]
pub struct StrictPost(pub Value);

impl VldParse for StrictPost {
    fn vld_parse_value(value: &Value) -> Result<Self, VldError> {
        vld::object()
            .field("title", vld::string().min(1))
            .strict()
            .parse_value(value)
            .map(|_| StrictPost(value.clone()))
    }
}

/// An application with a memory session, `routes` in the `api` group and
/// `web` in the `web` group; `errors` configures the error handler.
pub fn app(
    api: impl FnOnce(&mut Router) + 'static,
    web: impl FnOnce(&mut Router) + 'static,
    errors: impl FnOnce(&mut Errors) + 'static,
) -> Application {
    Application::configure()
        .replace_env(Env::default())
        .with_config(|config, _| {
            config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
            config.session.driver = Driver::Memory;
        })
        .with_errors(|e, _| errors(e))
        .with_routing(|routing, _| {
            routing.api(api);
            routing.web(web);
        })
        .create()
}

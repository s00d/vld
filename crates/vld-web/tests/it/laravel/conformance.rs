//! Shared HTTP conformance suite (see `crate::conformance`), success cases
//! only: Laravel answers invalid input with its own `{message, errors}`
//! (the stories pin those), not vld's 422 body.

use laravel::Application;
use laravel::config::Env;
use laravel::http::Method;
use laravel::testing::MakesHttpRequests;
use vld_web::laravel::{VldInput, VldQuery};

use crate::conformance::{Query, Request, Response, User};

fn conformance_app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.post(
                    "/json",
                    |VldInput(u): VldInput<User>| async move { u.reply() },
                );
                route.post(
                    "/form",
                    |VldInput(u): VldInput<User>| async move { u.reply() },
                );
                route.get(
                    "/query",
                    |VldQuery(q): VldQuery<Query>| async move { q.reply() },
                );
            });
        })
        .create()
}

async fn send(r: Request) -> Response {
    let method = Method::from_bytes(r.method.as_bytes()).unwrap();
    let mut request = conformance_app().request(method, &r.uri);
    for (name, value) in r.headers {
        request = request.header(name, String::from_utf8(value).unwrap());
    }
    if !r.body.is_empty() {
        request = request.body(r.body);
    }
    let response = request.await;
    Response {
        status: response.status().as_u16(),
        body: response.text().into_bytes(),
    }
}

conformance_suite! {
    runtime = tokio::test,
    send = send,
    cases = [
        json_valid,
        json_content_type_case_insensitive,
        json_content_type_bare_param,
        json_content_type_unterminated_quote,
        json_content_type_json_suffix,
        json_content_type_json_suffix_params,
        form_valid,
        form_content_type_params,
        query_percent_decoding,
        query_repeated_keys,
        query_coercion_follows_schema,
    ],
}

# Laravel for Rust (vld_web::laravel)

`vld-web = { version = "0.10", features = ["laravel"] }` with `laravel-rust = "0.1"`
(0.1.4+, Rust 1.99). Invalid input gets Laravel's own answer: 422 `{message, errors}` for
JSON, redirect back with errors and old input for forms, the Inertia `errors` prop.

```rust
use laravel::http::Request;
use laravel::validation::{Rule, Rules};
use vld_web::laravel::{invalid_input, VldInput, VldQuery, VldRequestExt};

async fn store(VldInput(order): VldInput<NewOrder>) -> String { /* body: LAST argument */ }
async fn index(VldQuery(search): VldQuery<Search>) -> String { /* any position */ }

async fn store_user(request: Request) -> laravel::Result<String> {
    let rules = Rules::new()
        .field("email", [Rule::unique_in::<String>("users", "email")])
        .field("team_id", [Rule::exists_in::<i64>("teams", "id")]);
    let user: NewUser = request.vld_with(rules).await?;  // vld schema, then Laravel rules
    Ok(user.email)
}

async fn by_hand(request: Request) -> laravel::Result<String> {
    let body: serde_json::Value = request.json()?;
    let order = NewOrder::parse_value(&body).map_err(invalid_input)?; // never `?` a VldError: 500
    Ok(order.email)
}
```

- `request.vld::<T>()?` validates the request when the handler needs the `Request` too.
- `vld_with(rules)`: database rules (`unique_in`, `exists_in`) only see fields vld accepted;
  errors merge under the same dotted keys. Rules that read the request
  (`ignore_user()`, `current_password`) answer 500: pass the values yourself (`.ignore(id)`).
- `VldRule::new(schema)` is a Laravel field rule:
  `#[validate(required, VldRule::new(vld::string().uuid()))]`, `each(VldRule::new(..))`.
- Forms: values follow the schema, `items[0][sku]` is a list, empty fields are `null`,
  `_token` / `_method` / `_form` are removed; an unchecked box needs `.with_default(false)`.
- Several forms on a page: `invalid_input(e).for_form("billing")`.
- Translate before converting: `invalid_input(vld::i18n::translate_error(&e, &translator("de")))`.
- laravel-rust turns on serde_json `arbitrary_precision` and `preserve_order` for the whole build.

Docs: https://s00d.github.io/vld/integrations/web/laravel, https://s00d.github.io/vld/guides/from-laravel

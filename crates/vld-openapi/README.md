[![Crates.io](https://img.shields.io/crates/v/vld-openapi?style=for-the-badge)](https://crates.io/crates/vld-openapi)
[![Downloads](https://img.shields.io/crates/d/vld-openapi?style=for-the-badge)](https://crates.io/crates/vld-openapi)
[![docs.rs](https://img.shields.io/badge/docs-docs.rs-blue?style=for-the-badge)](https://docs.rs/vld-openapi)
[![Guide](https://img.shields.io/badge/guide-s00d.github.io-blue?style=for-the-badge)](https://s00d.github.io/vld/integrations/openapi/utoipa)
[![License](https://img.shields.io/badge/license-MIT-green?style=for-the-badge)](https://github.com/s00d/vld/blob/main/LICENSE)
[![Donate](https://img.shields.io/badge/Donate-Donationalerts-ff4081?style=for-the-badge)](https://www.donationalerts.com/r/s00d88)

# vld-openapi

Use [vld](https://crates.io/crates/vld) schemas in utoipa, schemars and aide, so validation rules and OpenAPI docs come from one definition.

```toml
[dependencies]
vld = "0.10"
vld-openapi = { version = "0.10", features = ["utoipa"] }
utoipa = "6"
```

```rust
vld::schema! {
    #[derive(Debug)]
    pub struct CreateUser {
        pub name: String => vld::string().min(2).max(100),
        pub email: String => vld::string().email(),
    }
}
vld_openapi::utoipa::impl_to_schema!(CreateUser); // utoipa ToSchema + IntoParams

#[derive(utoipa::OpenApi)]
#[openapi(components(schemas(CreateUser)))]
struct ApiDoc; // properties carry minLength, maxLength, format: email
```

| Module | Feature | What it does |
|---|---|---|
| `utoipa` | `utoipa` | `impl_to_schema!`: utoipa 6 `ToSchema` / `IntoParams` from a vld type |
| `schemars` | `schemars` | `impl_json_schema!` (vld → schemars 1 `JsonSchema`) and `impl_vld_parse!` (schemars type → vld validation) |
| `aide` | `aide` | aide 0.16 (alpha) re-exported with the schemars bridge: vld types in aide `ApiRouter` documents |
| `poem_openapi` | `poem-openapi` | `impl_type!`: poem-openapi `Type` / `ParseFromJSON` from a vld type; `VldJson<T>` body answering 422 with every issue |
| `validator` | always | validate JSON against a JSON Schema, inspect and combine schemas, `to_openapi3` |

No feature is on by default; any set can be enabled together. utoipa 5 and
schemars 0.9 (with aide 0.15) were supported up to vld 0.9.x.

- Guide: <https://s00d.github.io/vld/integrations/openapi/utoipa>, <https://s00d.github.io/vld/integrations/openapi/schemars>, <https://s00d.github.io/vld/integrations/openapi/poem-openapi>
- API: <https://docs.rs/vld-openapi>

## Support

If vld helps you, you can support it via [DonationAlerts](https://www.donationalerts.com/r/s00d88).
Bugs and ideas: [issues](https://github.com/s00d/vld/issues).

## License

MIT

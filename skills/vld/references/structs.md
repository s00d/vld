# Structs: schema! and #[derive(Validate)]

```rust
use vld::prelude::*;

vld::schema! {                                   // no feature, no proc-macro
    #[derive(Debug, Clone, serde::Serialize)]
    pub struct User {
        pub name: String => vld::string().min(2).max(50),
        pub email: String as "emailAddress" => vld::string().email(),
        pub address: Address => vld::nested!(Address),
        pub tags: Vec<String> => vld::array(vld::string()).max_len(5).with_default(vec![]),
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize, vld::Validate)]   // feature `derive`
#[serde(rename_all = "camelCase")]
struct SignUp {
    #[vld(vld::string().min(2))]
    display_name: String,
    age: Option<u8>,                             // no #[vld]: the type's default schema
}
```

| | `schema!` | `#[derive(Validate)]` |
|---|---|---|
| parse JSON | `User::parse(input)`, `User::parse_value(&v)` | `SignUp::vld_parse(input)`, `SignUp::vld_parse_value(&v)` |
| check a value | `User::validate(&u)`, `User::is_valid(&u)` | same |
| JSON Schema | `User::json_schema()` (feature `openapi`) | same |
| lenient | `vld::schema_validated!` / `vld::impl_validate_fields!` | `#[vld(lenient)]` |

- Parsing uses the **deserialize** names, `validate()` the **serialize** names.
- `schema!` reads serde `rename` / `rename_all` written inside it; `as "key"` is invisible to
  serde (add a matching `#[serde(rename)]` if the struct derives `Serialize`).
- Lenient: `validate_fields()` / `parse_lenient()` keep the valid fields and report the rest.
- `vld::impl_rules!(Type { field => schema, .. })` adds `self.validate()` to a struct you
  did not declare with vld.
- Field schemas are built once per process: they must be `Send + Sync + 'static`.
- Cross-field rules go on the struct: `#[vld(rules = ...)]` (see `rules.md`).

Docs: https://s00d.github.io/vld/structs/schema-macro, https://s00d.github.io/vld/structs/derive,
https://s00d.github.io/vld/structs/validate-and-lenient

# Cross-field rules

Laravel-style rules between fields: `vld::object_rules()`, attached with `.rules(..)` on
`vld::object()` or `#[vld(rules = ..)]` on a `schema!` / derived struct.

```rust
vld::schema! {
    #[derive(Debug, serde::Serialize)]
    #[vld(rules = vld::object_rules()
        .confirmed("password")                       // = same("password", "password_confirmation")
        .required_if("vatId", "country", ["DE", "FR"])
        .after("ends_at", "starts_at"))]
    pub struct SignUp {
        pub country: String => vld::string(),
        pub vat_id: Option<String> as "vatId" => vld::string().optional(),
        pub password: String => vld::string().min(8).redact(),
        pub starts_at: String => vld::string(),
        pub ends_at: String => vld::string(),
        pub terms: bool => vld::accepted(),          // "on", "yes", "1", 1, true, "true"
    }
}
```

- Methods: `required_if` / `_unless` / `_with` / `_with_all` / `_without` / `_without_all`,
  `prohibited*`, `prohibits`, `present*`, `missing*`, `filled`, `accepted_if`, `declined_if`,
  `confirmed`, `same`, `different`, `gt` / `gte` / `lt` / `lte`, `after` / `before` /
  `after_or_equal` / `before_or_equal` / `date_equals`. Each has a `_msg` twin;
  `with_messages(|rule| ..)` overrides by rule name.
- Codes: `required`, `prohibited`, `present`, `must_be_missing`, `filled`, `accepted`,
  `declined`, `field_compare`. Issues sit at the target field, without the received value.
- Field references are JSON keys (deserialize names), dotted for nesting
  (`"shipping.country"`); no `*` wildcards. `strict()` allows every key a rule mentions.
- Semantics follow Laravel: "empty" = absent, `null`, blank text, `[]`, `{}`; `*_if`
  values match like PHP `==` (`"1"` matches `1`, `"on"` matches `true`).
- Rules run after the fields on the raw input; every issue is reported.
- In the JSON Schema they are the `x-rules` extension (used by `vld::ts`, `vld::fake`, `vld::llm`).
- One-field "when" with a schema: `vld::object().when(field, value, target, schema)`.

Docs: https://s00d.github.io/vld/schemas/objects#cross-field-rules,
https://s00d.github.io/vld/structs/schema-macro#cross-field-rules

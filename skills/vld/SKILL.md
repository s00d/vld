---
name: vld
description: Validate input in Rust with vld — schemas (vld::string(), vld::object(), …), vld::schema! and #[derive(Validate)] structs, Laravel-style cross-field rules (object_rules, confirmed, required_if), errors, custom messages, translations and redaction, the vld-web extractors (axum, actix, ntex, poem, rocket, salvo, warp, rama, tower, tonic, async-graphql, WebSocket, Lambda, Laravel for Rust), vld-data (sqlx, diesel, SeaORM, redis, lapin, MongoDB, CSV, …), vld-openapi (utoipa, schemars, aide, poem-openapi), vld-app (config, env, clap, Tauri), and JSON Schema / TypeScript / fake data / LLM schemas generated from the same schema. Also for migrating validation from Laravel, Zod or the validator crate.
metadata:
  author: s00d
  version: 1.0.0
---

# vld

`vld` is a Zod-like validation library for Rust: describe the data once as a schema,
parse untrusted input into typed values, and get every problem back with its path and a
stable code. The same schema drives web extractors, database checks, OpenAPI, TypeScript,
fake data and LLM schemas. Load only the reference the task needs.

## Ground truth

- One schema per type: `vld::schema!` or `#[derive(Validate)]`. Integrations take any
  `VldParse` type, so never write a second serde-only struct or a parallel check.
- `schema!` types parse with `T::parse` / `T::parse_value`; derived types with
  `T::vld_parse` / `T::vld_parse_value` (not `parse`, to avoid clashing with clap).
  `T::validate(&value)` checks an existing `Serialize` value.
- Generate JSON Schema, OpenAPI, TypeScript (Zod / Valibot / TS types), fake data and LLM
  schemas from the vld type (`T::json_schema()`, `vld::ts`, `vld::fake`, `vld::llm`).
  Never hand-write them next to the schema.
- Text sources (query strings, forms, headers, cookies, env vars, CSV, config) go through
  the adapters or `vld::schema::parse_coerced`. Never convert strings to numbers by hand;
  the schema decides (`zip=01234` stays text for `vld::string()`).
- In a web handler use the extractor of `vld_web::<framework>` (`VldJson`, `VldQuery`,
  `VldForm`, …), never read and parse the body yourself. Errors are 422 / 415 / 413.
- Secrets get `.redact()` on the outermost schema that can see them.
- Cross-field checks (`confirmed`, `required_if`, `gt`, `after`, …) are
  `#[vld(rules = vld::object_rules()...)]` on the struct or `.rules(...)` on
  `vld::object()`, not hand-written `if`s after parsing.
- Match issues by `issue.code.key()`, never by message text. `IssueCode` is
  `#[non_exhaustive]`: add a `_ =>` arm.
- Feature names carry no version (vld 0.10): `ntex`, `utoipa`, `schemars`, `aide`, `sqlx`,
  `sea-orm`, `redis`, `lapin`, `bson`. No feature is on by default; name what you use.
- Laravel for Rust apps: `VldInput` / `VldQuery` / `request.vld()` / `request.vld_with(rules)`.
  Never `?` a raw `VldError` in a Laravel handler (it answers 500): `.map_err(invalid_input)?`.

## Reference routing

- Building schemas (strings, numbers, objects, collections, modifiers, unions, rules): `references/schemas.md`
- `schema!`, `#[derive(Validate)]`, parse vs validate, lenient parsing: `references/structs.md`
- Cross-field rules (`object_rules`, Laravel names and semantics): `references/rules.md`
- Errors, issue codes, custom messages, i18n, formatting, `redact()`: `references/errors.md`
- Web frameworks: framework → feature → extractors, status codes: `references/web.md`
- Laravel for Rust (`vld_web::laravel`, `vld_with`, `VldRule`): `references/laravel.md`
- Databases and queues (vld-data): `references/data.md`
- JSON Schema, utoipa / schemars / aide / poem-openapi, TypeScript, fake data, LLM: `references/openapi.md`
- Config files, env vars, CLI args, Tauri IPC (vld-app): `references/app.md`
- Porting from Laravel, Zod or the validator crate: `references/migrating.md`
- Hosted docs for anything deeper: https://s00d.github.io/vld/

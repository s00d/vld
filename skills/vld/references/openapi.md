# JSON Schema, OpenAPI tools, TypeScript, fake data, LLM

Everything below is generated from the vld type. Never hand-write a schema next to it.

| Need | Feature / crate | API |
|---|---|---|
| JSON Schema 2020-12 / OpenAPI 3.1 | `vld/openapi` | `T::json_schema()`, `T::to_openapi_document()`, `schema.json_schema()` |
| Breaking-change check in CI | `vld/diff` | `vld::diff::diff_schemas(&old, &new).has_breaking()` |
| utoipa 6 | `vld-openapi/utoipa` | `vld_openapi::utoipa::impl_to_schema!(T)` → `ToSchema` + `IntoParams` |
| schemars 1 (okapi, …) | `vld-openapi/schemars` | `vld_openapi::schemars::impl_json_schema!(T)`; `impl_vld_parse!(T)` the other way |
| aide 0.16 (alpha) | `vld-openapi/aide` | `vld_openapi::aide::{aide, impl_json_schema}`; handlers take `axum::Json<T>` |
| poem-openapi 5 | `vld-openapi/poem-openapi` | `vld_openapi::poem_openapi::impl_type!(T)`, `VldJson<T>` (422 body) |
| Validate against a JSON Schema | `vld-openapi` (always) | `vld_openapi::validator::validate_with_schema(&schema, &value)` |
| Zod 3 / Zod 4 / Valibot / TS types | `vld/ts` | `vld::ts::impl_to_zod!(T)` → `T::to_zod_export()`; `impl_to_zod4!`, `impl_to_valibot!`, `impl_to_ts_type!` |
| Fake test data | `vld/fake` (dev-dependency) | `vld::fake::impl_fake!(T)` → `T::fake()`, `T::fake_many(n)`, `T::fake_seeded(seed)` |
| LLM structured output | `vld/llm` | `T::llm_schema(Provider::OpenAiStrict)?`, `vld::llm::parse_llm::<T>(reply)`, `err.llm_feedback()` |

- `Provider`: `OpenAiStrict`, `Anthropic`, `Gemini`, `Generic`; `llm_schema` checks the
  provider's limits before the request. `parse_llm` finds JSON in fenced or prose replies.
- Fields that accept an absent key (`optional`, `nullish`, `with_default`, `catch`) are not
  `required`; `nullable()` stays required.
- Cross-field rules travel as `x-rules`; a `Rule` is visible only through its `json_schema()`.
- Nested `vld::nested!` types become components (`$ref`) in every generator.
- `.describe("..")` sets `description`. Generated TS and fake data know only what the schema says.

Docs: https://s00d.github.io/vld/openapi/json-schema, https://s00d.github.io/vld/openapi/diff,
https://s00d.github.io/vld/openapi/llm, https://s00d.github.io/vld/integrations/openapi/utoipa,
https://s00d.github.io/vld/integrations/openapi/schemars, https://s00d.github.io/vld/integrations/openapi/poem-openapi,
https://s00d.github.io/vld/integrations/codegen/ts, https://s00d.github.io/vld/integrations/codegen/fake

# Web frameworks (vld-web)

`vld-web = { version = "0.10", features = ["<feature>"] }`, module `vld_web::<module>`. The
extractor's `T` is any `VldParse` type (`schema!` / derive); no `Deserialize` needed.

| Framework | Feature | Body / query / path / form / headers / cookies |
|---|---|---|
| axum | `axum` | `VldJson`, `VldQuery`, `VldPath`, `VldForm`, `VldHeaders`, `VldCookie` |
| actix-web | `actix` | same + `VldBodyLimit` |
| ntex 4 | `ntex` (+ `ntex-compress`) | same + `VldBodyLimit` |
| poem | `poem` | same + `VldBodyLimit` |
| rama | `rama` | same + `ValidateJsonLayer`, `VldBodyLimit` |
| Rocket | `rocket` | same + `vld_catchers()` |
| salvo | `salvo` | same |
| warp | `warp` | filters `vld_json`, `vld_query`, `vld_path`, `vld_form`, `vld_headers`, `vld_cookie`, `handle_rejection` |
| Tower | `tower` | `ValidateJsonLayer`, `validated()` |
| tonic | `tonic` | `validate`, `validate_with`, `validate_metadata`, `metadata_interceptor` |
| async-graphql | `async-graphql` | `VldValidator`, `validate`, `vld_error` |
| WebSocket | `tungstenite`, `axum-ws` | `decode`, `encode`, `error_message` |
| AWS Lambda | `lambda` | `validate_json`, `validate_query`, `validate_path`, `validate_event` |
| Laravel for Rust | `laravel` | `VldInput`, `VldQuery`, `vld()` / `vld_with()` — see `laravel.md` |
| MCP / rig tools | `rmcp` / `rig` | `VldParameters`, `parse_args` / `VldTool` |

```rust
use vld_web::axum::{VldJson, VldQuery};

async fn create(VldQuery(q): VldQuery<Paging>, VldJson(user): VldJson<CreateUser>) -> String {
    format!("{} on page {}", user.name, q.page)   // invalid input never gets here
}
```

- Statuses: 422 validation or malformed JSON (`{"error", "issues": [{path, message, code}]}`),
  415 wrong `Content-Type`, 413 body over 2 MiB (`vld_web::common::DEFAULT_BODY_LIMIT`).
- Query / form / header / cookie text follows the schema: `age=42` is a number for
  `vld::number()`, `zip=01234` stays text, `a=1&a=2` is a list, checkbox words are booleans.
- loco-rs: use `vld_web::axum` as is (no feature). Custom adapters: `vld_web::common`.
- Document the same types with `vld-openapi` (see `openapi.md`).

Docs: https://s00d.github.io/vld/integrations/web/overview (per framework:
`/integrations/web/<axum|actix|ntex|poem|rama|rocket|salvo|warp|tower|tonic|async-graphql|websocket|lambda|loco|laravel>`,
AI tools: `/integrations/ai/rmcp`, `/integrations/ai/rig`)

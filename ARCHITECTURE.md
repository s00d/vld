# Architecture

How the workspace is split into crates, which dependency versions an
integration supports, and how it is tested and released. Read this before
adding an integration or moving one to a new dependency major.

## Crates

Six published crates, released together with one version:

| crate | what it holds | depends on |
|---|---|---|
| `vld` | schemas, errors, JSON Schema, `schema!` / `impl_rules!`, form-style field errors; optional TypeScript / Zod / Valibot codegen (`ts`) and fake data (`fake`) | serde, serde_json, optional backends |
| `vld-derive` | `#[derive(Validate)]` (a proc-macro must be its own crate) | syn, quote |
| `vld-web` | HTTP extractors and error responses for every web framework, plus the shared HTTP logic | `vld`, the frameworks (optional) |
| `vld-openapi` | utoipa, schemars (aide) and poem-openapi bridges, the JSON Schema validator | `vld/openapi`, utoipa / schemars / aide (optional) |
| `vld-data` | databases and message queues: sqlx, diesel, sea-orm, surrealdb, bson (MongoDB), tokio-postgres, clickhouse, redis, lapin, rumqttc (MQTT), async-nats, centrifuge-client, socketio-next (Socket.IO), CSV import (csv) | `vld`, the drivers (optional) |
| `vld-app` | application edges: config files (config-rs, figment), clap, tauri | `vld`, the libraries (optional) |

`vld` depends on no framework, so a user's build compiles it in parallel with
the framework, and an integration crate is small glue on top of both.

Not published: `examples/playground`, `fuzz` (own workspace).

### Module per integration, feature per dependency

Every integration is a public module of its group crate, compiled only when
its feature is on. No feature is on by default: a user names what they use.

```toml
vld-web = { version = "0.8", features = ["axum"] }
```

```rust
use vld_web::axum::{VldJson, VldQuery};
```

A module exposes the same items the old single-integration crate did
(`VldJson`, `VldQuery`, …, its error type, `prelude`). Code shared by several
modules of one group lives in a private or `#[doc(hidden)]` module of that
group (`vld_web::common`, `vld_data::db`).

### One version per dependency

Each integration supports the newest released major of its dependency: one
optional dependency, one feature and one module, all named after the
dependency (`ntex`, `utoipa`, `schemars`, `sqlx`, `sea-orm` / `sea_orm`,
`redis`, `lapin`, `bson`), and a requirement on that major only (`ntex =
"4.7"`, `warp = "0.4"`). A new major of a dependency replaces the old one in
the next vld minor release: no per-major features, renamed dependencies or
shared implementations. Which vld release supported an older major is listed
in the docs (Guides → Dropped dependency versions) and in CHANGELOG.md.

### Macros

`#[macro_export]` puts a macro at the crate root, so two modules cannot both
export `impl_to_schema!`. Each macro is exported under a unique hidden name and
re-exported from its module:

```rust
#[doc(hidden)] #[macro_export]
macro_rules! __utoipa_impl_to_schema { /* uses $crate::utoipa::… */ }
pub use crate::__utoipa_impl_to_schema as impl_to_schema;   // in mod utoipa
```

Users write `vld_openapi::utoipa::impl_to_schema!(T)`. Macros used only inside
a crate are not exported.

## Where the former crates went

| 0.7 crate | location (since 0.10, without major suffixes) | feature |
|---|---|---|
| `vld-http-common` | `vld_web::common` (public, for custom adapters) | — |
| `vld-axum`, `vld-actix`, `vld-poem`, `vld-rocket`, `vld-salvo`, `vld-warp`, `vld-rama`, `vld-tower`, `vld-tonic` | `vld_web::<name>` | `<name>` |
| `vld-ntex` | `vld_web::ntex` | `ntex`, `ntex-compress` |
| `vld-utoipa` | `vld_openapi::utoipa` | `utoipa` |
| `vld-schemars`, `vld-aide` | `vld_openapi::schemars`, `vld_openapi::aide`; the validator is `vld_openapi::validator` (always on) | `schemars`, `aide` |
| `vld-ts` | `vld::ts` | `vld/ts` |
| `vld-fake` | `vld::fake` | `vld/fake` |
| `vld-sqlx` | `vld_data::sqlx` | `sqlx` + `postgres` / `mysql` / `sqlite` |
| `vld-diesel` | `vld_data::diesel` | `diesel` + `postgres` / `mysql` / `sqlite` |
| `vld-sea` | `vld_data::sea_orm` | `sea-orm` + `with-*`, `postgres-array` |
| `vld-surrealdb` | `vld_data::surrealdb` | — (no dependency) |
| `vld-redis` | `vld_data::redis` | `redis`, `redis-aio`, `redis-aio-tokio` |
| `vld-lapin` | `vld_data::lapin` | `lapin` |
| `vld-config` | `vld_app::config` | `config-rs`, `figment` |
| `vld-clap` | `vld_app::clap` | `clap` |
| `vld-tauri` | `vld_app::tauri` | — (no dependency) |
| `vld-leptos`, `vld-dioxus` | `vld::form` (server-function validation, no framework code) | — |
| `vld-integration-common` | `vld::form`, `vld::error::{format_path, flatten_issues}`; the DB wrapper macros in `vld_data::db` | — |

The backend features `postgres` / `mysql` / `sqlite` apply to every enabled
driver (`sqlx?/postgres`, `diesel?/postgres`). diesel's postgres and
mysql backends link libpq / libmysqlclient.

## Rust versions

Every crate declares `rust-version = "1.90"`; features whose dependencies need a newer
compiler (salvo, rama, ntex, rig, laravel, sqlx, sea-orm) are listed in MSRV.md. CI builds
with the pinned Rust 1.100.

## Tests

One integration test binary per crate, `tests/it/` (method: TESTING.md). In a
group crate every integration is a module directory compiled with its
feature:

```text
crates/vld-web/tests/it/main.rs        #[cfg(feature = "axum")] mod axum; …
crates/vld-web/tests/it/conformance/   the shared HTTP suite (was vld-http-common's
                                       `conformance` feature, now test-only)
crates/vld-web/tests/it/ntex/          the ntex tests
```

`cargo test -p <group> --all-features` builds the group once and runs every
integration. `cargo hack clippy -p <group> --each-feature
--lib` proves each feature compiles on its own.

## CI and release

- CI: one Linux job per crate group (clippy with all features and each feature
  alone, then tests; openapi and app share a job), one job each on macOS and
  Windows running every group's tests (`just test`), and a `misc` job (fmt,
  docs, deny, package, fuzz, playground). Feature pairs and MSRV toolchains stay
  in the manual `extended` job.
- Releases: Actions -> CI -> Run workflow with a version bumps every crate,
  tags, and publishes the six crates from CI with crates.io trusted publishing
  (PUBLISHING.md).

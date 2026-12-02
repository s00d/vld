//! # vld-data — database and message-queue integrations for `vld`
//!
//! Validate values with `vld` schemas before they are written to a database
//! or a queue and after they are read back, one module per integration.
//! Every module except `surrealdb` is behind its feature; none is on by
//! default:
//!
//! ```toml
//! vld-data = { version = "0.10", features = ["sqlx", "postgres"] }
//! ```
//!
//! | Module | Feature | What it does |
//! |---|---|---|
//! | `sqlx` | `sqlx` + `postgres` / `mysql` / `sqlite` | SQLx 0.9: validate before insert / after select, column wrappers implementing `sqlx::Type` |
//! | `diesel` | `diesel` + `postgres` / `mysql` / `sqlite` | the same for Diesel 2 (`AsExpression` / `FromSqlRow` column wrappers) |
//! | `sea_orm` | `sea-orm` + `with-*`, `postgres-array` | SeaORM 2: validate `ActiveModel`s, `impl_vld_before_save!` |
//! | [`surrealdb`] | — (no dependency) | validate SurrealDB documents through `serde`, `validate_fields!` |
//! | `redis` | `redis` (+ `redis-aio`, `redis-aio-tokio`) | redis 1: a validating JSON wrapper over a connection |
//! | `lapin` | `lapin` | lapin 4: a validating JSON wrapper over a RabbitMQ channel |
//! | `bson` | `bson` | bson 3: validate MongoDB documents (relaxed Extended JSON) before insert / after find |
//! | `postgres_types` | `tokio-postgres` | `ToSql` / `FromSql` JSON and scalar columns for tokio-postgres / postgres, validated both ways |
//! | `clickhouse` | `clickhouse` | validate rows before `Insert::write` / after `fetch_all` |
//! | `rumqttc` | `rumqttc` | validated JSON publish / decode for MQTT (rumqttc) |
//! | `nats` | `nats` | validated JSON publish / request / respond / decode for NATS (async-nats) |
//! | `centrifuge` | `centrifuge` | validated JSON publish / RPC / decode for the Centrifugo client (centrifuge-client 0.1) |
//! | `socketio` | `socketio` | validated emit / emit-with-ack / handler wrappers / acks for the Socket.IO client (socketio-next 0.2) |
//! | `csv` | `csv` | validated CSV import: every record as a vld type, failing rows with their line |
//!
//! Each integration supports the newest major of its dependency; older
//! majors (sqlx 0.8, SeaORM 1, redis 0.x, lapin 2 / 3, bson 2) were supported
//! up to vld 0.9.x. The backend features `postgres` / `mysql` / `sqlite` apply
//! to every enabled sqlx / diesel driver; diesel's postgres and mysql backends
//! link libpq / libmysqlclient.
//!
//! ```rust
//! use vld_data::surrealdb::prelude::*;
//!
//! vld::schema! {
//!     #[derive(Debug)]
//!     pub struct NameField {
//!         pub value: String => vld::string().min(1),
//!     }
//! }
//!
//! assert!(VldText::<NameField>::new("Alice").is_ok());
//! assert!(VldText::<NameField>::new("").is_err());
//! ```
//!
//! Some features need a newer compiler than the crate's `rust-version`
//! (see MSRV.md); cargo reports the dependency's `rust-version` then.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]

pub use vld;

#[cfg(any(feature = "rumqttc", feature = "nats", feature = "centrifuge"))]
mod codec;
mod db;
mod macros;

#[cfg(feature = "bson")]
#[cfg_attr(docsrs, doc(cfg(feature = "bson")))]
pub mod bson;
#[cfg(feature = "centrifuge")]
#[cfg_attr(docsrs, doc(cfg(feature = "centrifuge")))]
pub mod centrifuge;
#[cfg(feature = "clickhouse")]
#[cfg_attr(docsrs, doc(cfg(feature = "clickhouse")))]
pub mod clickhouse;
#[cfg(feature = "csv")]
#[cfg_attr(docsrs, doc(cfg(feature = "csv")))]
pub mod csv;

#[cfg(feature = "diesel")]
#[cfg_attr(docsrs, doc(cfg(feature = "diesel")))]
pub mod diesel;
#[cfg(feature = "lapin")]
#[cfg_attr(docsrs, doc(cfg(feature = "lapin")))]
pub mod lapin;
#[cfg(feature = "nats")]
#[cfg_attr(docsrs, doc(cfg(feature = "nats")))]
pub mod nats;
#[cfg(feature = "tokio-postgres")]
#[cfg_attr(docsrs, doc(cfg(feature = "tokio-postgres")))]
pub mod postgres_types;
#[cfg(feature = "redis")]
#[cfg_attr(docsrs, doc(cfg(feature = "redis")))]
pub mod redis;
#[cfg(feature = "rumqttc")]
#[cfg_attr(docsrs, doc(cfg(feature = "rumqttc")))]
pub mod rumqttc;
#[cfg(feature = "sea-orm")]
#[cfg_attr(docsrs, doc(cfg(feature = "sea-orm")))]
pub mod sea_orm;
#[cfg(feature = "socketio")]
#[cfg_attr(docsrs, doc(cfg(feature = "socketio")))]
pub mod socketio;
#[cfg(feature = "sqlx")]
#[cfg_attr(docsrs, doc(cfg(feature = "sqlx")))]
pub mod sqlx;
pub mod surrealdb;

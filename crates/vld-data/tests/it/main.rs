//! `vld-data` behaviour tests, one test binary: one module per integration,
//! compiled with its feature(s). See the workspace `TESTING.md`.

// diesel's QueryableByName derive expands to `Self { id: id, .. }`, which clippy
// >= 1.99 flags as redundant_field_names; an item attribute does not reach the impl.
#![allow(clippy::redundant_field_names)]

mod story_db;
mod surrealdb;

#[cfg(any(
    feature = "bson",
    feature = "tokio-postgres",
    feature = "clickhouse",
    feature = "rumqttc",
    feature = "nats",
    feature = "centrifuge",
    feature = "socketio",
    feature = "csv"
))]
mod issues;

#[cfg(feature = "bson")]
mod bson;
#[cfg(feature = "centrifuge")]
mod centrifuge;
#[cfg(feature = "clickhouse")]
mod clickhouse;
#[cfg(feature = "csv")]
mod csv;
#[cfg(feature = "nats")]
mod nats;
#[cfg(feature = "tokio-postgres")]
mod postgres_types;
#[cfg(feature = "rumqttc")]
mod rumqttc;
#[cfg(feature = "socketio")]
mod socketio;

#[cfg(all(feature = "diesel", feature = "sqlite"))]
mod diesel;
#[cfg(feature = "lapin")]
mod lapin;
#[cfg(feature = "redis")]
mod redis;
#[cfg(feature = "sea-orm")]
mod sea;
#[cfg(feature = "sqlx")]
mod sqlx;

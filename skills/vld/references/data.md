# Databases and queues (vld-data)

`vld-data = { version = "0.10", features = [..] }`. Validate before a write and after a
read with the same `VldParse` type. No feature is on by default.

| Module | Feature | Entry points |
|---|---|---|
| `sqlx` | `sqlx` + `postgres` / `mysql` / `sqlite` | `validate_insert`, `validate_row(s)`, `Validated<S, T>`, columns `VldText` / `VldInt` / `VldFloat` / `VldBool` |
| `diesel` | `diesel` + backend | the same for Diesel 2 |
| `sea_orm` | `sea-orm` (+ `with-*`, `postgres-array`) | `validate_active`, `validate_model`, `impl_vld_before_save!` |
| `surrealdb` | — | `validate_fields!`, documents through serde |
| `bson` | `bson` | `to_document`, `from_document`, `validate_document(s)` |
| `postgres_types` | `tokio-postgres` | `Validated<S, T>` JSON / JSONB, scalar columns (`ToSql` / `FromSql`) |
| `clickhouse` | `clickhouse` | `insert_validated`, `fetch_all_validated`, `validate_rows` |
| `redis` | `redis` (+ `redis-aio`, `redis-aio-tokio`) | `RedisConn::new(conn)`, `AsyncRedisConn::new(conn)` |
| `lapin` | `lapin` | `LapinChannel::new(ch)`: `publish`, `decode_delivery`, `ack_decode`, … |
| `rumqttc` / `nats` | `rumqttc` / `nats` | `publish`, `decode` (nats: `request`, `respond`) |
| `centrifuge` / `socketio` | `centrifuge` / `socketio` | validated publish / RPC / emit, `decode` |
| `csv` | `csv` | `rows::<T>(reader)`, `validate_all`; `RowError` has the line |

```rust
use vld_data::sqlx::prelude::*;

validate_insert::<NewUserSchema, _>(&user)?;   // before INSERT
```

- Library majors: SQLx 0.9, SeaORM 2, redis 1, lapin 4, bson 3 (older ones: vld 0.9.x).
- `sqlx` / `sea-orm` need Rust 1.94; diesel `postgres` / `mysql` link libpq / libmysqlclient.
- Column wrappers decode without re-validating (trusted data); call `validate_row` to re-check.
- Writes check the serialized value (`validate()` semantics, serialize names).
- CSV cells are text and are coerced like query strings; never parse numbers by hand.

Docs: https://s00d.github.io/vld/integrations/database/sqlx (also `/database/diesel`,
`/database/sea-orm`, `/database/surrealdb`, `/database/mongodb`, `/database/tokio-postgres`,
`/database/clickhouse`, `/database/csv`, `/messaging/redis`, `/messaging/lapin`,
`/messaging/mqtt`, `/messaging/nats`, `/messaging/centrifugo`, `/messaging/socketio`, all
under `/integrations`)

//! aide: OpenAPI documents for `vld` types through aide.
//!
//! Feature `aide` (aide 0.16, still an alpha: `0.16.0-alpha.4` and later
//! 0.16 releases; aide 0.15 on schemars 0.9 was supported up to vld 0.9.x).
//! aide builds its documents from `schemars::JsonSchema`, so
//! [`impl_json_schema!`] (the [`schemars`](crate::schemars) bridge, enabled
//! with this feature) makes a vld type usable in the inputs and outputs of
//! an aide `ApiRouter` (`axum::Json<T>`, `Query<T>`, …); nested `vld::nested!`
//! types land under `#/components/schemas/`.
//! aide is re-exported as [`aide`], so your routes use the same aide the
//! bridge was built against.
//!
//! ```rust
//! use vld_openapi::aide::aide::openapi::OpenApi;
//! use vld_openapi::aide::impl_json_schema;
//!
//! vld::schema! {
//!     #[derive(Debug)]
//!     pub struct NewUser {
//!         pub name: String => vld::string().min(2),
//!     }
//! }
//! impl_json_schema!(NewUser);
//!
//! let schema = vld_openapi::aide::aide::generate::in_context(|ctx| {
//!     ctx.schema.subschema_for::<NewUser>()
//! });
//! assert!(schema.as_value().is_object());
//! let _api = OpenApi::default();
//! ```
//!
//! `axum::Json<T>` deserializes with serde and does not run the vld rules:
//! validate in the handler (`T::validate(&body)`).

/// The aide crate this module is built on.
pub use ::aide;

pub use crate::schemars::{impl_json_schema, impl_vld_parse, schemars};

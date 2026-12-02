//! # vld-openapi — `vld` schemas in OpenAPI tools
//!
//! One module per integration, each behind its feature (none is on by
//! default); any set of features compiles together. Each integration supports
//! the newest major of its dependency: utoipa 6, schemars 1 (utoipa 5 and
//! schemars 0.9 were supported up to vld 0.9.x).
//!
//! | module | feature | what it does |
//! |---|---|---|
//! | [`utoipa`] | `utoipa` | `impl_to_schema!`: utoipa `ToSchema` / `IntoParams` from a vld type |
//! | [`schemars`] | `schemars` | `impl_json_schema!` (vld → `schemars::JsonSchema`) and `impl_vld_parse!` (schemars type → vld validation) |
//! | [`aide`] | `aide` | aide 0.16 (alpha) documents from vld types: aide re-exported with the schemars bridge |
//! | [`poem_openapi`] | `poem-openapi` | `impl_type!`: poem-openapi `Type` / `ParseFromJSON` from a vld type; `VldJson<T>` request body answering 422 with every issue |
//! | [`validator`] | always | validate JSON against a JSON Schema, inspect and combine schemas, `to_openapi3` |
//!
//! ```toml
//! vld-openapi = { version = "0.10", features = ["utoipa"] }
//! ```
//!
//! ```rust
//! let schema = serde_json::json!({"type": "string", "minLength": 2});
//! assert!(vld_openapi::validator::validate_with_schema(&schema, &"hi".into()).is_ok());
//! assert!(vld_openapi::validator::validate_with_schema(&schema, &"h".into()).is_err());
//! ```
//!
//! Guide: <https://s00d.github.io/vld/integrations/openapi/utoipa>
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]

pub use vld;

mod macros;

pub mod validator;

#[cfg(feature = "aide")]
#[cfg_attr(docsrs, doc(cfg(feature = "aide")))]
pub mod aide;
#[cfg(feature = "poem-openapi")]
#[cfg_attr(docsrs, doc(cfg(feature = "poem-openapi")))]
pub mod poem_openapi;
#[cfg(feature = "schemars")]
#[cfg_attr(docsrs, doc(cfg(feature = "schemars")))]
pub mod schemars;
#[cfg(feature = "utoipa")]
#[cfg_attr(docsrs, doc(cfg(feature = "utoipa")))]
pub mod utoipa;

/// Fallback for types without nested vld schemas: the inherent
/// `__vld_nested_schemas` of `vld::schema!` / derive types wins over this
/// trait method in `<T>::f()` path resolution.
#[doc(hidden)]
pub trait __VldNestedSchemasFallback {
    fn __vld_nested_schemas() -> Vec<vld::openapi::NestedSchemaEntry> {
        Vec::new()
    }
}

impl<T: ?Sized> __VldNestedSchemasFallback for T {}

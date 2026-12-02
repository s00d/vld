//! vld-openapi behaviour tests: models, stories and corpora, one test binary.
//! See `TESTING.md` at the repository root for the layout and the rules.

mod common;

mod validator;

#[cfg(feature = "aide")]
mod aide;
#[cfg(feature = "poem-openapi")]
mod poem_openapi;
#[cfg(feature = "schemars")]
mod schemars;
#[cfg(feature = "utoipa")]
mod utoipa;

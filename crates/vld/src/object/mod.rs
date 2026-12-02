//! Dynamic objects ([`ZObject`]), cross-field rules ([`ObjectRules`]) and
//! lenient-parsing results.

mod dynamic;
mod field;
mod lenient;
pub(crate) mod rules;

pub use crate::schema::DynSchema;
pub use dynamic::ZObject;
pub use lenient::{FieldResult, ParseResult};
pub use rules::ObjectRules;
pub(crate) use rules::{accepted, declined};

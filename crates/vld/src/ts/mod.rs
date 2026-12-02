//! TypeScript Zod / Valibot schemas and types from `vld` (feature `ts`).
//!
//! Generates [Zod](https://zod.dev/) 3 / 4 or [Valibot](https://valibot.dev/) 1
//! code that accepts the same values as a vld schema, or a plain TypeScript type:
//!
//! - [`to_zod`] / [`to_zod4`] / [`to_valibot`] — an expression for any schema value;
//! - [`to_ts_type`] / [`impl_to_ts_type!`] — a TypeScript type, no runtime library;
//! - [`impl_to_zod!`] / [`impl_to_zod4!`] / [`impl_to_valibot!`] — `Type::to_zod()`,
//!   `Type::to_zod4()`, `Type::to_valibot()` and named exports
//!   ([`ToZod::to_zod_export`]) for a `vld::schema!` or `#[derive(Validate)]` type;
//! - [`to_openapi`] / [`impl_to_openapi!`] — the plain JSON Schema and its `$ref`s.
//!
//! ```
//! use vld::ts::{impl_to_valibot, impl_to_zod, to_zod, ToValibot, ToZod};
//!
//! vld::schema! {
//!     pub struct Address {
//!         pub city: String => vld::string().min(1),
//!     }
//! }
//!
//! vld::schema! {
//!     pub struct Order {
//!         pub shipping: Address => vld::nested!(Address),
//!     }
//! }
//!
//! impl_to_zod!(Address);
//! impl_to_zod!(Order);
//! impl_to_valibot!(Order);
//!
//! assert_eq!(to_zod(&vld::string().email()), "z.string().email()");
//! assert_eq!(vld::ts::to_zod4(&vld::string().email()), "z.email()");
//! assert_eq!(vld::ts::to_ts_type(&vld::string().email()), "string");
//! assert!(Order::to_zod().contains("shipping: z.lazy(() => AddressSchema)"));
//! assert!(Order::to_valibot().starts_with("v.object"));
//!
//! // A TypeScript module: exports for every type, the import is yours.
//! let module = format!(
//!     "import {{ z }} from \"zod\";\n\n{}\n{}",
//!     Address::to_zod_export(),
//!     Order::to_zod_export(),
//! );
//! assert!(module.contains("export type Order = z.infer<typeof OrderSchema>;"));
//! ```
//!
//! Guide: <https://s00d.github.io/vld/integrations/codegen/ts>

use serde_json::Value;

mod rules;

/// Convert a vld schema instance directly to Zod.
///
/// This is the high-level API for users who work with `vld` schemas and do not
/// want to manually call `.json_schema()` and pass raw JSON values around.
///
/// # Example
///
/// ```
/// use vld::openapi::JsonSchema as _;
/// use vld::ts::to_zod;
///
/// let schema = vld::string().min(2).email();
/// let ts = to_zod(&schema);
/// assert!(ts.contains("z.string()"));
/// assert!(ts.contains(".email()"));
/// ```
pub fn to_zod<S>(schema: &S) -> String
where
    S: crate::openapi::JsonSchema,
{
    convert(Zod, &schema.json_schema())
}

/// Convert a vld schema instance directly to Valibot.
///
/// # Example
///
/// ```
/// use vld::ts::to_valibot;
///
/// let schema = vld::string().min(2).email();
/// let ts = to_valibot(&schema);
/// assert!(ts.contains("v.string()"));
/// assert!(ts.contains("v.email()"));
/// ```
pub fn to_valibot<S>(schema: &S) -> String
where
    S: crate::openapi::JsonSchema,
{
    convert(Valibot, &schema.json_schema())
}

/// Convert a vld schema instance directly to Zod 4.
///
/// Zod 4 idioms: top-level formats (`z.email()`, `z.iso.date()`, …),
/// `z.int()`, `z.strictObject` / `z.looseObject`, `{ error }` messages.
///
/// # Example
///
/// ```
/// use vld::ts::to_zod4;
///
/// assert_eq!(to_zod4(&vld::string().max(50).email()), "z.email().max(50)");
/// assert_eq!(to_zod4(&vld::number().int().min(0)), "z.int().min(0)");
/// ```
pub fn to_zod4<S>(schema: &S) -> String
where
    S: crate::openapi::JsonSchema,
{
    convert(Zod4, &schema.json_schema())
}

/// Convert a vld schema instance to a plain TypeScript type expression (no
/// runtime library).
///
/// # Example
///
/// ```
/// use vld::schema::VldSchema as _;
/// use vld::ts::to_ts_type;
///
/// assert_eq!(to_ts_type(&vld::string().email()), "string");
/// assert_eq!(to_ts_type(&vld::array(vld::string().nullable())), "(string | null)[]");
/// ```
pub fn to_ts_type<S>(schema: &S) -> String
where
    S: crate::openapi::JsonSchema,
{
    ts_type(&schema.json_schema()).0
}

/// Convert a vld schema instance to plain JSON Schema (OpenAPI-compatible).
///
/// # Example
///
/// ```
/// use vld::ts::to_openapi;
///
/// let schema = vld::string().min(2).email();
/// let schema_json = to_openapi(&schema);
/// assert_eq!(schema_json["type"], "string");
/// ```
pub fn to_openapi<S>(schema: &S) -> Value
where
    S: crate::openapi::JsonSchema,
{
    schema.json_schema()
}

/// Collect all `$ref` paths from a schema object.
///
/// Designed to be used with [`to_openapi`].
///
/// # Example
///
/// ```
/// use vld::ts::openapi_refs;
///
/// let schema = serde_json::json!({
///     "type": "object",
///     "properties": {
///         "address": { "$ref": "#/components/schemas/Address" }
///     }
/// });
///
/// let refs = openapi_refs(&schema);
/// assert_eq!(refs, vec!["#/components/schemas/Address".to_string()]);
/// ```
pub fn openapi_refs(schema: &Value) -> Vec<String> {
    collect_ref_paths(schema)
}

/// Trait for types that can generate their Zod representation.
///
/// Implement with [`impl_to_zod!`], then call `Type::to_zod()`.
pub trait ToZod {
    /// Generate Zod schema expression for this type (no imports/exports).
    fn to_zod() -> String;

    /// Name used for exports (`export const <Name>Schema`).
    ///
    /// Defaults to the type name; `impl_to_zod!(Type, "Name")` overrides it.
    fn zod_name() -> String {
        short_type_name::<Self>()
    }

    /// `export const <Name>Schema = …;` plus `export type <Name> = z.infer<…>;`.
    ///
    /// `$ref`s to nested schemas become `z.lazy(() => <Nested>Schema)`, so export
    /// nested types as well (under their type name).
    fn to_zod_export() -> String {
        zod_export(&Self::zod_name(), &Self::to_zod())
    }
}

/// Trait for types that can generate their Valibot representation.
pub trait ToValibot {
    /// Generate Valibot schema expression for this type (no imports/exports).
    fn to_valibot() -> String;

    /// Name used for exports (`export const <Name>Schema`).
    ///
    /// Defaults to the type name; `impl_to_valibot!(Type, "Name")` overrides it.
    fn valibot_name() -> String {
        short_type_name::<Self>()
    }

    /// `export const <Name>Schema = …;` plus `export type <Name> = v.InferOutput<…>;`.
    fn to_valibot_export() -> String {
        valibot_export(&Self::valibot_name(), &Self::to_valibot())
    }
}

/// Trait for types that can generate their Zod 4 representation.
///
/// Implement with [`impl_to_zod4!`], then call `Type::to_zod4()`.
pub trait ToZod4 {
    /// Generate Zod 4 schema expression for this type (no imports/exports).
    fn to_zod4() -> String;

    /// Name used for exports (`export const <Name>Schema`).
    ///
    /// Defaults to the type name; `impl_to_zod4!(Type, "Name")` overrides it.
    fn zod4_name() -> String {
        short_type_name::<Self>()
    }

    /// `export const <Name>Schema = …;` plus `export type <Name> = z.infer<…>;`.
    fn to_zod4_export() -> String {
        zod4_export(&Self::zod4_name(), &Self::to_zod4())
    }
}

/// Trait for types that can generate a plain TypeScript type.
///
/// Implement with [`impl_to_ts_type!`], then call `Type::to_ts_type()`.
pub trait ToTsType {
    /// TypeScript type expression for this type.
    fn to_ts_type() -> String;

    /// Name used for exports (`export type <Name>`).
    ///
    /// Defaults to the type name; `impl_to_ts_type!(Type, "Name")` overrides it.
    fn ts_type_name() -> String {
        short_type_name::<Self>()
    }

    /// `export type <Name> = …;`.
    ///
    /// `$ref`s to nested schemas become the bare type name, so export nested
    /// types as well (under their type name).
    fn to_ts_type_export() -> String {
        ts_type_export(&Self::ts_type_name(), &Self::to_ts_type())
    }
}

/// Render a named Zod export:
/// `export const <name>Schema = <expr>;\nexport type <name> = z.infer<typeof <name>Schema>;\n`.
///
/// ```
/// let ts = vld::ts::zod_export("Email", &vld::ts::to_zod(&vld::string().email()));
/// assert!(ts.starts_with("export const EmailSchema = z.string().email();"));
/// assert!(ts.contains("export type Email = z.infer<typeof EmailSchema>;"));
/// ```
pub fn zod_export(name: &str, expr: &str) -> String {
    format!(
        "export const {0}Schema = {1};\nexport type {0} = z.infer<typeof {0}Schema>;\n",
        name, expr
    )
}

/// Render a named Zod 4 export (same shape as [`zod_export`]; Zod 4 keeps
/// `z.infer` and the `import { z } from "zod"` line).
pub fn zod4_export(name: &str, expr: &str) -> String {
    zod_export(name, expr)
}

/// Render a named TypeScript type: `export type <name> = <expr>;\n`.
///
/// ```
/// let ts = vld::ts::ts_type_export("Tags", &vld::ts::to_ts_type(&vld::array(vld::string())));
/// assert_eq!(ts, "export type Tags = string[];\n");
/// ```
pub fn ts_type_export(name: &str, expr: &str) -> String {
    format!("export type {} = {};\n", name, expr)
}

/// Render a named Valibot export (see [`zod_export`]).
pub fn valibot_export(name: &str, expr: &str) -> String {
    format!(
        "export const {0}Schema = {1};\nexport type {0} = v.InferOutput<typeof {0}Schema>;\n",
        name, expr
    )
}

/// `my::mod::User<T>` → `User`.
fn short_type_name<T: ?Sized>() -> String {
    let full = std::any::type_name::<T>();
    let base = full.split('<').next().unwrap_or(full);
    base.rsplit("::").next().unwrap_or(base).to_string()
}

/// Trait for types that can generate plain JSON Schema.
pub trait ToOpenApi {
    /// Generate plain JSON Schema for this type.
    fn to_openapi() -> Value;
}

/// Trait for types that can return discovered `$ref` paths.
pub trait ToRefs {
    /// The `$ref` paths this type's schema points to.
    fn to_refs() -> Vec<String>;
}

/// Implement [`ToZod`] for a `vld::schema!` type.
///
/// `impl_to_zod!(Type, "Name")` sets the export name used by
/// [`ToZod::to_zod_export`] (default: the type name). Nested `$ref`s always
/// point at `<TypeName>Schema`, so rename only top-level (non-nested) types.
///
/// # Example
///
/// ```
/// use vld::ts::{impl_to_zod, ToZod};
///
/// vld::schema! {
///     pub struct Address {
///         pub city: String => vld::string().min(1),
///     }
/// }
/// vld::schema! {
///     pub struct Order {
///         pub shipping: Address => vld::nested!(Address),
///     }
/// }
///
/// impl_to_zod!(Address);
/// impl_to_zod!(Order, "OrderBody");
///
/// let ts = Order::to_zod();
/// assert!(ts.starts_with("z.object("));
///
/// let module = format!(
///     "import {{ z }} from \"zod\";\n\n{}\n{}",
///     Address::to_zod_export(),
///     Order::to_zod_export(),
/// );
/// assert!(module.contains("export const AddressSchema = z.object("));
/// assert!(module.contains("export const OrderBodySchema = z.object("));
/// assert!(module.contains("export type OrderBody = z.infer<typeof OrderBodySchema>;"));
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! __ts_impl_to_zod {
    ($ty:ty $(, $name:expr)?) => {
        impl $crate::ts::ToZod for $ty {
            fn to_zod() -> ::std::string::String {
                $crate::ts::__to_zod_from_value(&<$ty>::json_schema())
            }
            $(
                fn zod_name() -> ::std::string::String {
                    ::std::string::String::from($name)
                }
            )?
        }
    };
}

/// Implement [`ToZod4`] for a `vld::schema!` type (see [`impl_to_zod!`]).
///
/// # Example
///
/// ```
/// use vld::ts::{impl_to_zod4, ToZod4};
///
/// vld::schema! {
///     pub struct User {
///         pub email: String => vld::string().email(),
///     }
/// }
///
/// impl_to_zod4!(User, "UserBody");
/// assert_eq!(User::to_zod4(), "z.object({\n  email: z.email()\n})");
/// assert!(User::to_zod4_export().contains("export type UserBody = z.infer<typeof UserBodySchema>;"));
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! __ts_impl_to_zod4 {
    ($ty:ty $(, $name:expr)?) => {
        impl $crate::ts::ToZod4 for $ty {
            fn to_zod4() -> ::std::string::String {
                $crate::ts::__to_zod4_from_value(&<$ty>::json_schema())
            }
            $(
                fn zod4_name() -> ::std::string::String {
                    ::std::string::String::from($name)
                }
            )?
        }
    };
}

/// Implement [`ToTsType`] for a `vld::schema!` type.
///
/// # Example
///
/// ```
/// use vld::ts::{impl_to_ts_type, ToTsType};
///
/// vld::schema! {
///     pub struct User {
///         pub email: String => vld::string().email(),
///         pub age: Option<i64> => vld::number().int().optional(),
///     }
/// }
///
/// impl_to_ts_type!(User);
/// assert_eq!(User::to_ts_type_export(), "export type User = {\n  age?: number;\n  email: string;\n};\n");
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! __ts_impl_to_ts_type {
    ($ty:ty $(, $name:expr)?) => {
        impl $crate::ts::ToTsType for $ty {
            fn to_ts_type() -> ::std::string::String {
                $crate::ts::__to_ts_type_from_value(&<$ty>::json_schema())
            }
            $(
                fn ts_type_name() -> ::std::string::String {
                    ::std::string::String::from($name)
                }
            )?
        }
    };
}

/// Implement [`ToOpenApi`] for a `vld::schema!` type.
///
/// # Example
///
/// ```
/// use vld::ts::{impl_to_openapi, ToOpenApi};
///
/// vld::schema! {
///     pub struct User {
///         pub email: String => vld::string().email(),
///     }
/// }
///
/// impl_to_openapi!(User);
/// let schema_json = User::to_openapi();
/// assert_eq!(schema_json["type"], "object");
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! __ts_impl_to_openapi {
    // The optional name is accepted for symmetry with `impl_to_zod!`; the JSON
    // Schema itself carries no name.
    ($ty:ty $(, $name:expr)?) => {
        impl $crate::ts::ToOpenApi for $ty {
            fn to_openapi() -> $crate::serde_json::Value {
                <$ty>::json_schema()
            }
        }
        impl $crate::ts::ToRefs for $ty {
            fn to_refs() -> ::std::vec::Vec<::std::string::String> {
                $crate::ts::openapi_refs(&<$ty>::json_schema())
            }
        }
    };
}

/// Implement [`ToValibot`] for a `vld::schema!` type.
///
/// # Example
///
/// ```
/// use vld::ts::{impl_to_valibot, ToValibot};
///
/// vld::schema! {
///     pub struct User {
///         pub email: String => vld::string().email(),
///     }
/// }
///
/// impl_to_valibot!(User);
/// let ts = User::to_valibot();
/// assert!(ts.starts_with("v.object"));
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! __ts_impl_to_valibot {
    ($ty:ty $(, $name:expr)?) => {
        impl $crate::ts::ToValibot for $ty {
            fn to_valibot() -> ::std::string::String {
                $crate::ts::__to_valibot_from_value(&<$ty>::json_schema())
            }
            $(
                fn valibot_name() -> ::std::string::String {
                    ::std::string::String::from($name)
                }
            )?
        }
    };
}

#[doc(inline)]
pub use crate::__ts_impl_to_openapi as impl_to_openapi;
#[doc(inline)]
pub use crate::__ts_impl_to_ts_type as impl_to_ts_type;
#[doc(inline)]
pub use crate::__ts_impl_to_valibot as impl_to_valibot;
#[doc(inline)]
pub use crate::__ts_impl_to_zod as impl_to_zod;
#[doc(inline)]
pub use crate::__ts_impl_to_zod4 as impl_to_zod4;

/// Output dialect of the shared JSON Schema walker.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Zod,
    /// Zod 4: top-level formats (`z.email()`, `z.iso.date()`, …), `z.int()`,
    /// `z.strictObject` / `z.looseObject`, `{ error }` messages.
    Zod4,
    Valibot,
}

use Target::{Valibot, Zod, Zod4};

/// One generated validation step.
///
/// `Check`s become `.refine(...)` (Zod) / `v.check(...)` (Valibot) and are
/// always attached last: a Zod 3 refinement returns `ZodEffects`, which has no
/// `.min()` / `.regex()` etc.
enum Act {
    Plain(String),
    /// `(fn, message)`.
    Check(String, String),
    /// `(fn, message, path)`: an object check reported at `path` (vld's `x-rules`).
    CheckAt(String, String, Vec<String>),
    /// A `/* … */` note on the base expression (something not expressible in JS).
    Note(String),
}

fn plain(s: impl Into<String>) -> Act {
    Act::Plain(s.into())
}

fn check(f: &str, msg: &str) -> Act {
    Act::Check(f.to_string(), msg.to_string())
}

/// `^…$` shape of an ISO time `HH:MM[:SS[.frac]]` (vld's `iso_time`).
const TIME_RE: &str = r"([01]\d|2[0-3]):[0-5]\d(:[0-5]\d(\.\d{1,9})?)?";
/// Time part of `iso_datetime()` / `datetime()`: seconds are required.
const DATETIME_TIME_RE: &str = r"([01]\d|2[0-3]):[0-5]\d:[0-5]\d(\.\d{1,9})?";

/// The date part (first 10 chars) is a real calendar day.
const CALENDAR_FN: &str = "(s) => { const d = new Date(s.slice(0, 10) + \"T00:00:00Z\"); return !isNaN(d.getTime()) && d.toISOString().slice(0, 10) === s.slice(0, 10); }";

const LUHN_FN: &str = "(s) => { if (!/^[\\d -]*$/.test(s)) return false; const d = s.replace(/\\D/g, \"\"); if (d.length < 12 || d.length > 19) return false; let sum = 0; for (let i = 0; i < d.length; i++) { let n = +d[d.length - 1 - i]; if (i % 2) { n *= 2; if (n > 9) n -= 9; } sum += n; } return sum % 10 === 0; }";

/// vld's `cron()` grammar (see `is_valid_cron`).
const CRON_FN: &str = "(s) => { if (s.startsWith(\"@\")) return [\"@yearly\", \"@annually\", \"@monthly\", \"@weekly\", \"@daily\", \"@midnight\", \"@hourly\"].includes(s); const f = s.trim().split(/\\s+/); const M = [\"JAN\", \"FEB\", \"MAR\", \"APR\", \"MAY\", \"JUN\", \"JUL\", \"AUG\", \"SEP\", \"OCT\", \"NOV\", \"DEC\"], D = [\"SUN\", \"MON\", \"TUE\", \"WED\", \"THU\", \"FRI\", \"SAT\"]; let spec = [[0, 59, [], 0], [0, 59, [], 0], [0, 23, [], 0], [1, 31, [], 1], [1, 12, M, 0], [0, 7, D, 1]]; if (f.length === 5) spec = spec.slice(1); else if (f.length !== 6) return false; return f.every((x, i) => { const [lo, hi, names, q] = spec[i]; const val = (v) => { if (/^\\d+$/.test(v)) { const n = +v; return n >= lo && n <= hi ? n : null; } const k = names.indexOf(v.toUpperCase()); return k >= 0 ? lo + k : null; }; if (q && x === \"?\") return true; return x.split(\",\").every((it) => { const [b, st, extra] = it.split(\"/\"); if (extra !== undefined) return false; if (st !== undefined && !(/^\\d+$/.test(st) && +st >= 1 && +st <= Math.max(hi, 1))) return false; if (b === \"*\") return true; const r = b.split(\"-\"); if (r.length === 2) { const a = val(r[0]), c = val(r[1]); return a !== null && c !== null && a <= c; } return r.length === 1 && val(b) !== null; }); }); }";

/// ISBN-10 (mod 11) or ISBN-13 (978/979 + GS1), single `-` / space separators.
const ISBN_FN: &str = "(s) => { if (/^[- ]|[- ]$|[- ]{2}/.test(s)) return false; const d = s.replace(/[- ]/g, \"\"); if (/^\\d{9}[\\dX]$/.test(d)) { let sum = 0; for (let i = 0; i < 10; i++) sum += (10 - i) * (d[i] === \"X\" ? 10 : +d[i]); return sum % 11 === 0; } if (!/^97[89]\\d{10}$/.test(d)) return false; let sum = 0; for (let i = 0; i < 13; i++) sum += +d[12 - i] * (i % 2 ? 3 : 1); return sum % 10 === 0; }";

/// EAN-8 / UPC-A / EAN-13 / GTIN-14 with the GS1 check digit.
const EAN_FN: &str = "(s) => { if (!/^(\\d{8}|\\d{12,14})$/.test(s)) return false; let sum = 0; for (let i = 0; i < s.length; i++) sum += +s[s.length - 1 - i] * (i % 2 ? 3 : 1); return sum % 10 === 0; }";

/// VIN with the North American check digit in position 9.
const VIN_FN: &str = "(s) => { if (!/^[A-HJ-NPR-Z0-9]{17}$/.test(s)) return false; const w = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2]; let sum = 0; for (let i = 0; i < 17; i++) sum += (\"0123456789.ABCDEFGH..JKLMN.P.R..STUVWXYZ\".indexOf(s[i]) % 10) * w[i]; const r = sum % 11; return s[8] === (r === 10 ? \"X\" : String(r)); }";

const REGEX_FN: &str =
    "(s) => { try { new RegExp(s, \"u\"); return true; } catch { return false; } }";

/// `A[DEF]|B[AG]`: an alternation of sorted equal-length codes, grouped by
/// all but their last character.
fn code_alternation(codes: &[&str]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < codes.len() {
        let head = &codes[i][..codes[i].len() - 1];
        let mut last = String::new();
        while i < codes.len() && codes[i].len() == head.len() + 1 && codes[i].starts_with(head) {
            last.push_str(&codes[i][head.len()..]);
            i += 1;
        }
        out.push(if last.len() == 1 {
            format!("{head}{last}")
        } else {
            format!("{head}[{last}]")
        });
    }
    out.join("|")
}

/// IBAN: registry length per country and mod-97 (vld's `iban()`).
fn iban_fn() -> String {
    let lengths: Vec<String> = crate::primitives::IBAN_LENGTHS
        .iter()
        .map(|(c, n)| format!("{c}: {n}"))
        .collect();
    format!(
        "(s) => {{ if (/^ | $| {{2}}/.test(s)) return false; const t = s.replace(/ /g, \"\"); if (!/^[A-Z]{{2}}\\d{{2}}[A-Z0-9]+$/.test(t)) return false; const L = {{ {} }}; if (L[t.slice(0, 2)] !== t.length) return false; let r = 0; for (const c of t.slice(4) + t.slice(0, 4)) {{ const v = parseInt(c, 36); r = (v > 9 ? r * 100 + v : r * 10 + v) % 97; }} return r === 1; }}",
        lengths.join(", ")
    )
}

const JSON_FN: &str = "(s) => { try { JSON.parse(s); return true; } catch { return false; } }";

/// Hostname labels: 1-63 alphanumerics/`-`, no leading/trailing `-`.
const LABEL_RE: &str = "[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?";

/// Actions for a `format` keyword, mirroring vld's own predicate as closely as
/// Zod 3 / Valibot 1 allow. Unknown formats (`decimal`, `int32`, `path`, …)
/// add nothing.
fn format_acts(t: Target, fmt: &str) -> Vec<Act> {
    if t == Zod4 {
        // A top-level Zod 4 format used as an extra check (an `allOf` fragment);
        // on a plain string schema it replaces `z.string()` (see `zod4_format`).
        if let Some((base, mut extra)) = zod4_format(fmt) {
            extra.push(check(
                &format!("(s) => {}.safeParse(s).success", base),
                &format!("Invalid {}", fmt),
            ));
            return extra;
        }
    }
    let both = |zod: &str, valibot: &str| match t {
        Zod | Zod4 => plain(zod),
        Valibot => plain(valibot),
    };
    let re = |r: String| plain(format!("regex({})", r));
    let host = format!("(?=.{{1,253}}$){0}(\\.{0})*", LABEL_RE);
    let http = || re("/^https?:\\/\\/\\S+$/".to_string());
    let uuid_v = |n: u8| {
        vec![
            both("uuid()", "uuid()"),
            re(format!("/^[0-9a-fA-F]{{8}}-[0-9a-fA-F]{{4}}-{}/", n)),
        ]
    };
    let is_ip = |n: u8| match t {
        Zod => format!(
            "z.string().ip({{ version: \"v{}\" }}).safeParse(a).success",
            n
        ),
        Zod4 => format!("z.ipv{}().safeParse(a).success", n),
        Valibot => format!("v.safeParse(v.pipe(v.string(), v.ipv{}()), a).success", n),
    };
    match fmt {
        // Zod/Valibot `email()` are stricter than vld (they need a dot in the domain).
        "email" => vec![both("email()", "email()")],
        // vld `url()` accepts http/https only; `uri()` (string-advanced) shares
        // the `uri` format and is generated as an http(s) URL too.
        "uri" | "url" | "url-strict" => vec![both("url()", "url()"), http()],
        "uuid" => vec![both("uuid()", "uuid()")],
        f if uuid_version(f).is_some() => uuid_v(uuid_version(f).unwrap_or_default()),
        "ipv4" => vec![both("ip({ version: \"v4\" })", "ipv4()")],
        "ipv6" => vec![both("ip({ version: \"v6\" })", "ipv6()")],
        // Zod 4 dropped `.ip()`.
        "ip" if t == Zod4 => vec![check(
            "(s) => z.ipv4().safeParse(s).success || z.ipv6().safeParse(s).success",
            "Invalid IP",
        )],
        "ip" => vec![both("ip()", "ip()")],
        "cidr" => vec![check(
            &format!(
                "(s) => {{ const i = s.indexOf(\"/\"); if (i < 0) return false; const a = s.slice(0, i), p = s.slice(i + 1); if (!/^(0|[1-9]\\d{{0,2}})$/.test(p)) return false; return {} ? +p <= 32 : {} && +p <= 128; }}",
                is_ip(4),
                is_ip(6)
            ),
            "Invalid CIDR",
        )],
        "date" => vec![
            re("/^\\d{4}-\\d{2}-\\d{2}$/".to_string()),
            check(CALENDAR_FN, "Invalid date"),
        ],
        "date-time" => vec![
            re(format!(
                "/^\\d{{4}}-\\d{{2}}-\\d{{2}}[Tt]{}([Zz]|[+-]([01]\\d|2[0-3]):[0-5]\\d)?$/",
                DATETIME_TIME_RE
            )),
            check(CALENDAR_FN, "Invalid datetime"),
        ],
        "time" => vec![re(format!("/^{}$/", TIME_RE))],
        "hostname" => vec![re(format!("/^{}$/", host))],
        "mac" => vec![re("/^[0-9A-Fa-f]{2}(:[0-9A-Fa-f]{2}){5}$/".to_string())],
        "hex" => vec![re("/^[0-9A-Fa-f]+$/".to_string())],
        "slug" => vec![re("/^[a-z0-9]([a-z0-9-]*[a-z0-9])?$/".to_string())],
        "semver" => vec![re(
            "/^v?\\d+\\.\\d+\\.\\d+(?:[-+][\\s\\S]*)?$/".to_string(),
        )],
        "jwt" => vec![re(
            "/^[A-Za-z0-9_-]+\\.[A-Za-z0-9_-]+\\.[A-Za-z0-9_-]+$/".to_string(),
        )],
        "ascii" => vec![re("/^[\\x00-\\x7F]*$/".to_string())],
        "alpha" => vec![re("/^[A-Za-z]*$/".to_string())],
        "alphanumeric" => vec![re("/^[A-Za-z0-9]*$/".to_string())],
        // `\p{Alphabetic}` / `\p{N}`: the properties of Rust's `char::is_alphabetic` / `is_numeric`.
        "alpha-unicode" => vec![re("/^\\p{Alphabetic}*$/u".to_string())],
        "alphanumeric-unicode" => vec![re("/^[\\p{Alphabetic}\\p{N}]*$/u".to_string())],
        "alpha-dash" => vec![re("/^[A-Za-z0-9_-]*$/".to_string())],
        "alpha-dash-unicode" => vec![re("/^[\\p{Alphabetic}\\p{N}_-]*$/u".to_string())],
        "digits" => vec![re("/^[0-9]*$/".to_string())],
        "lowercase" => vec![check("(s) => s === s.toLowerCase()", "Must be lowercase")],
        "uppercase" => vec![check("(s) => s === s.toUpperCase()", "Must be uppercase")],
        "locale" => vec![re("/^[a-z]{2}(-[A-Z]{2})?$/".to_string())],
        "country-code" => vec![re("/^[A-Z]{2}$/".to_string())],
        "currency-code" => {
            let codes: Vec<&str> = crate::primitives::iso4217::CURRENCIES
                .iter()
                .map(|(c, _)| *c)
                .collect();
            vec![re(format!("/^(?:{})$/", code_alternation(&codes)))]
        }
        "cron" => vec![check(CRON_FN, "Invalid cron expression")],
        "credit-card" => vec![check(LUHN_FN, "Invalid credit card")],
        "phone" => vec![re(
            "/^\\+(?=(?:\\D*\\d){8,15}\\D*$)[\\d ()-]*$/".to_string(),
        )],
        // Shape only: vld's strict E.164 check uses libphonenumber metadata.
        "phone-e164" => vec![re("/^\\+[1-9]\\d{1,14}$/".to_string())],
        "color" => {
            let n8 = "\\s*\\+?0*(?:25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)\\s*";
            let pct = "\\s*\\+?0*(?:100|[1-9]?\\d)%\\s*";
            let hue = "\\s*\\+?0*(?:360|3[0-5]\\d|[12]?\\d?\\d)\\s*";
            vec![re(format!(
                "/^(?:#(?:[0-9a-f]{{6}}|[0-9a-f]{{8}})|rgb\\({0},{0},{0}\\)|hsl\\({1},{2},{2}\\))$/i",
                n8, hue, pct
            ))]
        }
        "byte" => vec![re(
            "/^(?:[A-Za-z0-9+\\/]{4})*(?:[A-Za-z0-9+\\/]{4}|[A-Za-z0-9+\\/]{2}==|[A-Za-z0-9+\\/]{3}=)$/"
                .to_string(),
        )],
        "base64url" => vec![re(
            "/^(?:[A-Za-z0-9_-]{4})*(?:[A-Za-z0-9_-]{4}|[A-Za-z0-9_-]{2}(?:==?)?|[A-Za-z0-9_-]{3}=?)$/"
                .to_string(),
        )],
        "json" => vec![check(JSON_FN, "Invalid JSON")],
        // The `pattern` vld writes next to it checks the shape.
        "crypto-address" => vec![Act::Note(
            "crypto address: shape only, checksum not checked".to_string(),
        )],
        "cuid2" => vec![re("/^[a-z][a-z0-9]{1,31}$/".to_string())],
        "ulid" => vec![re("/^[0-7][0-9A-HJKMNP-TV-Z]{25}$/i".to_string())],
        "nanoid" => vec![re("/^[A-Za-z0-9_-]+$/".to_string())],
        "iso3166-alpha2" => vec![re(format!(
            "/^(?:{})$/",
            code_alternation(&crate::primitives::COUNTRIES_ALPHA2)
        ))],
        "iso3166-alpha3" => vec![re(format!(
            "/^(?:{})$/",
            code_alternation(&crate::primitives::COUNTRIES_ALPHA3)
        ))],
        "iban" => vec![check(&iban_fn(), "Invalid IBAN")],
        "bic" => vec![re(format!(
            "/^[A-Z]{{4}}(?:{}|XK)[A-Z0-9]{{2}}(?:[A-Z0-9]{{3}})?$/",
            code_alternation(&crate::primitives::COUNTRIES_ALPHA2)
        ))],
        "isbn" => vec![check(ISBN_FN, "Invalid ISBN")],
        "ean" => vec![check(EAN_FN, "Invalid EAN")],
        "vin" => vec![check(VIN_FN, "Invalid VIN")],
        // Shape only (vld with `jiff` also looks the name up).
        "timezone" => vec![re(
            "/^(?=.{1,255}$)[A-Z][A-Za-z0-9_+-]*(?:\\/[A-Z][A-Za-z0-9_+-]*){0,2}$/".to_string(),
        )],
        "mime" => {
            let name = "[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}";
            vec![re(format!(
                "/^{0}\\/{0}(?:;[ \\t]*{0}=(?:[!#$%&'*+.^_`|~0-9A-Za-z-]+|\"(?:[^\"\\\\\\x00-\\x1f\\x7f-\\x9f]|\\\\[^\\x00-\\x1f\\x7f-\\x9f])*\"))*$/",
                name
            ))]
        }
        "objectid" => vec![re("/^[0-9a-fA-F]{24}$/".to_string())],
        // ECMA-262 syntax; vld checks regex-lite syntax (close, not equal).
        "regex" => vec![check(REGEX_FN, "Invalid regular expression")],
        "single-script" => vec![Act::Note(
            "single-script (Unicode TS #39) not checked".to_string(),
        )],
        "emoji" => vec![re(
            "/^[\\u{1F600}-\\u{1F64F}\\u{1F300}-\\u{1F5FF}\\u{1F680}-\\u{1F6FF}\\u{1F1E0}-\\u{1F1FF}\\u{2702}-\\u{27B0}\\u{2600}-\\u{26FF}\\u{FE00}-\\u{FE0F}\\u{1F900}-\\u{1F9FF}\\u{1FA00}-\\u{1FAFF}\\u{231A}-\\u{231B}\\u{23E9}-\\u{23F3}\\u{23F8}-\\u{23FA}\\u{E0020}-\\u{E007F}\\u{20E3}\\u{200D}\\u{2B50}]+$/u"
                .to_string(),
        )],
        _ => vec![],
    }
}

/// The `N` of a `uuid-vN` format (`1..=8`).
fn uuid_version(fmt: &str) -> Option<u8> {
    fmt.strip_prefix("uuid-v")
        .and_then(|v| v.parse().ok())
        .filter(|v| (1..=8).contains(v))
}

/// Zod 4 top-level string schema for `fmt` plus the checks it still needs, or
/// `None` when the format stays a `z.string()` chain.
///
/// `uuid` maps to `z.guid()`: vld accepts any 8-4-4-4-12 hex string, while
/// Zod 4's `z.uuid()` also checks the RFC 9562 variant bits.
fn zod4_format(fmt: &str) -> Option<(String, Vec<Act>)> {
    let uuid_v = |n: u8| {
        Some((
            "z.guid()".to_string(),
            vec![plain(format!(
                "regex(/^[0-9a-fA-F]{{8}}-[0-9a-fA-F]{{4}}-{}/)",
                n
            ))],
        ))
    };
    let base = match fmt {
        "email" => "z.email()",
        "uuid" => "z.guid()",
        f if uuid_version(f).is_some() => return uuid_v(uuid_version(f).unwrap_or_default()),
        // `z.url()` accepts any scheme; vld wants http(s).
        "uri" | "url" | "url-strict" => {
            return Some((
                "z.url()".to_string(),
                vec![plain("regex(/^https?:\\/\\/\\S+$/)")],
            ));
        }
        "ipv4" => "z.ipv4()",
        "ipv6" => "z.ipv6()",
        "date" => "z.iso.date()",
        // `date-time` stays a `z.string()` chain: `z.iso.datetime()` rejects
        // vld's lowercase `t` / `z` and takes `HH:MM` without seconds.
        // vld's `HH:MM[:SS[.1-9 digits]]`; `z.iso.time()` takes any digits.
        "time" => {
            return Some((
                "z.iso.time()".to_string(),
                vec![plain(format!("regex(/^{}$/)", TIME_RE))],
            ));
        }
        _ => return None,
    };
    Some((base.to_string(), vec![]))
}

/// Translate a Rust (`regex`/`regex-lite`) pattern into `new RegExp(source, flags)`
/// arguments.
///
/// Leading inline flags `(?i)`, `(?m)`, `(?s)` become RegExp flags, `\A` / `\z`
/// become `^` / `$` and `(?P<name>…)` becomes `(?<name>…)`. Constructs JS has no
/// equivalent for (mid-pattern / scoped flags, nested classes and class set
/// operations, `\p{…}`, `\<`, `\b{start}`, `\x{…}`, a leading `]` in a class, …)
/// return `None`.
fn js_regex(p: &str) -> Option<(String, String)> {
    let mut flags = String::new();
    let mut rest = p;
    while let Some(r) = rest.strip_prefix("(?") {
        let Some(end) = r.find(')') else { break };
        let f = &r[..end];
        if f.is_empty() || !f.chars().all(|c| matches!(c, 'i' | 'm' | 's')) {
            break;
        }
        for c in f.chars() {
            if !flags.contains(c) {
                flags.push(c);
            }
        }
        rest = &r[end + 1..];
    }

    let mut out = String::with_capacity(rest.len());
    let mut chars = rest.chars().peekable();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let n = chars.next()?;
                match n {
                    'A' if !in_class => out.push('^'),
                    'z' if !in_class => out.push('$'),
                    'b' | 'x' | 'u' if chars.peek() == Some(&'{') => return None,
                    'd' | 'D' | 'w' | 'W' | 's' | 'S' | 'b' | 'B' | 'n' | 't' | 'r' | 'f' | 'v'
                    | 'x' | 'u' => {
                        out.push('\\');
                        out.push(n);
                    }
                    n if n.is_ascii_alphanumeric() || n == '<' || n == '>' => return None,
                    n => {
                        out.push('\\');
                        out.push(n);
                    }
                }
            }
            '[' if in_class => return None,
            '[' => {
                in_class = true;
                out.push('[');
                if chars.peek() == Some(&'^') {
                    out.push(chars.next()?);
                }
                // Rust reads a leading `]` as a literal; JS `[]` is an empty class.
                if chars.peek() == Some(&']') {
                    return None;
                }
            }
            ']' if in_class => {
                in_class = false;
                out.push(']');
            }
            '&' | '-' | '~' if in_class && chars.peek() == Some(&c) => return None,
            '(' if !in_class && chars.peek() == Some(&'?') => {
                chars.next();
                match chars.next()? {
                    ':' => out.push_str("(?:"),
                    'P' if chars.peek() == Some(&'<') => {
                        chars.next();
                        out.push_str("(?<");
                    }
                    '<' => out.push_str("(?<"),
                    _ => return None,
                }
            }
            c => out.push(c),
        }
    }
    (!in_class).then_some((out, flags))
}

/// `regex(new RegExp(…))` for a portable pattern, a note otherwise.
fn pattern_act(p: &str) -> Act {
    match js_regex(p) {
        Some((src, flags)) if flags.is_empty() => {
            plain(format!("regex(new RegExp({}))", js_str(&src)))
        }
        Some((src, flags)) => plain(format!(
            "regex(new RegExp({}, {}))",
            js_str(&src),
            js_str(&flags)
        )),
        None => Act::Note(format!(
            "pattern not portable to JS, not checked: {}",
            js_str(p)
        )),
    }
}

impl Target {
    /// Library namespace: `z` or `v`.
    fn ns(self) -> &'static str {
        match self {
            Zod | Zod4 => "z",
            Valibot => "v",
        }
    }

    /// A validation/metadata action call, e.g. `min(2)` (Zod) / `minLength(2)` (Valibot).
    fn act(self, zod: &str, valibot: &str, arg: impl std::fmt::Display) -> Act {
        match self {
            Zod | Zod4 => plain(format!("{}({})", zod, arg)),
            Valibot => plain(format!("{}({})", valibot, arg)),
        }
    }

    /// Attach actions to a base schema: method chain (Zod) or `v.pipe` (Valibot).
    /// Plain actions keep their order; checks go last, notes onto the base.
    fn pipe(self, mut base: String, acts: Vec<Act>) -> String {
        let mut actions = Vec::new();
        let mut checks = Vec::new();
        for a in acts {
            match a {
                Act::Plain(s) => actions.push(s),
                Act::Check(f, msg) => checks.push(match self {
                    Zod => format!("refine({}, {})", f, js_str(&msg)),
                    Zod4 => format!("refine({}, {{ error: {} }})", f, js_str(&msg)),
                    Valibot => format!("check({}, {})", f, js_str(&msg)),
                }),
                Act::CheckAt(f, msg, path) => {
                    let path = Value::from(path);
                    checks.push(match self {
                        Zod => format!(
                            "refine({}, {{ message: {}, path: {} }})",
                            f,
                            js_str(&msg),
                            path
                        ),
                        Zod4 => format!(
                            "refine({}, {{ error: {}, path: {} }})",
                            f,
                            js_str(&msg),
                            path
                        ),
                        Valibot => format!("forward(v.check({}, {}), {})", f, js_str(&msg), path),
                    })
                }
                Act::Note(n) => {
                    base.push_str(&format!(" /* {} */", n.replace("*/", "*\\/")));
                }
            }
        }
        actions.extend(checks);
        if actions.is_empty() {
            return base;
        }
        match self {
            Zod | Zod4 => actions.iter().fold(base, |acc, a| format!("{}.{}", acc, a)),
            Valibot => {
                let actions: Vec<String> = actions.iter().map(|a| format!("v.{}", a)).collect();
                format!("v.pipe({}, {})", base, actions.join(", "))
            }
        }
    }

    fn nullable(self, e: String) -> String {
        match self {
            Zod | Zod4 => format!("{}.nullable()", e),
            Valibot => format!("v.nullable({})", e),
        }
    }

    fn optional(self, e: String) -> String {
        match self {
            Zod | Zod4 => format!("{}.optional()", e),
            Valibot => format!("v.optional({})", e),
        }
    }

    /// `default` value: JSON is valid JS expression syntax.
    ///
    /// Like vld, both `undefined` and `null` take the default (zod's
    /// `.default()` / valibot's `v.optional(x, d)` would reject `null`).
    fn with_default(self, e: String, default: &Value) -> String {
        match self {
            Zod | Zod4 => format!("{}.nullish().transform((v) => v ?? {})", e, default),
            Valibot => format!("v.nullish({}, {})", e, default),
        }
    }

    fn union(self, mut variants: Vec<String>) -> String {
        if variants.len() == 1 {
            return variants.remove(0);
        }
        format!("{}.union([{}])", self.ns(), variants.join(", "))
    }

    fn intersection(self, mut parts: Vec<String>) -> String {
        match (self, parts.len()) {
            (_, 0) => format!("{}.unknown()", self.ns()),
            (_, 1) => parts.remove(0),
            (Zod | Zod4, _) => parts[1..].iter().fold(parts[0].clone(), |acc, p| {
                format!("z.intersection({}, {})", acc, p)
            }),
            (Valibot, _) => format!("v.intersect([{}])", parts.join(", ")),
        }
    }

    fn literal(self, v: &Value) -> String {
        let ns = self.ns();
        match v {
            Value::Null => format!("{}.null()", ns),
            // JSON scalars are valid (escaped) JS literals.
            Value::String(_) | Value::Number(_) | Value::Bool(_) => {
                format!("{}.literal({})", ns, v)
            }
            _ => format!("{}.unknown()", ns),
        }
    }
}

/// JSON string literal — always a valid JS string literal.
fn js_str(s: &str) -> String {
    Value::String(s.to_string()).to_string()
}

/// Object key: bare if it is a plain JS identifier, quoted otherwise.
fn js_key(k: &str) -> String {
    let mut chars = k.chars();
    let ident = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if ident { k.to_string() } else { js_str(k) }
}

#[doc(hidden)]
pub fn __to_zod_from_value(schema: &Value) -> String {
    convert(Zod, schema)
}

#[doc(hidden)]
pub fn __to_valibot_from_value(schema: &Value) -> String {
    convert(Valibot, schema)
}

#[doc(hidden)]
pub fn __to_zod4_from_value(schema: &Value) -> String {
    convert(Zod4, schema)
}

#[doc(hidden)]
pub fn __to_ts_type_from_value(schema: &Value) -> String {
    ts_type(schema).0
}

/// Shared JSON Schema → Zod/Valibot walker.
///
/// `description` and `default` are handled here for every schema kind, so they
/// survive on unions, refs, enums, booleans etc.
fn convert(t: Target, schema: &Value) -> String {
    let (base, mut actions) = convert_core(t, schema);
    if let Some(desc) = schema.get("description").and_then(Value::as_str) {
        actions.push(t.act("describe", "description", js_str(desc)));
    }
    let e = t.pipe(base, actions);
    match schema.get("default") {
        Some(d) => t.with_default(e, d),
        None => e,
    }
}

/// Keywords that make a schema more than a bag of constraints.
const STRUCTURAL: &[&str] = &[
    "type",
    "$ref",
    "allOf",
    "anyOf",
    "oneOf",
    "not",
    "properties",
    "items",
    "prefixItems",
    "enum",
    "const",
];

/// Base expression plus the actions to attach to it (no description/default).
fn convert_core(t: Target, schema: &Value) -> (String, Vec<Act>) {
    let ns = t.ns();

    match schema {
        Value::Bool(true) => return (format!("{}.unknown()", ns), vec![]),
        Value::Bool(false) => return (format!("{}.never()", ns), vec![]),
        _ => {}
    }

    if let Some(name) = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(extract_ref_name)
    {
        return (format!("{}.lazy(() => {}Schema)", ns, name), vec![]);
    }

    // `{"not": {}}` / `{"not": true}`: nothing is valid (`vld::never()`).
    if matches!(schema.get("not"), Some(Value::Bool(true)))
        || schema
            .get("not")
            .and_then(Value::as_object)
            .is_some_and(|o| o.is_empty())
    {
        return (format!("{}.never()", ns), vec![]);
    }

    if let Some(all_of) = schema.get("allOf").and_then(Value::as_array) {
        let mut rest = schema.clone();
        if let Some(o) = rest.as_object_mut() {
            o.remove("allOf");
            o.remove("description");
            o.remove("default");
        }
        // A plain `{"allOf": [a, b]}` is an intersection.
        if !rest.as_object().is_some_and(|o| !o.is_empty()) {
            return (
                t.intersection(all_of.iter().map(|v| convert(t, v)).collect()),
                vec![],
            );
        }
        // Core puts extra patterns / formats / multipleOf into `allOf` next to
        // `type`: keep the typed base and add those as further checks.
        let (base, mut acts) = convert_core(t, &rest);
        let ty = rest.get("type").and_then(Value::as_str);
        let mut others = Vec::new();
        for part in all_of {
            let fragment = part
                .as_object()
                .is_some_and(|o| !STRUCTURAL.iter().any(|k| o.contains_key(*k)));
            match ty {
                Some(ty) if fragment => acts.extend(constraint_acts(t, ty, part, false)),
                _ => others.push(convert(t, part)),
            }
        }
        if others.is_empty() {
            return (base, acts);
        }
        others.insert(0, t.pipe(base, acts));
        return (t.intersection(others), vec![]);
    }

    // Core may emit unions/nullables as either `oneOf` or `anyOf`.
    for key in ["oneOf", "anyOf"] {
        if let Some(variants) = schema.get(key).and_then(Value::as_array) {
            let is_null = |v: &Value| v.get("type").and_then(Value::as_str) == Some("null");
            // Sibling keywords (`type`, `x-past`, … next to e.g. vld's
            // naive-datetime `anyOf`) apply to every branch.
            let mut siblings = schema.as_object().cloned().unwrap_or_default();
            for k in [key, "description", "default", "title", "discriminator"] {
                siblings.remove(k);
            }
            let options: Vec<Value> = variants
                .iter()
                .filter(|v| !is_null(v))
                .map(|v| match v.as_object() {
                    Some(o) if !siblings.is_empty() => {
                        let mut m = siblings.clone();
                        m.extend(o.clone());
                        Value::Object(m)
                    }
                    _ => v.clone(),
                })
                .collect();
            let declared = schema
                .pointer("/discriminator/propertyName")
                .and_then(Value::as_str);
            let tag = discriminator(t, declared, &options);
            let rest = options.iter().map(|v| convert(t, v)).collect();
            let has_null = variants.iter().any(is_null);
            return (union_nullable(t, rest, has_null, tag.as_deref()), vec![]);
        }
    }

    if let Some(c) = schema.get("const") {
        return (t.literal(c), vec![]);
    }

    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        return (
            t.union(values.iter().map(|v| t.literal(v)).collect()),
            vec![],
        );
    }

    match schema.get("type") {
        Some(Value::String(ty)) => convert_typed(t, ty, schema),
        // `type: ["string", "null"]` → nullable string, `["string", "integer"]` → union
        Some(Value::Array(types)) => {
            let mut has_null = false;
            let mut rest = Vec::new();
            for ty in types.iter().filter_map(Value::as_str) {
                if ty == "null" {
                    has_null = true;
                } else {
                    let (base, actions) = convert_typed(t, ty, schema);
                    rest.push(t.pipe(base, actions));
                }
            }
            (union_nullable(t, rest, has_null, None), vec![])
        }
        _ => (format!("{}.unknown()", ns), vec![]),
    }
}

/// `tag`: a discriminated union (see [`discriminator`]).
fn union_nullable(t: Target, variants: Vec<String>, nullable: bool, tag: Option<&str>) -> String {
    if variants.is_empty() {
        return format!("{}.{}()", t.ns(), if nullable { "null" } else { "never" });
    }
    let e = match tag {
        Some(tag) if variants.len() > 1 => match t {
            Zod | Zod4 => format!(
                "z.discriminatedUnion({}, [{}])",
                js_str(tag),
                variants.join(", ")
            ),
            Valibot => format!("v.variant({}, [{}])", js_str(tag), variants.join(", ")),
        },
        _ => t.union(variants),
    };
    if nullable { t.nullable(e) } else { e }
}

/// The tag of a union `z.discriminatedUnion` / `v.variant` can express: every
/// option is a plain object (no pipe, refinement or default around it) whose
/// required property `tag` is a distinct string literal. `declared` is
/// `discriminator.propertyName`; without one (vld's `discriminated_union`
/// emits a bare `anyOf`), the first fitting required key of the first option.
fn discriminator(t: Target, declared: Option<&str>, options: &[Value]) -> Option<String> {
    const NOT_PLAIN: &[&str] = &[
        "default",
        "minProperties",
        "maxProperties",
        "allOf",
        "anyOf",
        "oneOf",
        "not",
        "$ref",
        "enum",
        "const",
    ];
    let plain_object = |o: &Value| {
        o.get("type").and_then(Value::as_str) == Some("object")
            && o.get("properties").is_some_and(Value::is_object)
            && !NOT_PLAIN.iter().any(|k| o.get(*k).is_some())
            // Valibot: a `description` becomes a `v.pipe`, which `v.variant` rejects.
            && (t != Valibot || o.get("description").is_none())
    };
    let tag_value = |o: &Value, k: &str| -> Option<String> {
        if !o.get("required")?.as_array()?.iter().any(|r| r == k) {
            return None;
        }
        let p = o.get("properties")?.get(k)?;
        if p.get("default").is_some() {
            return None;
        }
        match (
            p.get("const"),
            p.get("enum").and_then(Value::as_array).map(Vec::as_slice),
        ) {
            (Some(c), _) => c.as_str(),
            (None, Some([one])) => one.as_str(),
            _ => None,
        }
        .map(str::to_string)
    };
    let fits = |k: &str| {
        let mut seen = std::collections::HashSet::new();
        options
            .iter()
            .all(|o| plain_object(o) && tag_value(o, k).is_some_and(|v| seen.insert(v)))
    };
    match declared {
        Some(k) => fits(k).then(|| k.to_string()),
        None => options
            .first()?
            .get("required")?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .find(|k| fits(k))
            .map(str::to_string),
    }
}

fn convert_typed(t: Target, ty: &str, schema: &Value) -> (String, Vec<Act>) {
    let ns = t.ns();
    let mut acts = Vec::new();
    let zod4_fmt = match (t, ty) {
        (Zod4, "string") => schema
            .get("format")
            .and_then(Value::as_str)
            .and_then(zod4_format),
        _ => None,
    };
    let format_in_base = zod4_fmt.is_some();
    let base = match ty {
        "string" => match zod4_fmt {
            Some((base, extra)) => {
                acts.extend(extra);
                base
            }
            None => format!("{}.string()", ns),
        },
        "number" => format!("{}.number()", ns),
        "integer" if t == Zod4 => "z.int()".to_string(),
        "integer" => {
            acts.push(t.act("int", "integer", ""));
            format!("{}.number()", ns)
        }
        "boolean" => format!("{}.boolean()", ns),
        "null" => format!("{}.null()", ns),
        "array" => match schema.get("prefixItems").and_then(Value::as_array) {
            Some(prefix) => convert_tuple(t, prefix, schema.get("items")),
            None => {
                let items = schema
                    .get("items")
                    .map(|i| convert(t, i))
                    .unwrap_or_else(|| format!("{}.unknown()", ns));
                format!("{}.array({})", ns, items)
            }
        },
        "object" => convert_object(t, schema),
        _ => return (format!("{}.unknown()", ns), acts),
    };
    acts.extend(constraint_acts(t, ty, schema, format_in_base));
    (base, acts)
}

/// `z.tuple([...])` / `v.strictTuple([...])`, with a rest schema unless
/// `items: false`.
fn convert_tuple(t: Target, prefix: &[Value], items: Option<&Value>) -> String {
    let parts = prefix
        .iter()
        .map(|p| convert(t, p))
        .collect::<Vec<_>>()
        .join(", ");
    let rest = match items {
        Some(Value::Bool(false)) => None,
        Some(i @ Value::Object(_)) => Some(convert(t, i)),
        _ => Some(format!("{}.unknown()", t.ns())),
    };
    match (t, rest) {
        (Zod, None) => format!("z.tuple([{}])", parts),
        (Zod, Some(r)) => format!("z.tuple([{}]).rest({})", parts, r),
        (Zod4, None) => format!("z.tuple([{}])", parts),
        (Zod4, Some(r)) => format!("z.tuple([{}], {})", parts, r),
        (Valibot, None) => format!("v.strictTuple([{}])", parts),
        (Valibot, Some(r)) => format!("v.tupleWithRest([{}], {})", parts, r),
    }
}

/// JS predicate "`x` equals the JSON value `c`" (deep for arrays/objects).
fn js_eq(c: &Value) -> String {
    match c {
        Value::Object(_) | Value::Array(_) => {
            format!("JSON.stringify(x) === {}", js_str(&c.to_string()))
        }
        _ => format!("x === {}", c),
    }
}

/// Distinct-item count of array `a` (JSON identity).
const DISTINCT: &str = "new Set(a.map((x) => JSON.stringify(x))).size";

/// Checks for vld's `x-password` rules.
fn password_acts(rules: &serde_json::Map<String, Value>) -> Vec<Act> {
    let flag = |k: &str| rules.get(k).and_then(Value::as_bool) == Some(true);
    let mut acts = Vec::new();
    for (key, re, msg) in [
        (
            "lowercase",
            "/\\p{Lowercase}/u",
            "Must contain a lowercase letter",
        ),
        (
            "uppercase",
            "/\\p{Uppercase}/u",
            "Must contain an uppercase letter",
        ),
        ("digit", "/[0-9]/", "Must contain a digit"),
        (
            "symbol",
            "/[^\\p{Alphabetic}\\p{N}\\s]/u",
            "Must contain a symbol",
        ),
        ("letter", "/\\p{Alphabetic}/u", "Must contain a letter"),
    ] {
        if flag(key) {
            acts.push(check(&format!("(s) => {re}.test(s)"), msg));
        }
    }
    if let Some(n) = rules.get("maxRepeat").and_then(Value::as_u64) {
        acts.push(check(
            &format!("(s) => !/(.)\\1{{{n}}}/su.test(s)"),
            &format!("Must not repeat a character more than {n} times in a row"),
        ));
    }
    if let Some(n) = rules.get("minScore").and_then(Value::as_u64) {
        acts.push(Act::Note(format!(
            "password strength (zxcvbn score >= {n}) not checked"
        )));
    }
    acts
}

/// Constraint keywords of a `ty`-typed schema (or an `allOf` fragment of one).
///
/// `format_in_base`: the base already is the Zod 4 format schema.
fn constraint_acts(t: Target, ty: &str, schema: &Value, format_in_base: bool) -> Vec<Act> {
    let u64_of = |k: &str| schema.get(k).and_then(Value::as_u64);
    let mut acts = Vec::new();
    match ty {
        "string" => {
            if let Some(n) = u64_of("minLength") {
                acts.push(t.act("min", "minLength", n));
            }
            if let Some(n) = u64_of("maxLength") {
                acts.push(t.act("max", "maxLength", n));
            }
            if let Some(fmt) = schema.get("format").and_then(Value::as_str)
                && !format_in_base
            {
                acts.extend(format_acts(t, fmt));
            }
            if let Some(p) = schema.get("pattern").and_then(Value::as_str) {
                acts.push(pattern_act(p));
            }
            let fmt = schema.get("format").and_then(Value::as_str);
            for (key, op) in [("formatMinimum", ">="), ("formatMaximum", "<=")] {
                if let Some(b) = schema.get(key).and_then(Value::as_str) {
                    acts.push(match fmt {
                        // Offsets make lexical order wrong for date-times.
                        Some("date-time") => check(
                            &format!("(s) => Date.parse(s) {} Date.parse({})", op, js_str(b)),
                            &format!("Must be {} {}", op, b),
                        ),
                        _ => check(
                            &format!("(s) => s {} {}", op, js_str(b)),
                            &format!("Must be {} {}", op, b),
                        ),
                    });
                }
            }
            if let Some(Value::Object(rules)) = schema.get("x-password") {
                acts.extend(password_acts(rules));
            }
            if let Some(f) = schema.get("x-dateFormat").and_then(Value::as_str) {
                acts.push(Act::Note(format!(
                    "date format {f}: shape only, calendar not checked"
                )));
            }
            for (key, op, word) in [("x-past", "<", "past"), ("x-future", ">", "future")] {
                if schema.get(key).and_then(Value::as_bool) == Some(true) {
                    acts.push(check(
                        &format!("(s) => Date.parse(s) {} Date.now()", op),
                        &format!("Must be in the {}", word),
                    ));
                }
            }
            // `YYYY-MM-DD` compares lexically; today is the UTC date, as in vld.
            for (key, op, word) in [
                ("x-todayOrAfter", ">=", "today or later"),
                ("x-todayOrBefore", "<=", "today or earlier"),
            ] {
                if schema.get(key).and_then(Value::as_bool) == Some(true) {
                    acts.push(check(
                        &format!("(s) => s {} new Date().toISOString().slice(0, 10)", op),
                        &format!("Must be {}", word),
                    ));
                }
            }
        }
        "number" | "integer" => {
            for (key, zod, valibot) in [
                ("minimum", "min", "minValue"),
                ("maximum", "max", "maxValue"),
                ("exclusiveMinimum", "gt", "gtValue"),
                ("exclusiveMaximum", "lt", "ltValue"),
                ("multipleOf", "multipleOf", "multipleOf"),
            ] {
                if let Some(n) = schema.get(key).and_then(Value::as_f64) {
                    acts.push(t.act(zod, valibot, format_number(n)));
                }
            }
            if let Some(d) = u64_of("x-minDigits") {
                acts.push(check(
                    &format!("(n) => Math.abs(Math.trunc(n)).toString().length >= {}", d),
                    &format!("Must have at least {} digits", d),
                ));
            }
        }
        "array" => {
            // A tuple's length is fixed by its items; Zod tuples have no `.min()`.
            if schema.get("prefixItems").is_none() {
                // Valibot: `minLength`/`maxLength` apply to arrays (`minSize` is for Set/Map/Blob).
                match (u64_of("minItems"), u64_of("maxItems")) {
                    (Some(min), Some(max)) if min == max => {
                        acts.push(t.act("length", "length", min));
                    }
                    (min, max) => {
                        if let Some(n) = min {
                            acts.push(t.act("min", "minLength", n));
                        }
                        if let Some(n) = max {
                            acts.push(t.act("max", "maxLength", n));
                        }
                    }
                }
            }
            if schema.get("uniqueItems").and_then(Value::as_bool) == Some(true) {
                acts.push(check(
                    &format!("(a) => {} === a.length", DISTINCT),
                    "Items must be unique",
                ));
            }
            if let Some(n) = u64_of("x-minUniqueItems") {
                acts.push(check(
                    &format!("(a) => {} >= {}", DISTINCT, n),
                    &format!("At least {} unique items", n),
                ));
            }
            if let Some(n) = u64_of("x-maxUniqueItems") {
                acts.push(check(
                    &format!("(a) => {} <= {}", DISTINCT, n),
                    &format!("At most {} unique items", n),
                ));
            }
            if let Some(c) = schema.get("contains").and_then(|c| c.get("const")) {
                let min = u64_of("minContains").unwrap_or(1);
                let count = format!("a.filter((x) => {}).length", js_eq(c));
                let mut cond = format!("{} >= {}", count, min);
                if let Some(max) = u64_of("maxContains") {
                    cond = format!("(n => n >= {} && n <= {})({})", min, max, count);
                }
                acts.push(check(
                    &format!("(a) => {}", cond),
                    &format!("Must contain {}", c),
                ));
            }
        }
        "object" => {
            // A record's `required_keys` (an object with properties checks them in its shape).
            if schema.get("properties").is_none()
                && let Some(keys) = schema.get("required").and_then(Value::as_array)
                && !keys.is_empty()
            {
                acts.push(check(
                    &format!("(o) => {}.every((k) => k in o)", Value::Array(keys.clone())),
                    &format!("Must have the keys {}", Value::Array(keys.clone())),
                ));
            }
            if let Some(rules) = schema.get("x-rules") {
                acts.extend(rules::rule_acts(rules));
            }
            for (key, op, valibot) in [
                ("minProperties", ">=", "minEntries"),
                ("maxProperties", "<=", "maxEntries"),
            ] {
                if let Some(n) = u64_of(key) {
                    acts.push(match t {
                        Zod | Zod4 => check(
                            &format!("(o) => Object.keys(o).length {} {}", op, n),
                            &format!("Must have {} {} keys", op, n),
                        ),
                        Valibot => plain(format!("{}({})", valibot, n)),
                    });
                }
            }
        }
        _ => {}
    }
    if let Some(not) = schema.get("not") {
        acts.extend(not_act(not));
    }
    acts
}

/// JS predicate on `x` for a value-only schema (vld's `not` content:
/// `enum`, `const`, `pattern`, `anyOf` of those); `None` for anything else.
fn js_value_match(schema: &Value) -> Option<String> {
    let o = schema.as_object()?;
    let mut parts = Vec::new();
    for (k, v) in o {
        parts.push(match (k.as_str(), v) {
            ("enum", Value::Array(e)) => format!(
                "{}.some((c) => JSON.stringify(c) === JSON.stringify(x))",
                Value::Array(e.clone())
            ),
            ("const", c) => js_eq(c),
            ("pattern", Value::String(p)) => {
                let (src, flags) = js_regex(p)?;
                format!(
                    "typeof x === \"string\" && new RegExp({}, {}).test(x)",
                    js_str(&src),
                    js_str(&flags)
                )
            }
            ("anyOf", Value::Array(a)) => {
                let alts: Option<Vec<String>> = a.iter().map(js_value_match).collect();
                format!("({})", alts?.join(" || "))
            }
            // `doesnt_contain`: an item matching the inner value-only schema.
            ("contains", inner) => {
                format!(
                    "Array.isArray(x) && x.some((x) => {})",
                    js_value_match(inner)?
                )
            }
            _ => return None,
        });
    }
    (!parts.is_empty()).then(|| parts.join(" && "))
}

/// A negated check for `not` (a note when it is not value-only / portable).
fn not_act(not: &Value) -> Option<Act> {
    if matches!(not, Value::Bool(true)) || not.as_object().is_some_and(|o| o.is_empty()) {
        return None;
    }
    Some(match js_value_match(not) {
        Some(m) => check(&format!("(x) => !({m})"), &format!("Must not match {not}")),
        None => Act::Note(format!("not {not}: not checked")),
    })
}

fn convert_object(t: Target, schema: &Value) -> String {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let additional = schema.get("additionalProperties");

    let props = match schema.get("properties").and_then(Value::as_object) {
        Some(p) => p,
        // Record-like / free-form object.
        None => {
            let names = schema.get("propertyNames");
            if names.is_some() || matches!(additional, Some(Value::Object(_))) {
                // `propertyNames` validates the keys (it is a string schema).
                let key = match names {
                    Some(n @ Value::Object(o)) if !o.contains_key("type") => {
                        let mut n = n.clone();
                        n["type"] = Value::from("string");
                        convert(t, &n)
                    }
                    Some(n) => convert(t, n),
                    None => format!("{}.string()", t.ns()),
                };
                let value = match additional {
                    Some(a @ Value::Object(_)) => convert(t, a),
                    _ => format!("{}.unknown()", t.ns()),
                };
                // Zod 4's `z.record` with an enum key demands every key.
                let record = match (t, names) {
                    (Zod4, Some(n)) if n.get("enum").is_some() => "partialRecord",
                    _ => "record",
                };
                return format!("{}.{}({}, {})", t.ns(), record, key, value);
            }
            return match (t, additional) {
                (Zod, Some(Value::Bool(false))) => "z.object({}).strict()".to_string(),
                (Valibot, Some(Value::Bool(false))) => "v.strictObject({})".to_string(),
                (Zod, _) => "z.object({}).passthrough()".to_string(),
                (Zod4, Some(Value::Bool(false))) => "z.strictObject({})".to_string(),
                (Zod4, _) => "z.looseObject({})".to_string(),
                (Valibot, _) => "v.objectWithRest({}, v.unknown())".to_string(),
            };
        }
    };

    // serde_json's map sorts its keys (unless `preserve_order` is on), but
    // `required` lists fields in declaration order: required fields fill the
    // required fields' slots in that order (a no-op on an ordered map).
    let mut declared = required.iter().filter(|k| props.contains_key(**k));
    let keys: Vec<&str> = props
        .keys()
        .map(|k| match required.contains(&k.as_str()) {
            true => declared.next().copied().unwrap_or(k),
            false => k,
        })
        .collect();
    let fields: Vec<String> = keys
        .into_iter()
        .map(|key| {
            let prop = &props[key];
            let mut e = convert(t, prop);
            // A default already makes the field optional on input.
            if !required.contains(&key) && prop.get("default").is_none() {
                e = t.optional(e);
            }
            format!("  {}: {}", js_key(key), e)
        })
        .collect();
    let entries = if fields.is_empty() {
        "{}".to_string()
    } else {
        format!("{{\n{}\n}}", fields.join(",\n"))
    };

    // Unknown keys: `false` → reject, schema → validate as catch-all,
    // otherwise strip (default behaviour of both `z.object` and `v.object`).
    match (t, additional) {
        (Zod, Some(Value::Bool(false))) => format!("z.object({}).strict()", entries),
        (Zod, Some(a @ Value::Object(_))) => {
            format!("z.object({}).catchall({})", entries, convert(t, a))
        }
        (Zod, _) => format!("z.object({})", entries),
        (Zod4, Some(Value::Bool(false))) => format!("z.strictObject({})", entries),
        (Zod4, Some(a @ Value::Object(_))) => {
            format!("z.object({}).catchall({})", entries, convert(t, a))
        }
        (Zod4, _) => format!("z.object({})", entries),
        (Valibot, Some(Value::Bool(false))) => format!("v.strictObject({})", entries),
        (Valibot, Some(a @ Value::Object(_))) => {
            format!("v.objectWithRest({}, {})", entries, convert(t, a))
        }
        (Valibot, _) => format!("v.object({})", entries),
    }
}

/// Precedence of a TypeScript type expression: what it needs parens for.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Prec {
    /// `A | B`.
    Union,
    /// `A & B`.
    Inter,
    /// Anything else.
    Atom,
}

/// `e`, parenthesized when it binds looser than `min`.
fn ts_wrap((e, p): (String, Prec), min: Prec) -> String {
    if p < min { format!("({})", e) } else { e }
}

/// `A | B` (deduplicated).
fn ts_union(parts: Vec<(String, Prec)>) -> (String, Prec) {
    let mut out: Vec<(String, Prec)> = Vec::new();
    for p in parts {
        if !out.iter().any(|o| o.0 == p.0) {
            out.push(p);
        }
    }
    match out.len() {
        0 => ts_atom("never"),
        1 => out.remove(0),
        _ => (
            out.into_iter()
                .map(|p| ts_wrap(p, Prec::Union))
                .collect::<Vec<_>>()
                .join(" | "),
            Prec::Union,
        ),
    }
}

/// `A & B`.
fn ts_inter(mut parts: Vec<(String, Prec)>) -> (String, Prec) {
    match parts.len() {
        0 => ("unknown".to_string(), Prec::Atom),
        1 => parts.remove(0),
        _ => (
            parts
                .into_iter()
                .map(|p| ts_wrap(p, Prec::Inter))
                .collect::<Vec<_>>()
                .join(" & "),
            Prec::Inter,
        ),
    }
}

fn ts_atom(s: impl Into<String>) -> (String, Prec) {
    (s.into(), Prec::Atom)
}

/// JSON Schema → TypeScript type expression.
fn ts_type(schema: &Value) -> (String, Prec) {
    match schema {
        Value::Bool(true) => return ts_atom("unknown"),
        Value::Bool(false) => return ts_atom("never"),
        _ => {}
    }
    if let Some(name) = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(extract_ref_name)
    {
        return ts_atom(name);
    }
    if matches!(schema.get("not"), Some(Value::Bool(true)))
        || schema
            .get("not")
            .and_then(Value::as_object)
            .is_some_and(|o| o.is_empty())
    {
        return ts_atom("never");
    }
    if let Some(all_of) = schema.get("allOf").and_then(Value::as_array) {
        let mut rest = schema.clone();
        if let Some(o) = rest.as_object_mut() {
            o.remove("allOf");
        }
        let mut parts = Vec::new();
        // `type` next to `allOf` (vld's extra patterns / formats): the typed
        // base, plus whatever parts are real schemas.
        if rest.get("type").is_some() {
            parts.push(ts_type(&rest));
        }
        for part in all_of {
            let fragment = part
                .as_object()
                .is_some_and(|o| !STRUCTURAL.iter().any(|k| o.contains_key(*k)));
            if !fragment {
                parts.push(ts_type(part));
            }
        }
        return ts_inter(parts);
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(variants) = schema.get(key).and_then(Value::as_array) {
            // A `type` sibling applies to every branch (see `convert_core`).
            let ty = schema.get("type");
            let parts = variants
                .iter()
                .map(|v| match (ty, v.as_object()) {
                    (Some(ty), Some(o)) if !o.contains_key("type") && !o.contains_key("$ref") => {
                        let mut v = v.clone();
                        v["type"] = ty.clone();
                        ts_type(&v)
                    }
                    _ => ts_type(v),
                })
                .collect();
            return ts_union(parts);
        }
    }
    if let Some(c) = schema.get("const") {
        return ts_literal(c);
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        return ts_union(values.iter().map(ts_literal).collect());
    }
    match schema.get("type") {
        Some(Value::String(ty)) => ts_typed(ty, schema),
        Some(Value::Array(types)) => ts_union(
            types
                .iter()
                .filter_map(Value::as_str)
                .map(|ty| ts_typed(ty, schema))
                .collect(),
        ),
        _ => ts_atom("unknown"),
    }
}

/// A JSON scalar as a TS literal type (JSON scalars are valid TS literals).
fn ts_literal(v: &Value) -> (String, Prec) {
    match v {
        Value::Null | Value::String(_) | Value::Number(_) | Value::Bool(_) => {
            ts_atom(v.to_string())
        }
        _ => ts_atom("unknown"),
    }
}

fn ts_typed(ty: &str, schema: &Value) -> (String, Prec) {
    match ty {
        "string" => ts_atom("string"),
        "number" | "integer" => ts_atom("number"),
        "boolean" => ts_atom("boolean"),
        "null" => ts_atom("null"),
        "array" => match schema.get("prefixItems").and_then(Value::as_array) {
            Some(prefix) => {
                let mut parts: Vec<String> = prefix.iter().map(|p| ts_type(p).0).collect();
                match schema.get("items") {
                    Some(Value::Bool(false)) => {}
                    Some(i @ Value::Object(_)) => {
                        parts.push(format!("...{}[]", ts_wrap(ts_type(i), Prec::Atom)))
                    }
                    _ => parts.push("...unknown[]".to_string()),
                }
                ts_atom(format!("[{}]", parts.join(", ")))
            }
            None => {
                let items = schema
                    .get("items")
                    .map_or_else(|| ts_atom("unknown"), ts_type);
                ts_atom(format!("{}[]", ts_wrap(items, Prec::Atom)))
            }
        },
        "object" => ts_object(schema),
        _ => ts_atom("unknown"),
    }
}

/// `{ key: T; opt?: T }`, `Record<string, T>` or both intersected.
fn ts_object(schema: &Value) -> (String, Prec) {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let record = match schema.get("additionalProperties") {
        Some(Value::Bool(false)) => None,
        Some(a @ Value::Object(_)) => Some(ts_type(a).0),
        _ => Some("unknown".to_string()),
    };
    let props = schema.get("properties").and_then(Value::as_object);
    let Some(props) = props.filter(|p| !p.is_empty()) else {
        return match record {
            Some(v) => ts_atom(format!("Record<string, {}>", v)),
            None => ts_atom("Record<string, never>"),
        };
    };
    // Same field order as `convert_object`.
    let mut declared = required.iter().filter(|k| props.contains_key(**k));
    let fields: Vec<String> = props
        .keys()
        .map(|k| match required.contains(&k.as_str()) {
            true => declared.next().copied().unwrap_or(k),
            false => k,
        })
        .map(|key| {
            let opt = if required.contains(&key) { "" } else { "?" };
            let ty = ts_type(&props[key]).0.replace('\n', "\n  ");
            format!("  {}{}: {};", js_key(key), opt, ty)
        })
        .collect();
    let obj = format!("{{\n{}\n}}", fields.join("\n"));
    match record {
        // An index signature must cover every property type, so a typed
        // catch-all is a separate `Record` intersected with the fields.
        Some(v)
            if schema
                .get("additionalProperties")
                .is_some_and(Value::is_object) =>
        {
            ts_inter(vec![
                ts_atom(obj),
                ts_atom(format!("Record<string, {}>", v)),
            ])
        }
        _ => ts_atom(obj),
    }
}

fn format_number(n: f64) -> String {
    if n == n.floor() && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{}", n)
    }
}

fn extract_ref_name(ref_path: &str) -> Option<&str> {
    ref_path
        .strip_prefix("#/components/schemas/")
        .or_else(|| ref_path.strip_prefix("#/$defs/"))
        .or_else(|| ref_path.strip_prefix("#/definitions/"))
}

fn collect_ref_paths(schema: &Value) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    collect_ref_paths_rec(schema, &mut out);
    out.into_iter().collect()
}

fn collect_ref_paths_rec(value: &Value, out: &mut std::collections::BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(ref_path)) = map.get("$ref") {
                out.insert(ref_path.clone());
            }
            for v in map.values() {
                collect_ref_paths_rec(v, out);
            }
        }
        Value::Array(items) => {
            for v in items {
                collect_ref_paths_rec(v, out);
            }
        }
        _ => {}
    }
}

//! Laravel-style cross-field rules ([`ObjectRules`]): conditional presence
//! (`required_if`, `prohibited_unless`, `present_with`, …) and comparisons
//! with another field (`same`, `confirmed`, `gt`, `after`, …).
//!
//! Rules read the **raw input object** (key presence matters) and report at
//! the target field's path, without the received value.

use std::cmp::Ordering;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::error::{CompareOp, Condition, IssueCode, PathSegment, ValidationIssue, VldError};
use crate::primitives::iso;

/// How [`ObjectRules::check`] reads the object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Raw input: a `null` value is a present key.
    Parse,
    /// A serialized Rust value (`validate()`): serde writes `None` as `null`,
    /// so `null` counts as absent.
    Serialized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Presence {
    Required,
    Prohibited,
    Present,
    Missing,
    Accepted,
    Declined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    Presence(Presence),
    Filled,
    Prohibits,
    Compare(CompareOp),
}

/// Which condition a presence rule carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    Always,
    If,
    Unless,
    With,
    WithAll,
    Without,
    WithoutAll,
    IfAccepted,
    IfDeclined,
}

/// The arguments a rule takes besides its target field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// `(field)`
    Target,
    /// `(field, other)`
    Other,
    /// `(field, other, values)`
    Values,
    /// `(field, fields)`
    Fields,
    /// `(field)`, other = `<field>_confirmation`
    Confirmed,
}

/// One row of the rule table: the Laravel name and how the rule evaluates.
pub(crate) struct Spec {
    pub(crate) name: &'static str,
    pub(crate) check: Check,
    pub(crate) when: When,
    shape: Shape,
}

#[derive(Clone)]
pub(crate) struct Rule {
    pub(crate) spec: &'static Spec,
    /// The target (dotted JSON path).
    pub(crate) field: String,
    /// The other field of `*_if` / `*_unless` / `*_if_accepted` / comparisons.
    pub(crate) other: String,
    /// The values of `*_if` / `*_unless`.
    pub(crate) values: Vec<Value>,
    /// The fields of `*_with*` / `*_without*` / `prohibits`.
    pub(crate) fields: Vec<String>,
    msg: Option<String>,
}

/// Laravel-style cross-field rules for an object, attached with
/// [`ZObject::rules`](crate::object::ZObject::rules). Created by
/// [`vld::object_rules()`](crate::object_rules).
///
/// Field references are JSON keys, dotted for nesting (`"shipping.country"`;
/// a non-object parent reads as absent; no `*` wildcards). Every rule has a
/// `_msg` twin taking a custom message; [`with_messages`](Self::with_messages)
/// overrides messages by rule name.
///
/// Semantics (Laravel's):
///
/// - **empty**: absent, `null`, a string that is blank after trimming, `[]`
///   or `{}`.
/// - `*_if` / `*_unless` **values** match loosely, the same in both
///   directions: JSON equality (`1 == 1.0`); a boolean on either side
///   matches its words (`true`: `"true"`, `"on"`, `"1"`, `1`; `false`:
///   `"false"`, `"off"`, `"0"`, `0`); numbers and numeric text match by
///   value, as PHP's `==` (`"7.5"` matches `"7.50"`, `"1e3"` matches
///   `1000`), other text exactly; `null` matches absent and `null`.
/// - **numeric text** is PHP's `is_numeric`: optional surrounding whitespace
///   and sign, digits with an optional fraction, an optional exponent
///   (`"10.50"`, `"007"`, `"1e3"`, `" 2 "`); `"0x1A"`, `"inf"` are not.
/// - **accepted**: `"yes"`, `"on"`, `"1"`, `1`, `true`, `"true"`;
///   **declined**: `"no"`, `"off"`, `"0"`, `0`, `false`, `"false"`.
/// - Presence rules (`required*`, `prohibited*`, `present*`, `missing*`,
///   `filled`, `prohibits`, `accepted_if`, `declined_if`) always run.
///   Comparisons (`same`, `different`, `confirmed`, `gt`…, `after`…) run only
///   when the target is non-empty and fail when the other field is absent or
///   not comparable.
/// - `present_with*` / `missing_with*` look at the other keys' presence
///   (`null` and `""` count as present); the other `*_with*` rules at
///   whether they are non-empty.
/// - `same` / `confirmed` / `different` compare as submitted text: numbers
///   by value, a number equals numeric text of its value (`12345678` and
///   `"12345678"`, as a form value coerced by
///   [`parse_coerced`](crate::schema::parse_coerced) next to one that was
///   not), other scalars by their text (`true` and `"true"`), arrays and
///   objects item by item.
/// - `gt` / `gte` / `lt` / `lte` compare numbers (JSON numbers or numeric
///   text); `after` / `before` / `date_equals` compare ISO dates and
///   date-times as moments (offset applied, no offset = UTC, a date = its
///   00:00 UTC) or two JSON numbers.
///
/// Rules run after the fields, and every issue is reported (a field that
/// failed its own schema can also fail a rule).
///
/// # Example
/// ```
/// use vld::prelude::*;
///
/// let signup = vld::object()
///     .field("country", vld::string())
///     .field_optional("vat_id", vld::string())
///     .field("password", vld::string().min(8))
///     .rules(
///         vld::object_rules()
///             .required_if("vat_id", "country", ["DE", "FR"])
///             .confirmed("password"),
///     );
///
/// let err = signup
///     .parse(r#"{"country": "DE", "password": "secret123", "password_confirmation": "x"}"#)
///     .unwrap_err();
/// let codes: Vec<_> = err.issues.iter().map(|i| (i.path_string(), i.code.key())).collect();
/// assert_eq!(codes, [(".vat_id".into(), "required"), (".password".into(), "field_compare")]);
/// assert_eq!(err.issues[0].message, "Required when `country` is DE, FR");
/// ```
#[derive(Clone, Default)]
pub struct ObjectRules {
    rules: Vec<Rule>,
    messages: crate::primitives::Messages,
}

macro_rules! object_rules {
    ($($shape:ident: [$($name:ident, $msg:ident, $check:expr, $when:ident, $doc:literal;)*])*) => {
        const SPECS: &[Spec] = &[$($(Spec {
            name: stringify!($name),
            check: $check,
            when: When::$when,
            shape: Shape::$shape,
        },)*)*];

        impl ObjectRules {
            $($(object_rules!(@method $shape $name $msg $doc);)*)*
        }
    };
    (@method Target $name:ident $msg:ident $doc:literal) => {
        #[doc = $doc]
        pub fn $name(self, field: impl Into<String>) -> Self {
            self.add(stringify!($name), field.into(), String::new(), Vec::new(), Vec::new(), None)
        }
        #[doc = concat!("[`", stringify!($name), "`](Self::", stringify!($name), ") with a custom message.")]
        pub fn $msg(self, field: impl Into<String>, msg: impl Into<String>) -> Self {
            self.add(stringify!($name), field.into(), String::new(), Vec::new(), Vec::new(), Some(msg.into()))
        }
    };
    (@method Confirmed $name:ident $msg:ident $doc:literal) => {
        #[doc = $doc]
        pub fn $name(self, field: impl Into<String>) -> Self {
            let field = field.into();
            let other = format!("{field}_confirmation");
            self.add(stringify!($name), field, other, Vec::new(), Vec::new(), None)
        }
        #[doc = concat!("[`", stringify!($name), "`](Self::", stringify!($name), ") with a custom message.")]
        pub fn $msg(self, field: impl Into<String>, msg: impl Into<String>) -> Self {
            let field = field.into();
            let other = format!("{field}_confirmation");
            self.add(stringify!($name), field, other, Vec::new(), Vec::new(), Some(msg.into()))
        }
    };
    (@method Other $name:ident $msg:ident $doc:literal) => {
        #[doc = $doc]
        pub fn $name(self, field: impl Into<String>, other: impl Into<String>) -> Self {
            self.add(stringify!($name), field.into(), other.into(), Vec::new(), Vec::new(), None)
        }
        #[doc = concat!("[`", stringify!($name), "`](Self::", stringify!($name), ") with a custom message.")]
        pub fn $msg(
            self,
            field: impl Into<String>,
            other: impl Into<String>,
            msg: impl Into<String>,
        ) -> Self {
            self.add(stringify!($name), field.into(), other.into(), Vec::new(), Vec::new(), Some(msg.into()))
        }
    };
    (@method Values $name:ident $msg:ident $doc:literal) => {
        #[doc = $doc]
        pub fn $name<V: Into<Value>>(
            self,
            field: impl Into<String>,
            other: impl Into<String>,
            values: impl IntoIterator<Item = V>,
        ) -> Self {
            let values = values.into_iter().map(Into::into).collect();
            self.add(stringify!($name), field.into(), other.into(), values, Vec::new(), None)
        }
        #[doc = concat!("[`", stringify!($name), "`](Self::", stringify!($name), ") with a custom message.")]
        pub fn $msg<V: Into<Value>>(
            self,
            field: impl Into<String>,
            other: impl Into<String>,
            values: impl IntoIterator<Item = V>,
            msg: impl Into<String>,
        ) -> Self {
            let values = values.into_iter().map(Into::into).collect();
            self.add(stringify!($name), field.into(), other.into(), values, Vec::new(), Some(msg.into()))
        }
    };
    (@method Fields $name:ident $msg:ident $doc:literal) => {
        #[doc = $doc]
        pub fn $name<S: Into<String>>(
            self,
            field: impl Into<String>,
            fields: impl IntoIterator<Item = S>,
        ) -> Self {
            let fields = fields.into_iter().map(Into::into).collect();
            self.add(stringify!($name), field.into(), String::new(), Vec::new(), fields, None)
        }
        #[doc = concat!("[`", stringify!($name), "`](Self::", stringify!($name), ") with a custom message.")]
        pub fn $msg<S: Into<String>>(
            self,
            field: impl Into<String>,
            fields: impl IntoIterator<Item = S>,
            msg: impl Into<String>,
        ) -> Self {
            let fields = fields.into_iter().map(Into::into).collect();
            self.add(stringify!($name), field.into(), String::new(), Vec::new(), fields, Some(msg.into()))
        }
    };
}

use Check::{Compare as C, Presence as P};
use CompareOp as Op;
use Presence::{Accepted, Declined, Missing, Present, Prohibited, Required};

object_rules! {
    Target: [
        prohibited, prohibited_msg, P(Prohibited), Always,
            "`field` must be empty. Code `prohibited`.";
        present, present_msg, P(Present), Always,
            "The key `field` must exist (`null` is fine). Code `present`.";
        missing, missing_msg, P(Missing), Always,
            "The key `field` must not exist. Code `must_be_missing`.";
        filled, filled_msg, Check::Filled, Always,
            "When the key `field` exists, it must not be empty. Code `filled`.";
    ]
    Confirmed: [
        confirmed, confirmed_msg, C(Op::Confirmed), Always,
            "`field` must equal `<field>_confirmation` (`password` → `password_confirmation`). \
             Code `field_compare` (`op`: `confirmed`, `other`: the confirmation field).";
    ]
    Other: [
        required_if_accepted, required_if_accepted_msg, P(Required), IfAccepted,
            "`field` must not be empty when `other` is accepted. Code `required` (`if_accepted`).";
        required_if_declined, required_if_declined_msg, P(Required), IfDeclined,
            "`field` must not be empty when `other` is declined. Code `required` (`if_declined`).";
        prohibited_if_accepted, prohibited_if_accepted_msg, P(Prohibited), IfAccepted,
            "`field` must be empty when `other` is accepted. Code `prohibited` (`if_accepted`).";
        prohibited_if_declined, prohibited_if_declined_msg, P(Prohibited), IfDeclined,
            "`field` must be empty when `other` is declined. Code `prohibited` (`if_declined`).";
        same, same_msg, C(Op::Same), Always,
            "`field` must equal `other` (JSON equality). Code `field_compare` (`same`).";
        different, different_msg, C(Op::Different), Always,
            "`field` must differ from `other`, which must exist. Code `field_compare` (`different`).";
        gt, gt_msg, C(Op::Gt), Always,
            "`field` must be a number greater than `other`. Code `field_compare` (`gt`).";
        gte, gte_msg, C(Op::Gte), Always,
            "`field` must be a number greater than or equal to `other`. Code `field_compare` (`gte`).";
        lt, lt_msg, C(Op::Lt), Always,
            "`field` must be a number less than `other`. Code `field_compare` (`lt`).";
        lte, lte_msg, C(Op::Lte), Always,
            "`field` must be a number less than or equal to `other`. Code `field_compare` (`lte`).";
        after, after_msg, C(Op::After), Always,
            "`field` must be a date / moment after `other`. Code `field_compare` (`after`).";
        after_or_equal, after_or_equal_msg, C(Op::AfterOrEqual), Always,
            "`field` must be a date / moment on or after `other`. Code `field_compare` (`after_or_equal`).";
        before, before_msg, C(Op::Before), Always,
            "`field` must be a date / moment before `other`. Code `field_compare` (`before`).";
        before_or_equal, before_or_equal_msg, C(Op::BeforeOrEqual), Always,
            "`field` must be a date / moment on or before `other`. Code `field_compare` (`before_or_equal`).";
        date_equals, date_equals_msg, C(Op::DateEquals), Always,
            "`field` must be the same date / moment as `other`. Code `field_compare` (`date_equals`).";
    ]
    Values: [
        required_if, required_if_msg, P(Required), If,
            "`field` must not be empty when `other` matches one of `values`. Code `required` (`if`).";
        required_unless, required_unless_msg, P(Required), Unless,
            "`field` must not be empty unless `other` matches one of `values`. Code `required` (`unless`).";
        prohibited_if, prohibited_if_msg, P(Prohibited), If,
            "`field` must be empty when `other` matches one of `values`. Code `prohibited` (`if`).";
        prohibited_unless, prohibited_unless_msg, P(Prohibited), Unless,
            "`field` must be empty unless `other` matches one of `values`. Code `prohibited` (`unless`).";
        present_if, present_if_msg, P(Present), If,
            "The key `field` must exist when `other` matches one of `values`. Code `present` (`if`).";
        present_unless, present_unless_msg, P(Present), Unless,
            "The key `field` must exist unless `other` matches one of `values`. Code `present` (`unless`).";
        missing_if, missing_if_msg, P(Missing), If,
            "The key `field` must not exist when `other` matches one of `values`. Code `must_be_missing` (`if`).";
        missing_unless, missing_unless_msg, P(Missing), Unless,
            "The key `field` must not exist unless `other` matches one of `values`. Code `must_be_missing` (`unless`).";
        accepted_if, accepted_if_msg, P(Accepted), If,
            "`field` must be accepted when `other` matches one of `values`. Code `accepted` (`if`).";
        declined_if, declined_if_msg, P(Declined), If,
            "`field` must be declined when `other` matches one of `values`. Code `declined` (`if`).";
    ]
    Fields: [
        required_with, required_with_msg, P(Required), With,
            "`field` must not be empty when any of `fields` is non-empty. Code `required` (`with`).";
        required_with_all, required_with_all_msg, P(Required), WithAll,
            "`field` must not be empty when all of `fields` are non-empty. Code `required` (`with_all`).";
        required_without, required_without_msg, P(Required), Without,
            "`field` must not be empty when any of `fields` is empty. Code `required` (`without`).";
        required_without_all, required_without_all_msg, P(Required), WithoutAll,
            "`field` must not be empty when all of `fields` are empty. Code `required` (`without_all`).";
        present_with, present_with_msg, P(Present), With,
            "The key `field` must exist when any of `fields` is non-empty. Code `present` (`with`).";
        present_with_all, present_with_all_msg, P(Present), WithAll,
            "The key `field` must exist when all of `fields` are non-empty. Code `present` (`with_all`).";
        missing_with, missing_with_msg, P(Missing), With,
            "The key `field` must not exist when any of `fields` is non-empty. Code `must_be_missing` (`with`).";
        missing_with_all, missing_with_all_msg, P(Missing), WithAll,
            "The key `field` must not exist when all of `fields` are non-empty. Code `must_be_missing` (`with_all`).";
        prohibits, prohibits_msg, Check::Prohibits, Always,
            "When `field` is non-empty, all of `fields` must be empty. Code `prohibits` (at `field`).";
    ]
}

impl ObjectRules {
    /// Create an empty rule set (the same as [`vld::object_rules()`](crate::object_rules)).
    pub fn new() -> Self {
        Self::default()
    }

    fn add(
        mut self,
        name: &str,
        field: String,
        other: String,
        values: Vec<Value>,
        fields: Vec<String>,
        msg: Option<String>,
    ) -> Self {
        let spec = SPECS
            .iter()
            .find(|s| s.name == name)
            .expect("rule in SPECS");
        self.rules.push(Rule {
            spec,
            field,
            other,
            values,
            fields,
            msg,
        });
        self
    }

    /// Override messages in bulk by rule name (`"required_if"`, `"same"`,
    /// `"confirmed"`, …). A `_msg` message takes precedence; a later call
    /// replaces the closure.
    ///
    /// ```
    /// use vld::prelude::*;
    /// let rules = vld::object_rules()
    ///     .required_with("city", ["street"])
    ///     .with_messages(|rule| (rule == "required_with").then(|| "City, please".into()));
    /// let err = vld::object().rules(rules).parse(r#"{"street": "Main St"}"#).unwrap_err();
    /// assert_eq!(err.issues[0].message, "City, please");
    /// ```
    pub fn with_messages<F>(mut self, f: F) -> Self
    where
        F: Fn(&str) -> Option<String> + Send + Sync + 'static,
    {
        self.messages = Some(Arc::new(f));
        self
    }

    /// Whether no rule was added.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The rules, in order.
    #[cfg_attr(
        not(any(feature = "fake", feature = "ts", feature = "llm")),
        allow(dead_code)
    )]
    pub(crate) fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Whether a rule mentions the top-level key `key` (as target, other
    /// field or condition field): such keys are exempt from `strict()`.
    pub(crate) fn mentions_top_level(&self, key: &str) -> bool {
        self.top_level_keys().any(|k| k == key)
    }

    /// The top-level key a comparison (`same`, `confirmed`, `gt`, …) pairs
    /// with the top-level key `key`: the value `key` holds is compared with
    /// it, so it has the same shape.
    #[cfg_attr(not(feature = "llm"), allow(dead_code))]
    pub(crate) fn compare_partner(&self, key: &str) -> Option<&str> {
        let top = |p: &str| !p.contains('.');
        self.rules.iter().find_map(|r| {
            if !matches!(r.spec.check, Check::Compare(_)) || !top(&r.field) || !top(&r.other) {
                return None;
            }
            if r.other == key {
                Some(r.field.as_str())
            } else if r.field == key {
                Some(r.other.as_str())
            } else {
                None
            }
        })
    }

    /// The first path segment of every field a rule mentions, in order.
    pub(crate) fn top_level_keys(&self) -> impl Iterator<Item = &str> {
        self.rules.iter().flat_map(|r| {
            let paths = std::iter::once(r.field.as_str())
                .chain((!r.other.is_empty()).then_some(r.other.as_str()))
                .chain(r.fields.iter().map(String::as_str));
            paths.map(|p| p.split('.').next().unwrap_or(p))
        })
    }

    /// Evaluate every rule against `obj`; an empty error when all pass.
    pub(crate) fn check(&self, obj: &Map<String, Value>, mode: Mode) -> VldError {
        let mut errors = VldError::new();
        for rule in &self.rules {
            if let Some(code) = rule.failure(obj, mode) {
                let msg = rule
                    .msg
                    .clone()
                    .or_else(|| self.messages.as_ref().and_then(|f| f(rule.spec.name)));
                let mut issue = ValidationIssue::with_override(code, msg.as_ref());
                issue.path = rule
                    .field
                    .split('.')
                    .map(|s| PathSegment::Field(s.to_owned()))
                    .collect();
                errors.issues.push(issue);
            }
        }
        errors
    }

    /// The same rules with the first segment of every path renamed by `f`
    /// (struct `validate()`: deserialize to serialize names).
    pub(crate) fn map_top_level(&self, f: &dyn Fn(&str) -> Option<String>) -> ObjectRules {
        let map = |p: &String| match p.split_once('.') {
            Some((head, rest)) => f(head).map(|h| format!("{h}.{rest}")),
            None if p.is_empty() => Some(String::new()),
            None => f(p),
        };
        ObjectRules {
            rules: self
                .rules
                .iter()
                .filter_map(|r| {
                    Some(Rule {
                        field: map(&r.field)?,
                        other: map(&r.other)?,
                        fields: r.fields.iter().map(map).collect::<Option<_>>()?,
                        ..r.clone()
                    })
                })
                .collect(),
            messages: self.messages.clone(),
        }
    }

    /// Add the rules to an object JSON Schema: an optional `{}` property for
    /// each mentioned top-level key that is not declared, and `x-rules`
    /// (appended to any already there).
    #[cfg(feature = "openapi")]
    pub(crate) fn extend_schema(&self, schema: &mut Value) {
        let Some(obj) = schema.as_object_mut() else {
            return;
        };
        let props = obj
            .entry("properties")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(props) = props.as_object_mut() {
            for key in self.top_level_keys() {
                props
                    .entry(key)
                    .or_insert_with(|| Value::Object(Map::new()));
            }
        }
        let rules = self.to_json();
        if rules.is_empty() {
            return;
        }
        match obj.get_mut("x-rules").and_then(Value::as_array_mut) {
            Some(existing) => existing.extend(rules),
            None => {
                obj.insert("x-rules".into(), Value::Array(rules));
            }
        }
    }

    /// The `x-rules` JSON Schema extension: one object per rule
    /// (`{"rule": "required_if", "field": …, "other": …, "values": […]}`).
    #[cfg_attr(not(feature = "openapi"), allow(dead_code))]
    pub(crate) fn to_json(&self) -> Vec<Value> {
        self.rules
            .iter()
            .map(|r| {
                let mut o = json!({ "rule": r.spec.name, "field": r.field });
                match r.spec.shape {
                    Shape::Target => {}
                    Shape::Other | Shape::Confirmed => o["other"] = json!(r.other),
                    Shape::Values => {
                        o["other"] = json!(r.other);
                        o["values"] = json!(r.values);
                    }
                    Shape::Fields => o["fields"] = json!(r.fields),
                }
                o
            })
            .collect()
    }

    /// Decode an `x-rules` array (see [`to_json`](Self::to_json)); entries
    /// with an unknown rule or missing arguments are skipped.
    #[cfg_attr(
        not(any(feature = "fake", feature = "ts", feature = "llm")),
        allow(dead_code)
    )]
    pub(crate) fn from_json(rules: &Value) -> ObjectRules {
        let mut out = ObjectRules::new();
        for r in rules.as_array().into_iter().flatten() {
            let text = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
            let (Some(spec), Some(field)) = (
                SPECS.iter().find(|s| Some(s.name) == r["rule"].as_str()),
                text("field"),
            ) else {
                continue;
            };
            let other = text("other");
            let values = r.get("values").and_then(Value::as_array).cloned();
            let fields = r.get("fields").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            });
            let (other, values, fields) = match spec.shape {
                Shape::Target => (String::new(), vec![], vec![]),
                Shape::Other | Shape::Confirmed => match other {
                    Some(o) => (o, vec![], vec![]),
                    None => continue,
                },
                Shape::Values => match (other, values) {
                    (Some(o), Some(v)) => (o, v, vec![]),
                    _ => continue,
                },
                Shape::Fields => match fields {
                    Some(f) => (String::new(), vec![], f),
                    None => continue,
                },
            };
            out.rules.push(Rule {
                spec,
                field,
                other,
                values,
                fields,
                msg: None,
            });
        }
        out
    }
}

impl Rule {
    fn condition(&self) -> Condition {
        let (field, values, fields) =
            (self.other.clone(), self.values.clone(), self.fields.clone());
        match self.spec.when {
            When::Always => Condition::Always,
            When::If => Condition::If { field, values },
            When::Unless => Condition::Unless { field, values },
            When::With => Condition::With { fields },
            When::WithAll => Condition::WithAll { fields },
            When::Without => Condition::Without { fields },
            When::WithoutAll => Condition::WithoutAll { fields },
            When::IfAccepted => Condition::IfAccepted { field },
            When::IfDeclined => Condition::IfDeclined { field },
        }
    }

    pub(crate) fn failure(&self, obj: &Map<String, Value>, mode: Mode) -> Option<IssueCode> {
        let get = |path: &str| lookup(obj, path, mode);
        let target = get(&self.field);
        match self.spec.check {
            Check::Filled => (target.is_some() && is_empty(target)).then(|| self.code()),
            Check::Prohibits => (!is_empty(target)
                && self.fields.iter().any(|f| !is_empty(get(f))))
            .then(|| self.code()),
            Check::Compare(op) => {
                let target = target.filter(|t| !is_empty(Some(t)))?;
                (!compare(op, target, get(&self.other))).then(|| self.code())
            }
            Check::Presence(p) => {
                // `present_with` / `missing_with` look at key presence, the
                // other `*_with` rules at non-empty values (Laravel).
                let given = |f: &String| match p {
                    Present | Missing => get(f).is_some(),
                    _ => !is_empty(get(f)),
                };
                let applies = match self.spec.when {
                    When::Always => true,
                    When::If => self.values.iter().any(|v| matches(get(&self.other), v)),
                    When::Unless => !self.values.iter().any(|v| matches(get(&self.other), v)),
                    When::With => self.fields.iter().any(given),
                    When::WithAll => self.fields.iter().all(given),
                    When::Without => self.fields.iter().any(|f| is_empty(get(f))),
                    When::WithoutAll => self.fields.iter().all(|f| is_empty(get(f))),
                    When::IfAccepted => get(&self.other).is_some_and(accepted),
                    When::IfDeclined => get(&self.other).is_some_and(declined),
                };
                let ok = !applies
                    || match p {
                        Required => !is_empty(target),
                        Prohibited => is_empty(target),
                        Present => target.is_some(),
                        Missing => target.is_none(),
                        Accepted => target.is_some_and(accepted),
                        Declined => target.is_some_and(declined),
                    };
                (!ok).then(|| self.code())
            }
        }
    }

    /// The issue code this rule reports.
    pub(crate) fn code(&self) -> IssueCode {
        let when = self.condition();
        match self.spec.check {
            Check::Filled => IssueCode::Filled,
            Check::Prohibits => IssueCode::Prohibits {
                fields: self.fields.clone(),
            },
            Check::Compare(op) => IssueCode::FieldCompare {
                op,
                other: self.other.clone(),
            },
            Check::Presence(Required) => IssueCode::Required { when },
            Check::Presence(Prohibited) => IssueCode::Prohibited { when },
            Check::Presence(Present) => IssueCode::Present { when },
            Check::Presence(Missing) => IssueCode::MustBeMissing { when },
            Check::Presence(Accepted) => IssueCode::Accepted { when },
            Check::Presence(Declined) => IssueCode::Declined { when },
        }
    }
}

/// The value at a dotted `path`; a non-object parent reads as absent, and in
/// [`Mode::Serialized`] so does `null`.
fn lookup<'a>(obj: &'a Map<String, Value>, path: &str, mode: Mode) -> Option<&'a Value> {
    let mut segments = path.split('.');
    let mut cur = obj.get(segments.next()?)?;
    for seg in segments {
        cur = cur.as_object()?.get(seg)?;
    }
    (mode == Mode::Parse || !cur.is_null()).then_some(cur)
}

/// Laravel's "empty": absent, `null`, blank text, `[]`, `{}`.
fn is_empty(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.trim().is_empty(),
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        Some(_) => false,
    }
}

/// `"yes"`, `"on"`, `"1"`, `1`, `true`, `"true"`.
pub(crate) fn accepted(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) => matches!(s.as_str(), "yes" | "on" | "1" | "true"),
        Value::Number(n) => crate::primitives::exact_int(n) == Some(1),
        _ => false,
    }
}

/// `"no"`, `"off"`, `"0"`, `0`, `false`, `"false"`.
pub(crate) fn declined(v: &Value) -> bool {
    match v {
        Value::Bool(b) => !*b,
        Value::String(s) => matches!(s.as_str(), "no" | "off" | "0" | "false"),
        Value::Number(n) => crate::primitives::exact_int(n) == Some(0),
        _ => false,
    }
}

/// Loose match of `actual` against one `*_if` / `*_unless` value, the same
/// in both directions: JSON equality; a boolean on either side against its
/// words (`true`: `"true"`, `"on"`, `"1"`, `1`); numbers and numeric text
/// by value, as PHP's `==` (`"7.5"` matches `"7.50"`, `"1e3"` matches
/// `1000`); other text exactly.
fn matches(actual: Option<&Value>, expected: &Value) -> bool {
    let Some(a) = actual else {
        return expected.is_null();
    };
    if crate::primitives::json_eq(a, expected) {
        return true;
    }
    match (a, expected) {
        (Value::Bool(_), _) | (_, Value::Bool(_)) => {
            bool_like(a).is_some() && bool_like(a) == bool_like(expected)
        }
        // Two numbers, or numeric text on either side, by value (PHP `==`:
        // `"7.5" == "7.50"`, `"1e3" == 1000`); other text stays exact.
        (Value::String(_) | Value::Number(_), Value::String(_) | Value::Number(_)) => {
            match (numeric(a), numeric(expected)) {
                (Some(x), Some(y)) => x.cmp(y) == Some(Ordering::Equal),
                _ => false,
            }
        }
        _ => false,
    }
}

/// A boolean, or a value standing for one in a `*_if` match.
fn bool_like(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.as_str() {
            "true" | "on" | "1" => Some(true),
            "false" | "off" | "0" => Some(false),
            _ => None,
        },
        Value::Number(n) => match crate::primitives::exact_int(n) {
            Some(1) => Some(true),
            Some(0) => Some(false),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
enum Num {
    Int(i128),
    Float(f64),
}

impl Num {
    fn of(n: &serde_json::Number) -> Option<Num> {
        match crate::primitives::exact_int(n) {
            Some(i) => Some(Num::Int(i)),
            None => n.as_f64().map(Num::Float),
        }
    }

    fn f64(self) -> f64 {
        match self {
            Num::Int(i) => i as f64,
            Num::Float(f) => f,
        }
    }

    fn cmp(self, other: Num) -> Option<Ordering> {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => Some(a.cmp(&b)),
            (a, b) => a.f64().partial_cmp(&b.f64()),
        }
    }
}

/// Numeric text as PHP's `is_numeric` reads it: optional surrounding
/// whitespace and sign, digits with an optional fraction (`"10.50"`,
/// `"007"`, `".5"`, `"5."`), an optional exponent (`"1e3"`); an integer is
/// exact, anything else a finite float. `"inf"`, `"0x1A"`, `"1_000"` are not
/// numeric.
fn numeric_text(s: &str) -> Option<Num> {
    let t = s.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'));
    let b = t.strip_prefix(['+', '-']).unwrap_or(t).as_bytes();
    let digits = |from: usize| from + b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = digits(0);
    let mut count = i;
    if b.get(i) == Some(&b'.') {
        let end = digits(i + 1);
        count += end - i - 1;
        i = end;
    }
    if count == 0 {
        return None;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let start = i + 1 + usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
        i = digits(start);
        if i == start {
            return None;
        }
    }
    if i != b.len() {
        return None;
    }
    t.parse::<i128>().map(Num::Int).ok().or_else(|| {
        t.parse::<f64>()
            .ok()
            .filter(|f| f.is_finite())
            .map(Num::Float)
    })
}

/// Whether `s` is [numeric text](numeric_text).
#[cfg_attr(not(feature = "ts"), allow(dead_code))]
pub(crate) fn is_numeric_text(s: &str) -> bool {
    numeric_text(s).is_some()
}

/// A JSON number, or [numeric text](numeric_text).
fn numeric(v: &Value) -> Option<Num> {
    match v {
        Value::Number(n) => Num::of(n),
        Value::String(s) => numeric_text(s),
        _ => None,
    }
}

/// `same` / `confirmed` / `different` equality, as PHP compares submitted
/// text, for values that may have been coerced from it: two numbers by
/// value, a number and a string when the string is numeric text of that
/// value (`12345678` equals `"12345678"`), other scalars by their text
/// (`true` equals `"true"`), `null` only `null`, arrays and objects item by
/// item.
fn loose_eq(a: &Value, b: &Value) -> bool {
    let num_eq = |x: Option<Num>, y: Option<Num>| {
        x.zip(y).and_then(|(x, y)| x.cmp(y)) == Some(Ordering::Equal)
    };
    let text = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| loose_eq(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| loose_eq(v, w)))
        }
        (Value::Number(_), Value::Number(_) | Value::String(_))
        | (Value::String(_), Value::Number(_)) => num_eq(numeric(a), numeric(b)),
        _ => text(a).is_some_and(|x| Some(x) == text(b)),
    }
}

/// Position in time of an ISO date / date-time (dates at 00:00 UTC), or a
/// plain number.
fn moment(a: &Value, b: &Value) -> Option<Ordering> {
    let at = |v: &Value| match v {
        Value::String(s) if iso::is_valid_iso_date(s) => iso::instant("date", s),
        Value::String(s) if iso::is_valid_iso_datetime(s) => iso::instant("date-time", s),
        _ => None,
    };
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => Num::of(x)?.cmp(Num::of(y)?),
        _ => Some(at(a)?.cmp(&at(b)?)),
    }
}

/// Whether the comparison `op` holds between `target` and `other`.
fn compare(op: CompareOp, target: &Value, other: Option<&Value>) -> bool {
    let Some(other) = other else {
        return false;
    };
    let num = || {
        numeric(target)
            .zip(numeric(other))
            .and_then(|(a, b)| a.cmp(b))
    };
    let date = || moment(target, other);
    use Ordering::*;
    match op {
        Op::Same | Op::Confirmed => loose_eq(target, other),
        Op::Different => !loose_eq(target, other),
        Op::Gt => num() == Some(Greater),
        Op::Gte => matches!(num(), Some(Greater | Equal)),
        Op::Lt => num() == Some(Less),
        Op::Lte => matches!(num(), Some(Less | Equal)),
        Op::After => date() == Some(Greater),
        Op::AfterOrEqual => matches!(date(), Some(Greater | Equal)),
        Op::Before => date() == Some(Less),
        Op::BeforeOrEqual => matches!(date(), Some(Less | Equal)),
        Op::DateEquals => date() == Some(Equal),
    }
}

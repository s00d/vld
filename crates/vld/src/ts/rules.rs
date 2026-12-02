//! `x-rules` (vld's [`ObjectRules`](crate::object::ObjectRules)) as
//! object-level checks reported at the target field: Zod `refine(..., { path })`,
//! Valibot `v.forward(v.check(...), path)`.
//!
//! Each check is a self-contained JS predicate on the parsed object `o` with
//! the rule semantics inlined (`g`: dotted lookup, `e`: Laravel's "empty").
//! Zod and Valibot run object checks only after the shape passes, while vld
//! reports everything at once.

use serde_json::Value;

use super::{Act, js_str};
use crate::error::CompareOp;
use crate::object::ObjectRules;
use crate::object::rules::{Check, Presence, Rule, When};

const LOOKUP: &str = "const g = (p) => p.split(\".\").reduce((v, k) => (v !== null && typeof v === \"object\" && !Array.isArray(v) && Object.hasOwn(v, k) ? v[k] : undefined), o);";
const EMPTY: &str = "const e = (v) => v === undefined || v === null || (typeof v === \"string\" && v.trim() === \"\") || (Array.isArray(v) ? v.length === 0 : typeof v === \"object\" && Object.keys(v).length === 0);";
const ACCEPTED: &str = "[\"yes\", \"on\", \"1\", \"true\", true, 1]";
const DECLINED: &str = "[\"no\", \"off\", \"0\", \"false\", false, 0]";
/// A JSON number or a lossless numeric string (`schema::coerce_text`), else `NaN`.
const NUM: &str = "const n = (v) => typeof v === \"number\" ? v : typeof v === \"string\" && /^-?(0|[1-9]\\d*)(\\.\\d+)?$/.test(v) && String(Number(v)) === v ? Number(v) : NaN;";
/// Two numbers as is, else two ISO dates / date-times as epoch milliseconds
/// (a date at 00:00 UTC, no offset = UTC), else `NaN`.
const MOMENTS: &str = "const d = (a, b) => { const t = (v) => { const r = typeof v === \"string\" && /^(\\d{4}-\\d{2}-\\d{2})(?:[Tt](\\d{2}:\\d{2}:\\d{2}(?:\\.\\d{1,9})?)([Zz]|[+-]\\d{2}:\\d{2})?)?$/.exec(v); const k = r && new Date(r[1] + \"T00:00:00Z\"); return k && !isNaN(k) && k.toISOString().slice(0, 10) === r[1] ? Date.parse(r[1] + \"T\" + (r[2] ? r[2].slice(0, 12) : \"00:00:00\") + (r[3] && r[3].length === 6 ? r[3] : \"Z\")) : NaN; }; return typeof a === \"number\" && typeof b === \"number\" ? [a, b] : [t(a), t(b)]; };";
const EQ: &str = "const q = (a, b) => JSON.stringify(a) === JSON.stringify(b);";

/// One `CheckAt` per rule of an `x-rules` array.
pub(super) fn rule_acts(x_rules: &Value) -> Vec<Act> {
    ObjectRules::from_json(x_rules)
        .rules()
        .iter()
        .map(|r| {
            let (body, helpers) = predicate(r);
            let f = format!("(o) => {{ {} return {}; }}", helpers.join(" "), body);
            let path = r.field.split('.').map(str::to_owned).collect();
            Act::CheckAt(f, r.code().default_message(), path)
        })
        .collect()
}

/// JS `g("a.b")`.
fn get(path: &str) -> String {
    format!("g({})", js_str(path))
}

/// The rule's predicate and the helper declarations it uses.
fn predicate(r: &Rule) -> (String, Vec<&'static str>) {
    let mut helpers = vec![LOOKUP, EMPTY];
    let t = get(&r.field);
    let empty = |p: &str| format!("e({})", get(p));
    let filled = |p: &str| format!("!e({})", get(p));
    let all = |f: &dyn Fn(&str) -> String, join: &str| {
        let parts: Vec<String> = r.fields.iter().map(|p| f(p)).collect();
        format!("({})", parts.join(join))
    };
    let body = match r.spec.check {
        Check::Filled => format!("{t} === undefined || !e({t})"),
        Check::Prohibits => format!("e({t}) || {}", all(&empty, " && ")),
        Check::Compare(op) => {
            let o = get(&r.other);
            let ok = match op {
                CompareOp::Same | CompareOp::Confirmed => {
                    helpers.push(EQ);
                    format!("q({t}, {o})")
                }
                CompareOp::Different => {
                    helpers.push(EQ);
                    format!("{o} !== undefined && !q({t}, {o})")
                }
                CompareOp::Gt | CompareOp::Gte | CompareOp::Lt | CompareOp::Lte => {
                    helpers.push(NUM);
                    format!("n({t}) {} n({o})", js_op(op))
                }
                _ => {
                    helpers.push(MOMENTS);
                    format!("(([x, y]) => x {} y)(d({t}, {o}))", js_op(op))
                }
            };
            format!("e({t}) || ({ok})")
        }
        Check::Presence(p) => {
            let other = get(&r.other);
            let applies = match r.spec.when {
                When::Always => "true".to_owned(),
                When::If | When::Unless => {
                    let any: Vec<String> = r.values.iter().map(|v| matches(&other, v)).collect();
                    let any = format!("({})", any.join(" || "));
                    if r.spec.when == When::If {
                        any
                    } else {
                        format!("!{any}")
                    }
                }
                When::With => all(&filled, " || "),
                When::WithAll => all(&filled, " && "),
                When::Without => all(&empty, " || "),
                When::WithoutAll => all(&empty, " && "),
                When::IfAccepted => format!("{ACCEPTED}.includes({other})"),
                When::IfDeclined => format!("{DECLINED}.includes({other})"),
            };
            let ok = match p {
                Presence::Required => format!("!e({t})"),
                Presence::Prohibited => format!("e({t})"),
                Presence::Present => format!("{t} !== undefined"),
                Presence::Missing => format!("{t} === undefined"),
                Presence::Accepted => format!("{ACCEPTED}.includes({t})"),
                Presence::Declined => format!("{DECLINED}.includes({t})"),
            };
            format!("!{applies} || {ok}")
        }
    };
    (body, helpers)
}

fn js_op(op: CompareOp) -> &'static str {
    match op {
        CompareOp::Gt | CompareOp::After => ">",
        CompareOp::Gte | CompareOp::AfterOrEqual => ">=",
        CompareOp::Lt | CompareOp::Before => "<",
        CompareOp::Lte | CompareOp::BeforeOrEqual => "<=",
        _ => "===",
    }
}

/// JS for "`a` loosely matches the `*_if` value `v`" (see `ObjectRules`).
fn matches(a: &str, v: &Value) -> String {
    match v {
        Value::Null => format!("{a} == null"),
        Value::Bool(true) => format!("[\"true\", \"on\", \"1\", true, 1].includes({a})"),
        Value::Bool(false) => format!("[\"false\", \"off\", \"0\", false, 0].includes({a})"),
        Value::Number(n) => format!(
            "({a} === {n} || (typeof {a} === \"string\" && /^[+-]?(\\d+\\.?\\d*|\\.\\d+)([eE][+-]?\\d+)?$/.test({a}) && Number({a}) === {n}))"
        ),
        Value::String(s) => match s.parse::<f64>() {
            Ok(f) if f.is_finite() => {
                format!("({a} === {} || {a} === {f})", js_str(s))
            }
            _ => format!("{a} === {}", js_str(s)),
        },
        other => format!("JSON.stringify({a}) === {}", js_str(&other.to_string())),
    }
}

//! vld's `x-rules` ([`ObjectRules`](crate::object::ObjectRules)): repair a
//! generated object until its cross-field rules hold.
//!
//! The core evaluator decides; each failing rule tries a few repairs on a
//! copy (fill / remove the target, copy or swap with the other field,
//! regenerate) and keeps the first that satisfies it. A contradictory rule
//! set stays violated, and parsing the result fails like for any other
//! unsatisfiable schema.

use rand::Rng;
use serde_json::{Map, Value};

use super::FakeGen;
use crate::error::CompareOp;
use crate::object::ObjectRules;
use crate::object::rules::{Check, Mode, Presence, Rule};

/// Passes over all rules (a repair may break an earlier rule's condition).
const PASSES: usize = 8;
/// Regenerations tried per repair.
const TRIES: usize = 40;

/// One candidate repair of the generated object.
type Edit<'a, R> = dyn FnMut(&mut FakeGen<R>, &mut Map<String, Value>) + 'a;
/// Apply an [`Edit`] to a copy; keep it (and say `true`) when the rule then holds.
type Attempt<'a, R> = dyn for<'e> FnMut(&mut FakeGen<R>, &mut Edit<'e, R>) -> bool + 'a;

impl<R: Rng> FakeGen<R> {
    /// Repair `result` (generated from the object schema `obj`) for its `x-rules`.
    pub(super) fn fit_rules(&mut self, obj: &Map<String, Value>, result: &mut Map<String, Value>) {
        let Some(x_rules) = obj.get("x-rules") else {
            return;
        };
        let rules = ObjectRules::from_json(x_rules);
        for _ in 0..PASSES {
            let mut clean = true;
            for rule in rules.rules() {
                if rule.failure(result, Mode::Parse).is_some() {
                    clean = false;
                    self.repair(obj, rule, result);
                }
            }
            if clean {
                return;
            }
        }
    }

    fn repair(&mut self, obj: &Map<String, Value>, rule: &Rule, result: &mut Map<String, Value>) {
        let target = rule.field.as_str();
        let holds = |m: &Map<String, Value>| rule.failure(m, Mode::Parse).is_none();
        let mut attempt = |fake: &mut Self, f: &mut Edit<'_, R>| {
            let mut copy = result.clone();
            f(fake, &mut copy);
            let ok = holds(&copy);
            if ok {
                *result = copy;
            }
            ok
        };
        match rule.spec.check {
            Check::Presence(Presence::Prohibited | Presence::Missing) => {
                attempt(self, &mut |_, m| remove(m, target));
            }
            Check::Prohibits => {
                attempt(self, &mut |_, m| {
                    for f in &rule.fields {
                        remove(m, f);
                    }
                });
            }
            Check::Presence(p @ (Presence::Accepted | Presence::Declined)) => {
                let set = if p == Presence::Accepted {
                    ACCEPTED
                } else {
                    DECLINED
                };
                let v = admitted(&self.prop_schema(obj, target), set);
                attempt(self, &mut |_, m| set_path(m, target, v.clone()));
            }
            Check::Presence(Presence::Required | Presence::Present) | Check::Filled => {
                let schema = self.prop_schema(obj, target);
                for _ in 0..TRIES {
                    if attempt(self, &mut |g, m| {
                        let v = g.value_with_hint(&schema, Some(last(target)));
                        set_path(m, target, v);
                    }) {
                        break;
                    }
                }
            }
            Check::Compare(op) => self.repair_compare(obj, rule, op, &mut attempt),
        }
    }

    fn repair_compare(
        &mut self,
        obj: &Map<String, Value>,
        rule: &Rule,
        op: CompareOp,
        attempt: &mut Attempt<'_, R>,
    ) {
        let (target, other) = (rule.field.as_str(), rule.other.as_str());
        let swap = |_: &mut Self, m: &mut Map<String, Value>| {
            if let (Some(a), Some(b)) = (get(m, target).cloned(), get(m, other).cloned()) {
                set_path(m, target, b);
                set_path(m, other, a);
            }
        };
        let copy = |_: &mut Self, m: &mut Map<String, Value>| {
            if let Some(a) = get(m, target).cloned() {
                set_path(m, other, a);
            }
        };
        if op != CompareOp::Different
            && (attempt(self, &mut { swap }) || attempt(self, &mut { copy }))
        {
            return;
        }
        let (ts, os) = (self.prop_schema(obj, target), self.prop_schema(obj, other));
        for _ in 0..TRIES {
            let ok = attempt(self, &mut |g, m| {
                let v = g.value_with_hint(&ts, Some(last(target)));
                set_path(m, target, v);
            }) || attempt(self, &mut |g, m| {
                let v = g.value_with_hint(&os, Some(last(other)));
                set_path(m, other, v);
            });
            if ok {
                return;
            }
        }
        // Strict comparisons with equal sides: move the other side one step,
        // within its numeric bounds.
        for step in [-1i64, 1] {
            if attempt(self, &mut |_, m| {
                if let Some(v) = get(m, target).and_then(|t| shifted(t, step))
                    && in_bounds(&os, &v)
                {
                    set_path(m, other, v);
                }
            }) {
                return;
            }
        }
        // An empty target skips the comparison.
        attempt(self, &mut |_, m| remove(m, target));
    }

    /// The schema of the property at dotted `path` (`{}` when undeclared).
    fn prop_schema(&self, obj: &Map<String, Value>, path: &str) -> Value {
        let mut schema = Value::Object(obj.clone());
        for seg in path.split('.') {
            if let Some(r) = schema.get("$ref").and_then(Value::as_str) {
                schema = self.resolve_ref(r).unwrap_or_default();
            }
            schema = schema
                .pointer(&format!(
                    "/properties/{}",
                    seg.replace('~', "~0").replace('/', "~1")
                ))
                .or_else(|| schema.get("additionalProperties").filter(|a| a.is_object()))
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));
        }
        schema
    }
}

const ACCEPTED: &[&str] = &["true", "1", "\"yes\"", "\"on\"", "\"1\"", "\"true\""];
const DECLINED: &[&str] = &["false", "0", "\"no\"", "\"off\"", "\"0\"", "\"false\""];

/// The first member of `set` the property schema admits: from its `enum`,
/// else the one of its `type`.
fn admitted(schema: &Value, set: &[&str]) -> Value {
    let set: Vec<Value> = set
        .iter()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    if let Some(e) = schema.get("enum").and_then(Value::as_array)
        && let Some(v) = set.iter().find(|v| e.contains(v))
    {
        return v.clone();
    }
    let ty = schema.get("type").and_then(|t| match t {
        Value::Array(a) => a.iter().filter_map(Value::as_str).find(|t| *t != "null"),
        t => t.as_str(),
    });
    let fits = |v: &&Value| match ty {
        Some("boolean") => v.is_boolean(),
        Some("integer" | "number") => v.is_number(),
        Some("string") => v.is_string(),
        _ => true,
    };
    set.iter().find(fits).cloned().unwrap_or(Value::Null)
}

/// `t` one step away: a number ± 1, or a `YYYY-MM-DD` date ± 1 day.
fn shifted(t: &Value, step: i64) -> Option<Value> {
    match t {
        Value::Number(n) => match crate::primitives::exact_int(n) {
            Some(i) => i64::try_from(i + i128::from(step)).ok().map(Value::from),
            None => n.as_f64().map(|f| Value::from(f + step as f64)),
        },
        Value::String(s) if crate::primitives::iso::is_valid_iso_date(s) => {
            let days = crate::primitives::iso::days(s)? + step;
            Some(Value::String(crate::primitives::iso::civil(days)))
        }
        _ => None,
    }
}

/// Whether a number lies within the schema's `minimum` / `maximum` (and
/// exclusive variants); non-numbers always do.
fn in_bounds(schema: &Value, v: &Value) -> bool {
    let Some(x) = v.as_f64() else {
        return true;
    };
    let bound = |k: &str| schema.get(k).and_then(Value::as_f64);
    bound("minimum").is_none_or(|b| x >= b)
        && bound("maximum").is_none_or(|b| x <= b)
        && bound("exclusiveMinimum").is_none_or(|b| x > b)
        && bound("exclusiveMaximum").is_none_or(|b| x < b)
}

fn last(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

fn get<'a>(m: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut segments = path.split('.');
    let mut cur = m.get(segments.next()?)?;
    for seg in segments {
        cur = cur.as_object()?.get(seg)?;
    }
    Some(cur)
}

/// Set the value at dotted `path`, creating (or replacing non-object) parents.
fn set_path(m: &mut Map<String, Value>, path: &str, v: Value) {
    match path.split_once('.') {
        None => {
            m.insert(path.to_owned(), v);
        }
        Some((head, rest)) => {
            let child = m
                .entry(head.to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            if !child.is_object() {
                *child = Value::Object(Map::new());
            }
            if let Value::Object(c) = child {
                set_path(c, rest, v);
            }
        }
    }
}

fn remove(m: &mut Map<String, Value>, path: &str) {
    match path.split_once('.') {
        None => {
            m.remove(path);
        }
        Some((head, rest)) => {
            if let Some(Value::Object(c)) = m.get_mut(head) {
                remove(c, rest);
            }
        }
    }
}

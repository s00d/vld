//! Model test: Laravel-style cross-field rules ([`vld::object::ObjectRules`]).
//!
//! proptest builds objects over the keys `a`, `b` and `c.d` (nested; `c`
//! may also be a non-object) with values from a pool of edge cases (absent,
//! `null`, `""`, `"  "`, `[]`, `{}`, `"on"`, `"1"`, `1`, `true`, `"x"`, `2`,
//! `"2"`, `"2.0"`, `false`, `"no"`, `0`, ISO dates and date-times with
//! offsets), and one random rule of every family (presence with each
//! condition, `filled`, `prohibits`, every comparison). A small model of the
//! Laravel semantics predicts the exact `(path, code)` list; the issue has no
//! `received` value and the rule's English message.

use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use serde_json::{Map, Value, json};
use vld::object::ObjectRules;
use vld::prelude::*;

const KEYS: [&str; 3] = ["a", "b", "c.d"];

/// Values a key can hold (`None` = absent).
fn pool() -> Vec<Option<Value>> {
    let mut p = vec![None];
    p.extend(
        [
            json!(null),
            json!(""),
            json!("  "),
            json!([]),
            json!({}),
            json!("on"),
            json!("1"),
            json!(1),
            json!(true),
            json!("x"),
            json!(2),
            json!("2"),
            json!("2.0"),
            json!(1.5),
            json!(false),
            json!("no"),
            json!(0),
            json!("2024-01-01"),
            json!("2024-01-01T10:00:00+02:00"),
            json!("2024-01-01T09:00:00Z"),
            json!("2024-01-01T08:00:00"),
            json!("true"),
            json!("10.50"),
            json!(10.5),
            json!("007"),
            json!(7),
            json!("1e3"),
            json!(" 2 "),
            json!(1000),
        ]
        .map(Some),
    );
    p
}

#[derive(Debug, Clone)]
enum Args {
    Target,
    Other(&'static str),
    Values(&'static str, Vec<Value>),
    Fields(Vec<&'static str>),
}

#[derive(Debug, Clone)]
struct RuleSpec {
    name: &'static str,
    field: &'static str,
    args: Args,
}

const TARGET: [&str; 4] = ["prohibited", "present", "missing", "filled"];
const OTHER: [&str; 16] = [
    "required_if_accepted",
    "required_if_declined",
    "prohibited_if_accepted",
    "prohibited_if_declined",
    "same",
    "different",
    "gt",
    "gte",
    "lt",
    "lte",
    "after",
    "after_or_equal",
    "before",
    "before_or_equal",
    "date_equals",
    "confirmed",
];
const VALUES: [&str; 10] = [
    "required_if",
    "required_unless",
    "prohibited_if",
    "prohibited_unless",
    "present_if",
    "present_unless",
    "missing_if",
    "missing_unless",
    "accepted_if",
    "declined_if",
];
const FIELDS: [&str; 9] = [
    "required_with",
    "required_with_all",
    "required_without",
    "required_without_all",
    "present_with",
    "present_with_all",
    "missing_with",
    "missing_with_all",
    "prohibits",
];

fn key() -> impl Strategy<Value = &'static str> {
    proptest::sample::select(&KEYS[..])
}

fn rule() -> impl Strategy<Value = RuleSpec> {
    let values = proptest::sample::subsequence(pool(), 1..=2)
        .prop_map(|v| v.into_iter().map(|v| v.unwrap_or(Value::Null)).collect());
    prop_oneof![
        (proptest::sample::select(&TARGET[..]), key()).prop_map(|(name, field)| RuleSpec {
            name,
            field,
            args: Args::Target,
        }),
        (proptest::sample::select(&OTHER[..]), key(), key()).prop_map(|(name, field, o)| {
            // `confirmed` reads `<field>_confirmation`, a fourth key.
            let args = Args::Other(if name == "confirmed" {
                "a_confirmation"
            } else {
                o
            });
            RuleSpec {
                name,
                field: if name == "confirmed" { "a" } else { field },
                args,
            }
        }),
        (proptest::sample::select(&VALUES[..]), key(), key(), values).prop_map(
            |(name, field, o, v)| RuleSpec {
                name,
                field,
                args: Args::Values(o, v),
            }
        ),
        (
            proptest::sample::select(&FIELDS[..]),
            key(),
            proptest::sample::subsequence(&KEYS[..], 1..=2)
        )
            .prop_map(|(name, field, fs)| RuleSpec {
                name,
                field,
                args: Args::Fields(fs),
            }),
    ]
}

/// An object over `a`, `b`, `a_confirmation`, `c` (`{d}`, `"x"` or absent).
fn object() -> impl Strategy<Value = Map<String, Value>> {
    let v = || proptest::sample::select(pool());
    (v(), v(), v(), v(), 0..3u8).prop_map(|(a, b, conf, d, c_kind)| {
        let mut m = Map::new();
        for (k, v) in [("a", a), ("b", b), ("a_confirmation", conf)] {
            if let Some(v) = v {
                m.insert(k.into(), v);
            }
        }
        match c_kind {
            0 => {}
            1 => {
                m.insert("c".into(), json!("x"));
            }
            _ => {
                let mut c = Map::new();
                if let Some(d) = d {
                    c.insert("d".into(), d);
                }
                m.insert("c".into(), Value::Object(c));
            }
        }
        m
    })
}

fn build(r: &RuleSpec) -> ObjectRules {
    let o = vld::object_rules();
    let f = r.field;
    match (&r.args, r.name) {
        (Args::Target, "prohibited") => o.prohibited(f),
        (Args::Target, "present") => o.present(f),
        (Args::Target, "missing") => o.missing(f),
        (Args::Target, "filled") => o.filled(f),
        (Args::Other(_), "confirmed") => o.confirmed(f),
        (Args::Other(x), name) => match name {
            "required_if_accepted" => o.required_if_accepted(f, *x),
            "required_if_declined" => o.required_if_declined(f, *x),
            "prohibited_if_accepted" => o.prohibited_if_accepted(f, *x),
            "prohibited_if_declined" => o.prohibited_if_declined(f, *x),
            "same" => o.same(f, *x),
            "different" => o.different(f, *x),
            "gt" => o.gt(f, *x),
            "gte" => o.gte(f, *x),
            "lt" => o.lt(f, *x),
            "lte" => o.lte(f, *x),
            "after" => o.after(f, *x),
            "after_or_equal" => o.after_or_equal(f, *x),
            "before" => o.before(f, *x),
            "before_or_equal" => o.before_or_equal(f, *x),
            "date_equals" => o.date_equals(f, *x),
            _ => unreachable!(),
        },
        (Args::Values(x, v), name) => {
            let v = v.clone();
            match name {
                "required_if" => o.required_if(f, *x, v),
                "required_unless" => o.required_unless(f, *x, v),
                "prohibited_if" => o.prohibited_if(f, *x, v),
                "prohibited_unless" => o.prohibited_unless(f, *x, v),
                "present_if" => o.present_if(f, *x, v),
                "present_unless" => o.present_unless(f, *x, v),
                "missing_if" => o.missing_if(f, *x, v),
                "missing_unless" => o.missing_unless(f, *x, v),
                "accepted_if" => o.accepted_if(f, *x, v),
                "declined_if" => o.declined_if(f, *x, v),
                _ => unreachable!(),
            }
        }
        (Args::Fields(fs), name) => {
            let fs = fs.clone();
            match name {
                "required_with" => o.required_with(f, fs),
                "required_with_all" => o.required_with_all(f, fs),
                "required_without" => o.required_without(f, fs),
                "required_without_all" => o.required_without_all(f, fs),
                "present_with" => o.present_with(f, fs),
                "present_with_all" => o.present_with_all(f, fs),
                "missing_with" => o.missing_with(f, fs),
                "missing_with_all" => o.missing_with_all(f, fs),
                "prohibits" => o.prohibits(f, fs),
                _ => unreachable!(),
            }
        }
        _ => unreachable!(),
    }
}

// ───────────────────────────── the model ─────────────────────────────

fn get<'a>(m: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let (head, rest) = path.split_once('.').unwrap_or((path, ""));
    let v = m.get(head)?;
    if rest.is_empty() {
        Some(v)
    } else {
        v.as_object()?.get(rest)
    }
}

fn empty(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.trim().is_empty(),
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        _ => false,
    }
}

fn accepted(v: Option<&Value>) -> bool {
    [
        json!("yes"),
        json!("on"),
        json!("1"),
        json!(1),
        json!(true),
        json!("true"),
    ]
    .iter()
    .any(|a| Some(a) == v)
}

fn declined(v: Option<&Value>) -> bool {
    [
        json!("no"),
        json!("off"),
        json!("0"),
        json!(0),
        json!(false),
        json!("false"),
    ]
    .iter()
    .any(|a| Some(a) == v)
}

/// Numeric text as `f64` (PHP's `is_numeric`; the pool's strings are
/// either plain numbers, padded ones or not numeric at all).
fn text_num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|f| f.is_finite())
}

/// What a value stands for in a boolean `*_if` match.
fn bool_like(v: &Value) -> Option<bool> {
    if [
        json!(true),
        json!("true"),
        json!("on"),
        json!("1"),
        json!(1),
    ]
    .contains(v)
    {
        Some(true)
    } else if [
        json!(false),
        json!("false"),
        json!("off"),
        json!("0"),
        json!(0),
    ]
    .contains(v)
    {
        Some(false)
    } else {
        None
    }
}

/// `*_if` match, the same in both directions.
fn loose(actual: Option<&Value>, expected: &Value) -> bool {
    let Some(a) = actual else {
        return expected.is_null();
    };
    if a == expected || (a.as_f64().is_some() && a.as_f64() == expected.as_f64()) {
        return true;
    }
    match (a, expected) {
        (Value::Bool(_), _) | (_, Value::Bool(_)) => {
            bool_like(a).is_some() && bool_like(a) == bool_like(expected)
        }
        (Value::String(_) | Value::Number(_), Value::String(_) | Value::Number(_)) => {
            numeric(a).is_some() && numeric(a) == numeric(expected)
        }
        _ => false,
    }
}

/// `gt` & co: JSON numbers or numeric text.
fn numeric(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => text_num(s),
        _ => None,
    }
}

/// `same` / `confirmed` / `different`: numbers (and numeric text against a
/// number) by value, other scalars by their text.
fn same(a: &Value, b: &Value) -> bool {
    let text = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    let num = |v: &Value| match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => text_num(s),
        _ => None,
    };
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Array(_), Value::Array(_)) | (Value::Object(_), Value::Object(_)) => a == b,
        (Value::Number(_), Value::Number(_) | Value::String(_))
        | (Value::String(_), Value::Number(_)) => num(a).is_some() && num(a) == num(b),
        _ => text(a).is_some() && text(a) == text(b),
    }
}

/// The pool's dates and date-times as Unix seconds.
fn moment(v: &Value) -> Option<i64> {
    Some(match v.as_str()? {
        "2024-01-01" => 1_704_067_200,
        "2024-01-01T10:00:00+02:00" => 1_704_096_000,
        "2024-01-01T09:00:00Z" => 1_704_099_600,
        "2024-01-01T08:00:00" => 1_704_096_000,
        _ => return None,
    })
}

fn ord_dates(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Number(_), Value::Number(_)) => a.as_f64()?.partial_cmp(&b.as_f64()?),
        _ => Some(moment(a)?.cmp(&moment(b)?)),
    }
}

/// The issue code key the model predicts, if any.
fn predict(r: &RuleSpec, m: &Map<String, Value>) -> Option<&'static str> {
    use std::cmp::Ordering::*;
    let t = get(m, r.field);
    let family = |name: &str| -> &'static str {
        match name.split('_').next().unwrap() {
            "required" => "required",
            "prohibited" => "prohibited",
            "present" => "present",
            "missing" => "must_be_missing",
            "accepted" => "accepted",
            "declined" => "declined",
            _ => unreachable!(),
        }
    };
    let presence = |code: &'static str, applies: bool| {
        let ok = !applies
            || match code {
                "required" => !empty(t),
                "prohibited" => empty(t),
                "present" => t.is_some(),
                "must_be_missing" => t.is_none(),
                "accepted" => accepted(t),
                "declined" => declined(t),
                _ => unreachable!(),
            };
        (!ok).then_some(code)
    };
    match (&r.args, r.name) {
        (Args::Target, "filled") => (t.is_some() && empty(t)).then_some("filled"),
        (Args::Target, name) => presence(family(name), true),
        (Args::Fields(fs), "prohibits") => {
            (!empty(t) && fs.iter().any(|f| !empty(get(m, f)))).then_some("prohibits")
        }
        (Args::Fields(fs), name) => {
            // present_with / missing_with: key presence; the rest: non-empty.
            let by_key = matches!(family(name), "present" | "must_be_missing");
            let filled: Vec<bool> = fs
                .iter()
                .map(|f| {
                    if by_key {
                        get(m, f).is_some()
                    } else {
                        !empty(get(m, f))
                    }
                })
                .collect();
            let applies = match name.split_once("_w").unwrap().1 {
                "ith" => filled.iter().any(|x| *x),
                "ith_all" => filled.iter().all(|x| *x),
                "ithout" => filled.iter().any(|x| !*x),
                "ithout_all" => filled.iter().all(|x| !*x),
                _ => unreachable!(),
            };
            presence(family(name), applies)
        }
        (Args::Values(o, vs), name) => {
            let hit = vs.iter().any(|v| loose(get(m, o), v));
            presence(family(name), if name.ends_with("_if") { hit } else { !hit })
        }
        (Args::Other(o), name) if name.ends_with("_accepted") || name.ends_with("_declined") => {
            let other = get(m, o);
            let applies = if name.ends_with("_accepted") {
                accepted(other)
            } else {
                declined(other)
            };
            presence(family(name), applies)
        }
        (Args::Other(o), name) => {
            let t = t.filter(|t| !empty(Some(t)))?;
            let ok = match get(m, o) {
                None => false,
                Some(other) => {
                    let num = numeric(t)
                        .zip(numeric(other))
                        .and_then(|(a, b)| a.partial_cmp(&b));
                    let date = ord_dates(t, other);
                    match name {
                        "same" | "confirmed" => same(t, other),
                        "different" => !same(t, other),
                        "gt" => num == Some(Greater),
                        "gte" => matches!(num, Some(Greater | Equal)),
                        "lt" => num == Some(Less),
                        "lte" => matches!(num, Some(Less | Equal)),
                        "after" => date == Some(Greater),
                        "after_or_equal" => matches!(date, Some(Greater | Equal)),
                        "before" => date == Some(Less),
                        "before_or_equal" => matches!(date, Some(Less | Equal)),
                        "date_equals" => date == Some(Equal),
                        _ => unreachable!(),
                    }
                }
            };
            (!ok).then_some("field_compare")
        }
    }
}

fn check_case(r: &RuleSpec, m: &Map<String, Value>) -> Result<(), TestCaseError> {
    let schema = vld::object().passthrough().rules(build(r));
    let want: Vec<(String, &str)> = predict(r, m)
        .map(|code| {
            let path = r.field.split('.').map(|s| format!(".{s}")).collect();
            vec![(path, code)]
        })
        .unwrap_or_default();
    let got = match schema.parse_value(&Value::Object(m.clone())) {
        Ok(_) => vec![],
        Err(e) => {
            for i in &e.issues {
                prop_assert!(i.received.is_none(), "{i:?}");
                prop_assert_eq!(&i.message, &i.code.default_message());
            }
            e.issues
                .iter()
                .map(|i| (i.path_string(), i.code.key().to_owned()))
                .collect()
        }
    };
    let got: Vec<(String, &str)> = got.iter().map(|(p, c)| (p.clone(), c.as_str())).collect();
    prop_assert_eq!(got, want, "rule {:?} on {}", r, Value::Object(m.clone()));
    Ok(())
}

#[test]
fn object_rules_agree_with_the_model() {
    let mut runner = TestRunner::new(Config {
        cases: 6000,
        ..Config::default()
    });
    runner
        .run(&(rule(), object()), |(r, m)| check_case(&r, &m))
        .unwrap();
}

/// Given rules with `_msg` messages and `with_messages`, when they fail,
/// then the per-rule message wins over the bulk one, which wins over the
/// default; the code and path stay.
#[test]
fn custom_messages() {
    let rules = vld::object_rules()
        .required_with_msg("a", ["b"], "a, please")
        .same("c", "b")
        .gt("d", "b")
        .with_messages(|rule| (rule == "same").then(|| "c must equal b".into()));
    let err = vld::object()
        .rules(rules)
        .parse_value(&json!({"b": 1, "c": 2, "d": 0}))
        .unwrap_err();
    let got: Vec<(String, &str, &str)> = err
        .issues
        .iter()
        .map(|i| (i.path_string(), i.code.key(), i.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (".a".to_owned(), "required", "a, please"),
            (".c".to_owned(), "field_compare", "c must equal b"),
            (".d".to_owned(), "field_compare", "Must be greater than `b`"),
        ]
    );
}

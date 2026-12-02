//! `invalid_input`: vld issue paths → Laravel error keys.

use serde_json::json;
use vld::error::{IssueCode, PathSegment, ValidationIssue, VldError};
use vld_web::laravel::invalid_input;

fn issue(path: &[PathSegment], message: &str) -> ValidationIssue {
    let mut i = ValidationIssue::new(IssueCode::Custom { code: "x".into() }).with_message(message);
    i.path = path.to_vec();
    i
}

fn f(name: &str) -> PathSegment {
    PathSegment::Field(name.into())
}

#[test]
fn issue_paths_become_dotted_keys() {
    let rows: &[(&[PathSegment], serde_json::Value)] = &[
        (&[], json!({"input": ["m"]})),
        (&[f("a")], json!({"a": ["m"]})),
        (
            &[f("items"), PathSegment::Index(0), f("qty")],
            json!({"items.0.qty": ["m"]}),
        ),
        (&[PathSegment::Index(3)], json!({"3": ["m"]})),
        // A key with a dot reads like a nested path: Laravel's keys can't tell.
        (&[f("a.b")], json!({"a.b": ["m"]})),
    ];
    for (path, want) in rows {
        let err = VldError {
            issues: vec![issue(path, "m")],
        };
        assert_eq!(json!(invalid_input(err).errors()), *want, "{path:?}");
    }
}

#[test]
fn messages_per_field_in_order_without_duplicates() {
    let err = VldError {
        issues: vec![
            issue(&[f("name")], "too short"),
            issue(&[f("name")], "not an email"),
            issue(&[f("name")], "too short"),
            issue(&[f("age")], "too small"),
        ],
    };
    let out = invalid_input(err);
    assert_eq!(
        json!(out.errors()),
        json!({"name": ["too short", "not an email"], "age": ["too small"]})
    );
    assert_eq!(out.form(), "default");
}

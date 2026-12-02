//! # `vld_web::laravel` — Laravel for Rust integration for `vld`
//!
//! vld schemas in [Laravel for Rust](https://docs.rs/laravel-rust) 0.1
//! handlers and validation rules; errors in Laravel's own shapes.
//!
//! | Item | Use |
//! |---|---|
//! | [`VldInput<T>`] | the request body (JSON, form, multipart text fields) validated by vld; last argument |
//! | [`VldQuery<T>`] | the query string validated by vld; any position |
//! | [`VldRequestExt::vld`] | the same as `VldInput` from a `Request` you already took |
//! | [`VldRequestExt::vld_with`] | the same, plus Laravel `Rules` vld can't check (database `unique` / `exists`) |
//! | [`VldRule`] | a vld schema as a Laravel field rule in `#[validate(..)]` / `Rule::custom` |
//! | [`invalid_input`] | `VldError` → Laravel's `InvalidInput` (`?` → 422 / redirect back / Inertia errors) |
//!
//! Invalid input answers as Laravel's own `Valid<T>`: a 422 JSON
//! `{message, errors}` for API / JSON requests, a redirect back with the
//! errors and old input for a browser form, the `errors` prop for Inertia.
//! Error keys are dotted paths (`items.0.qty`); issues at the root go under
//! `input`. Messages are vld's (translate with `vld::i18n::translate_error`
//! before [`invalid_input`]).
//!
//! laravel-rust turns on serde_json's `arbitrary_precision` and
//! `preserve_order` in any build that enables this feature.
//!
//! # Example
//!
//! ```no_run
//! use laravel::routing::Router;
//! use vld_web::laravel::VldInput;
//!
//! vld::schema! {
//!     #[derive(Debug)]
//!     pub struct NewUser {
//!         pub name: String => vld::string().min(2),
//!         pub email: String => vld::string().email(),
//!     }
//! }
//!
//! async fn store(VldInput(user): VldInput<NewUser>) -> String {
//!     format!("Hello, {}", user.name)
//! }
//!
//! fn api(route: &mut Router) {
//!     route.post("/users", store);
//! }
//! ```
//!
//! Guide: <https://s00d.github.io/vld/integrations/web/laravel>

use std::collections::HashMap;
use std::future::Future;

use ::laravel::axum::body::Body;
use ::laravel::axum::extract::{FromRequest, FromRequestParts};
use ::laravel::http::Request;
use ::laravel::validation::{
    Field, InputValue, InvalidInput, RuleError, Rules, ValidationError, ValidationRule,
};
use serde_json::{Map, Value};
use vld::error::{PathSegment, VldError};
use vld::schema::{VldParse, VldSchema, coerce_text, parse_coerced};

use crate::common::query_string_to_json;

/// Laravel's own form fields, never part of the validated input.
const RESERVED: [&str; 3] = ["_token", "_method", "_form"];

/// Position path of a list made from a form's numeric keys (`items`,
/// `rows.1.items`) → the keys as submitted, in index order.
type Keys = HashMap<String, Vec<String>>;

/// Turn a vld error into Laravel's field errors.
///
/// Keys are dotted paths (`items.0.qty`); issues at the root go under
/// `input`. A field keeps every message, in issue order, without
/// duplicates. Use `?` on the result in a handler returning
/// `laravel::Result`; for a page with several forms chain
/// `.for_form("login")`.
///
/// ```no_run
/// use vld_web::laravel::invalid_input;
/// # vld::schema! { pub struct Order { pub qty: i64 => vld::number().int().min(1) } }
/// async fn store(request: laravel::http::Request) -> laravel::Result<String> {
///     let body: serde_json::Value = request.json()?;
///     let order = Order::parse_value(&body).map_err(invalid_input)?; // not `?` alone: that is a 500
///     Ok(format!("{}", order.qty))
/// }
/// ```
pub fn invalid_input(error: VldError) -> InvalidInput {
    invalid_with(&error, &Keys::new())
}

fn invalid_with(error: &VldError, keys: &Keys) -> InvalidInput {
    let mut out = InvalidInput::new();
    for issue in &error.issues {
        let key = field_key(&issue.path, keys);
        let seen = out
            .errors()
            .get(&key)
            .is_some_and(|messages| messages.contains(&issue.message));
        if !seen {
            out.add(key, issue.message.clone());
        }
    }
    out
}

/// The dotted key of an issue path: an index under a list made from a form
/// is printed as the key the form sent (`items.5.sku`).
fn field_key(path: &[PathSegment], keys: &Keys) -> String {
    let segments = field_segments(path, keys);
    if segments.is_empty() {
        "input".to_string()
    } else {
        segments.join(".")
    }
}

/// The segments of [`field_key`]; empty for the root.
fn field_segments(path: &[PathSegment], keys: &Keys) -> Vec<String> {
    let mut segments = Vec::with_capacity(path.len());
    let mut position = String::new();
    for segment in path {
        let (shown, step) = match segment {
            PathSegment::Field(name) => (name.clone(), name.clone()),
            PathSegment::Index(i) => (
                keys.get(&position)
                    .and_then(|submitted| submitted.get(*i))
                    .cloned()
                    .unwrap_or_else(|| i.to_string()),
                i.to_string(),
            ),
        };
        segments.push(shown);
        if !position.is_empty() {
            position.push('.');
        }
        position.push_str(&step);
    }
    segments
}

/// Text input (a form, a query string) as vld sees it: strings coerced by
/// [`coerce_text`], objects whose keys are all list indexes (`items[0]`,
/// `items[5]`) as lists in index order, their keys recorded in `keys`.
fn normalize(value: Value, path: &str, keys: &mut Keys) -> Value {
    let child = |path: &str, step: &str| {
        if path.is_empty() {
            step.to_string()
        } else {
            format!("{path}.{step}")
        }
    };
    match value {
        Value::String(s) => coerce_text(&s),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .enumerate()
                .map(|(i, v)| normalize(v, &child(path, &i.to_string()), keys))
                .collect(),
        ),
        Value::Object(map) if !map.is_empty() && map.keys().all(|k| is_index(k)) => {
            let mut rows: Vec<(u64, String, Value)> = map
                .into_iter()
                .map(|(k, v)| (k.parse().unwrap_or(u64::MAX), k, v))
                .collect();
            rows.sort_by_key(|(n, _, _)| *n);
            let mut submitted = Vec::with_capacity(rows.len());
            let mut items = Vec::with_capacity(rows.len());
            for (i, (_, key, v)) in rows.into_iter().enumerate() {
                items.push(normalize(v, &child(path, &i.to_string()), keys));
                submitted.push(key);
            }
            keys.insert(path.to_string(), submitted);
            Value::Array(items)
        }
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| {
                    let v = normalize(v, &child(path, &k), keys);
                    (k, v)
                })
                .collect(),
        ),
        other => other,
    }
}

/// A canonical non-negative integer: `0`, `5`, not `05` or `-1`.
fn is_index(key: &str) -> bool {
    !key.is_empty()
        && key.bytes().all(|b| b.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'))
        && key.parse::<u64>().is_ok()
}

/// The body validated by a vld schema: JSON, a form, or the text fields of a
/// multipart form. Take it as the handler's **last** argument.
///
/// On invalid input Laravel answers as for its own `Valid<T>`: 422 JSON
/// `{message, errors}` for API / JSON requests, a redirect back with the
/// errors and old input for a browser form, the `errors` prop for Inertia.
/// A JSON body is validated as sent; form fields are text, coerced by the
/// schema (`age=42` is a number for `vld::number()`, `agree=on` is `true`
/// for `vld::boolean()`), and `items[0][sku]` rows become a list.
#[derive(Debug, Clone)]
pub struct VldInput<T>(pub T);

impl<S: Send + Sync, T: VldParse + Send> FromRequest<S> for VldInput<T> {
    type Rejection = ::laravel::Error;

    async fn from_request(
        request: ::laravel::axum::http::Request<Body>,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let request = Request::from_request(request, state).await?;
        Ok(Self(request.vld::<T>()?))
    }
}

/// The query string validated by a vld schema (vld's query rules: `a=1&a=2`
/// and `a[]=1` are lists, values coerced by the schema, checkbox words become
/// booleans). Does not read the body, so it may be any argument. Invalid →
/// 422 with the field errors, as [`VldInput`].
///
/// The raw query string is read: Laravel's input middleware (`TrimStrings`,
/// `ConvertEmptyStringsToNull`) does not apply, and `a[b]=1` is the key `a[b]`.
#[derive(Debug, Clone)]
pub struct VldQuery<T>(pub T);

impl<S: Send + Sync, T: VldParse + Send> FromRequestParts<S> for VldQuery<T> {
    type Rejection = ::laravel::Error;

    async fn from_request_parts(
        parts: &mut ::laravel::axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let value = query_string_to_json(parts.uri.query().unwrap_or(""));
        parse_coerced::<T>(&value)
            .map(Self)
            .map_err(|e| invalid_input(e).into())
    }
}

crate::impl_deref!(VldInput, VldQuery);

/// vld validation of a [`Request`] a handler already took.
pub trait VldRequestExt {
    /// Validate the body as [`VldInput`] does. `Err(Invalid)` holds the
    /// field errors (render the form yourself, or `?` for Laravel's
    /// response); `Err(Failed)` a body that could not be read (400).
    ///
    /// ```no_run
    /// use vld_web::laravel::VldRequestExt;
    /// # vld::schema! { pub struct Post { pub title: String => vld::string().min(1) } }
    /// async fn store(request: laravel::http::Request) -> laravel::Result<String> {
    ///     let post: Post = request.vld()?;
    ///     Ok(format!("{} from {}", post.title, request.ip()))
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// [`ValidationError::Invalid`] when the input does not pass the schema,
    /// [`ValidationError::Failed`] when the body is malformed JSON.
    fn vld<T: VldParse>(&self) -> Result<T, ValidationError>;

    /// Validate the body as [`vld`](Self::vld) does, then with Laravel's
    /// `rules` on the same input: rules vld can't check, such as the
    /// database rules `unique` / `exists` (Laravel's `database` feature).
    ///
    /// The rules run on the input as submitted (form fields as text, form
    /// rows under their submitted keys), without the fields vld already
    /// rejected, so a database rule never queries with a value that failed
    /// the schema. Both error sets come back as one [`InvalidInput`]: vld's
    /// messages first, then Laravel's, under the same dotted keys, without
    /// duplicates. The rules run only on an object body that vld did not
    /// reject as a whole.
    ///
    /// The rules run without the request ([`Rules::validate`]): rules that
    /// read it, such as `unique(..).ignore_user()`, `ignore_route(..)` or
    /// `current_password`, fail with a 500. Pass the id instead:
    /// `.ignore(user.id)`.
    ///
    /// ```no_run
    /// use laravel::validation::{DatabaseRules, Rule, Rules};
    /// use vld_web::laravel::VldRequestExt;
    /// # vld::schema! { pub struct NewUser { pub email: String => vld::string().email() } }
    /// async fn store(request: laravel::http::Request) -> laravel::Result<String> {
    ///     let rules = Rules::new().field("email", [Rule::unique_in::<String>("users", "email")]);
    ///     let user: NewUser = request.vld_with(rules).await?;
    ///     Ok(user.email)
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// [`ValidationError::Invalid`] when the schema or a rule rejects the
    /// input, [`ValidationError::Failed`] when the body is malformed JSON or a
    /// rule could not run (database unavailable, a rule that needs the request).
    fn vld_with<T: VldParse + Send>(
        &self,
        rules: Rules,
    ) -> impl Future<Output = Result<T, ValidationError>> + Send;
}

/// The request's input as vld reads it.
struct Input {
    /// The input as submitted, Laravel's own fields removed.
    raw: Value,
    /// What vld validates: `raw`, or for text input its [`normalize`]d form.
    value: Value,
    /// Form list keys, for error keys.
    keys: Keys,
    /// Text input (a form): parsed with [`parse_coerced`].
    text: bool,
}

impl Input {
    fn read(request: &Request) -> Result<Self, ValidationError> {
        if is_json(request) {
            let mut raw = if request.content().is_some_and(|b| b.is_empty()) {
                Value::Object(Map::new()) // as Laravel's `Valid`: an empty JSON body is `{}`
            } else {
                request.json::<Value>().map_err(ValidationError::Failed)?
            };
            if let Value::Object(map) = &mut raw {
                for k in RESERVED {
                    map.remove(k);
                }
            }
            return Ok(Self {
                value: raw.clone(),
                raw,
                keys: Keys::new(),
                text: false,
            });
        }
        let mut map: Map<String, Value> = request.parse().map_err(ValidationError::Failed)?;
        for k in RESERVED {
            map.remove(k);
        }
        let raw = Value::Object(map);
        let mut keys = Keys::new();
        let value = normalize(raw.clone(), "", &mut keys);
        Ok(Self {
            raw,
            value,
            keys,
            text: true,
        })
    }

    fn parse<T: VldParse>(&self) -> Result<T, VldError> {
        if self.text {
            parse_coerced::<T>(&self.value)
        } else {
            T::vld_parse_value(&self.value)
        }
    }
}

impl VldRequestExt for Request {
    fn vld<T: VldParse>(&self) -> Result<T, ValidationError> {
        let input = Input::read(self)?;
        input
            .parse::<T>()
            .map_err(|e| ValidationError::Invalid(invalid_with(&e, &input.keys)))
    }

    async fn vld_with<T: VldParse + Send>(&self, rules: Rules) -> Result<T, ValidationError> {
        let input = Input::read(self)?;
        let parsed = input.parse::<T>();
        let (mut errors, failed) = match &parsed {
            Ok(_) => (InvalidInput::new(), Vec::new()),
            Err(e) => (
                invalid_with(e, &input.keys),
                e.issues
                    .iter()
                    .map(|i| field_segments(&i.path, &input.keys))
                    .collect::<Vec<_>>(),
            ),
        };
        if let Value::Object(raw) = &input.raw
            && !failed.iter().any(Vec::is_empty)
        {
            let mut checked = raw.clone();
            for path in &failed {
                remove_path(&mut checked, path);
            }
            let failed: Vec<String> = failed.iter().map(|p| p.join(".")).collect();
            match rules.validate(&checked).await {
                Ok(()) => {}
                Err(ValidationError::Invalid(laravel)) => {
                    for (key, messages) in laravel.errors() {
                        if failed.iter().any(|f| under(key, f)) {
                            continue;
                        }
                        for message in messages {
                            let seen = errors
                                .errors()
                                .get(key)
                                .is_some_and(|m| m.contains(message));
                            if !seen {
                                errors.add(key.clone(), message.clone());
                            }
                        }
                    }
                }
                Err(failed) => return Err(failed),
            }
        }
        match parsed {
            Ok(value) if errors.is_empty() => Ok(value),
            _ => Err(ValidationError::Invalid(errors)),
        }
    }
}

/// `key` is `field` or inside it (`items.0` is inside `items`).
fn under(key: &str, field: &str) -> bool {
    key.strip_prefix(field)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Take the value at `path` out of `map` (a list item becomes `null`, so
/// the other items keep their positions).
fn remove_path(map: &mut Map<String, Value>, path: &[String]) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let Some((first, rest)) = parents.split_first() else {
        map.remove(last);
        return;
    };
    let Some(mut node) = map.get_mut(first) else {
        return;
    };
    for step in rest {
        let next = match node {
            Value::Object(m) => m.get_mut(step),
            Value::Array(a) => step.parse::<usize>().ok().and_then(|i| a.get_mut(i)),
            _ => None,
        };
        let Some(next) = next else {
            return;
        };
        node = next;
    }
    match node {
        Value::Object(m) => {
            m.remove(last);
        }
        Value::Array(a) => {
            if let Some(v) = last.parse::<usize>().ok().and_then(|i| a.get_mut(i)) {
                *v = Value::Null;
            }
        }
        _ => {}
    }
}

/// Laravel's rule for a JSON body: `application/json` or any `+json` type.
fn is_json(request: &Request) -> bool {
    let essence = request
        .header("content-type")
        .and_then(|v| v.split(';').next())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    essence == "application/json" || essence.ends_with("+json")
}

/// A vld schema as a Laravel field rule.
///
/// The field's submitted value is validated as JSON **as submitted** (form
/// fields are text: use `.coerce()` on number / boolean schemas). The first
/// issue's message rejects the field; Laravel's `.message(..)` replaces it.
/// Like other custom rules it skips missing / blank / null-on-nullable
/// values. An uploaded file is rejected.
///
/// ```no_run
/// use vld_web::laravel::VldRule;
///
/// #[laravel::input]
/// #[validate(anyone)]
/// struct Payout {
///     #[validate(required, VldRule::new(vld::string().uuid()))]
///     account: String,
///     #[validate(each(VldRule::new(vld::string().uuid())))] // errors at `ids.2`
///     ids: Vec<String>,
///     #[validate(required, VldRule::new(vld::string().min(5)).message("Pick a longer :attribute."))]
///     nick: String,
/// }
/// // In code: Rules::new().field("account", [Rule::required(), Rule::custom(VldRule::new(vld::string().uuid()))])
/// ```
#[derive(Debug, Clone)]
pub struct VldRule<S>(S);

impl<S> VldRule<S> {
    /// A rule validating the field with `schema`.
    pub fn new(schema: S) -> Self {
        Self(schema)
    }
}

impl<S: VldSchema + Send + Sync + 'static> ValidationRule for VldRule<S> {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.map(to_json) else {
            return Ok(());
        };
        let Some(value) = value else {
            return Err(field.reject("The :attribute field must not be a file."));
        };
        match self.0.parse_value(&value) {
            Ok(_) => Ok(()),
            Err(e) => Err(field.reject(e.issues.into_iter().next().map_or_else(
                || "The :attribute field is invalid.".to_string(),
                |i| i.message,
            ))),
        }
    }
}

/// The submitted value as JSON; `None` when it is or holds an uploaded file.
fn to_json(value: &InputValue) -> Option<Value> {
    Some(match value {
        InputValue::Null => Value::Null,
        InputValue::Bool(b) => Value::Bool(*b),
        InputValue::Number(n) => Value::Number(n.clone()),
        InputValue::String(s) => Value::String(s.clone()),
        InputValue::File(_) => return None,
        InputValue::Array(items) => Value::Array(items.iter().map(to_json).collect::<Option<_>>()?),
        InputValue::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| Some((k.clone(), to_json(v)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

/// `use vld_web::laravel::prelude::*;`
pub mod prelude {
    pub use super::{VldInput, VldQuery, VldRequestExt, VldRule, invalid_input};
    pub use vld::prelude::*;
}

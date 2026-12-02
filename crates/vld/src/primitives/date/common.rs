//! [`ZDate`] / [`ZDateTime`] / [`ZTime`], generic over a [`DateBackend`].
//!
//! A backend only provides the concrete types and parsing of an already
//! shape-checked string (see `primitives::iso`); every rule (accepted formats,
//! bounds, past/future, offsets, messages) lives here, so all backends accept
//! exactly the same inputs:
//!
//! - date: `YYYY-MM-DD` (zero-padded, real calendar day);
//! - datetime: `YYYY-MM-DDTHH:MM:SS[.fraction]` (seconds required, 1-9
//!   fraction digits) followed by `Z` or `±HH:MM`; without the offset the input
//!   is *naive* and is accepted only while [`ZDateTime::naive_allowed`] is on;
//! - time of day: `HH:MM:SS[.fraction]` (seconds required, 1-9 fraction
//!   digits, no offset).
//!
//! Datetimes must land, in UTC, within
//! `0000-01-01T00:00:00Z ..= 9999-12-30T22:00:00.999999999Z` — the range all
//! three libraries can represent (`jiff::Timestamp::MAX` is the upper end) —
//! so e.g. `9999-12-31T00:00:00Z` or `0000-01-01T00:30:00+01:00` is
//! `invalid_date` on every backend.

use serde_json::Value;
use std::fmt::Display;
use std::marker::PhantomData;

use crate::error::{DateKind, IssueCode, SizeOrigin, ValidationIssue, VldError, issue_error};
use crate::primitives::iso::{is_valid_iso_date, is_valid_time_of_day, split_datetime};
use crate::schema::VldSchema;

mod sealed {
    pub trait Sealed {}
}
pub(super) use sealed::Sealed;

/// A date library behind [`ZDate`] / [`ZDateTime`]: `vld::chrono::Chrono`,
/// `vld::jiff::Jiff` or `vld::time::Time`. Sealed.
pub trait DateBackend: Sealed {
    /// Calendar date type.
    type Date: Clone + PartialOrd + Display;
    /// UTC instant type.
    type DateTime: Clone + PartialOrd;
    /// Time-of-day type.
    type Time: Clone + PartialOrd + Display;

    /// Parse a shape-checked `YYYY-MM-DD` string.
    fn parse_date(s: &str) -> Option<Self::Date>;
    /// Parse a shape-checked `HH:MM:SS[.frac]` string.
    fn parse_time(s: &str) -> Option<Self::Time>;
    /// Interpret a shape-checked `YYYY-MM-DDTHH:MM:SS[.frac]` at `offset_seconds`, as UTC.
    fn naive_to_utc(naive: &str, offset_seconds: i32) -> Option<Self::DateTime>;
    /// Current UTC date.
    fn today() -> Self::Date;
    /// Current instant.
    fn now() -> Self::DateTime;
    /// RFC 3339 form (messages, JSON Schema).
    fn format_datetime(dt: &Self::DateTime) -> String;
    /// `HH:MM:SS[.frac]` form (messages, JSON Schema).
    fn format_time(t: &Self::Time) -> String {
        t.to_string()
    }
    /// The instant `nanos` nanoseconds after the Unix epoch (within the
    /// common range).
    fn from_unix_nanos(nanos: i128) -> Option<Self::DateTime>;
    /// Nanoseconds since the Unix epoch.
    fn unix_nanos(dt: &Self::DateTime) -> i128;
}

/// `0000-01-01T00:00:00Z` in Unix nanoseconds.
const MIN_UNIX_NANOS: i128 = -62_167_219_200 * 1_000_000_000;
/// `9999-12-30T22:00:00.999999999Z` in Unix nanoseconds.
const MAX_UNIX_NANOS: i128 = 253_402_207_200 * 1_000_000_000 + 999_999_999;

/// Unit of a Unix-timestamp datetime ([`ZDateTime::unix_seconds`] /
/// [`ZDateTime::unix_millis`]).
#[derive(Clone, Copy, PartialEq)]
enum UnixUnit {
    Seconds,
    Millis,
}

impl UnixUnit {
    fn nanos(self) -> i128 {
        match self {
            UnixUnit::Seconds => 1_000_000_000,
            UnixUnit::Millis => 1_000_000,
        }
    }
}

fn parse_date<B: DateBackend>(s: &str) -> Option<B::Date> {
    is_valid_iso_date(s).then(|| B::parse_date(s)).flatten()
}

fn parse_time<B: DateBackend>(s: &str) -> Option<B::Time> {
    is_valid_time_of_day(s).then(|| B::parse_time(s)).flatten()
}

/// Strict datetime parse; `naive_offset` is applied when the input has no offset
/// (`None` = naive input rejected). Returns the UTC instant and the input offset.
fn parse_datetime<B: DateBackend>(
    s: &str,
    naive_offset: Option<i32>,
) -> Option<(B::DateTime, Option<i32>)> {
    let (naive, offset) = split_datetime(s)?;
    let at = offset.or(naive_offset)?;
    if !in_common_range(&naive, at) {
        return None;
    }
    let dt = B::naive_to_utc(&naive, at)?;
    Some((dt, offset))
}

/// Whether `naive` at `offset_seconds` is a UTC instant every backend can
/// represent: `0000-01-01T00:00:00Z ..= 9999-12-30T22:00:00.999999999Z`
/// (the upper end is `jiff::Timestamp::MAX`). Only the first and the last two
/// days of that range need a look, as `|offset| < 24h`.
fn in_common_range(naive: &str, offset_seconds: i32) -> bool {
    // Shape-checked by `split_datetime`: `YYYY-MM-DDTHH:MM:SS...`, all ASCII.
    let num = |r: std::ops::Range<usize>| naive[r].parse::<i32>().unwrap_or(0);
    let secs = num(11..13) * 3600 + num(14..16) * 60 + num(17..19) - offset_seconds;
    match &naive[..10] {
        "0000-01-01" => secs >= 0,
        "9999-12-30" => secs <= 22 * 3600,
        "9999-12-31" => secs <= 22 * 3600 - 86_400,
        _ => true,
    }
}

fn check_offset(offset_seconds: i32) -> i32 {
    if offset_seconds.unsigned_abs() >= 86_400 {
        panic!(
            "Invalid timezone offset seconds: {} (expected range -86399..=86399)",
            offset_seconds
        );
    }
    offset_seconds
}

fn format_offset(offset_seconds: i32) -> String {
    let sign = if offset_seconds >= 0 { '+' } else { '-' };
    let abs = offset_seconds.unsigned_abs();
    format!("{}{:02}:{:02}", sign, abs / 3600, (abs % 3600) / 60)
}

/// A bound: the value, its display form (for messages / JSON Schema) and an
/// optional custom message.
#[derive(Clone)]
struct Bound<T> {
    value: T,
    display: String,
    msg: Option<String>,
}

/// Bounds shared by `ZDate` and `ZDateTime`. Out-of-range values report
/// `TooSmall` / `TooBig` (origin `Date` / `DateTime`, bound as a string);
/// past/future checks report `NotInPast` / `NotInFuture`.
#[derive(Clone)]
struct Bounds<T> {
    min: Option<Bound<T>>,
    max: Option<Bound<T>>,
    /// `Some(custom message)` when the check is on.
    past: Option<Option<String>>,
    future: Option<Option<String>>,
    /// `today_or_after()` / `today_or_before()` (dates only): `Some(custom message)`.
    today_or_after: Option<Option<String>>,
    today_or_before: Option<Option<String>>,
}

impl<T: PartialOrd> Bounds<T> {
    fn new() -> Self {
        Self {
            min: None,
            max: None,
            past: None,
            future: None,
            today_or_after: None,
            today_or_before: None,
        }
    }

    fn set_min(&mut self, value: T, display: String) {
        self.min = Some(Bound {
            value,
            display,
            msg: None,
        });
    }

    fn set_max(&mut self, value: T, display: String) {
        self.max = Some(Bound {
            value,
            display,
            msg: None,
        });
    }

    fn check(&self, v: &T, now: impl FnOnce() -> T, kind: DateKind, value: &Value) -> VldError {
        let origin = match kind {
            DateKind::Date => SizeOrigin::Date,
            DateKind::DateTime => SizeOrigin::DateTime,
            DateKind::Time => SizeOrigin::Time,
        };
        let mut errors = VldError::new();
        let mut push = |code, msg: Option<&String>| {
            errors
                .issues
                .push(ValidationIssue::with_override(code, msg).with_received(value))
        };
        if let Some(min) = self.min.as_ref().filter(|b| *v < b.value) {
            push(
                IssueCode::TooSmall {
                    origin,
                    minimum: Value::String(min.display.clone()),
                    inclusive: true,
                },
                min.msg.as_ref(),
            );
        }
        if let Some(max) = self.max.as_ref().filter(|b| *v > b.value) {
            push(
                IssueCode::TooBig {
                    origin,
                    maximum: Value::String(max.display.clone()),
                    inclusive: true,
                },
                max.msg.as_ref(),
            );
        }
        if self.past.is_some() || self.future.is_some() {
            let now = now();
            if let Some(msg) = self.past.as_ref().filter(|_| *v >= now) {
                push(IssueCode::NotInPast { kind }, msg.as_ref());
            }
            if let Some(msg) = self.future.as_ref().filter(|_| *v <= now) {
                push(IssueCode::NotInFuture { kind }, msg.as_ref());
            }
        }
        errors
    }

    /// `today_or_after` / `today_or_before`: the existing `TooSmall` /
    /// `TooBig` with `today` (shown as `display`) as the bound.
    fn check_today(
        &self,
        v: &T,
        today: impl FnOnce() -> (T, String),
        origin: SizeOrigin,
        value: &Value,
    ) -> Vec<ValidationIssue> {
        if self.today_or_after.is_none() && self.today_or_before.is_none() {
            return Vec::new();
        }
        let (today, display) = today();
        let mut issues = Vec::new();
        if let Some(msg) = self.today_or_after.as_ref().filter(|_| *v < today) {
            let code = IssueCode::TooSmall {
                origin,
                minimum: Value::String(display.clone()),
                inclusive: true,
            };
            issues.push(ValidationIssue::with_override(code, msg.as_ref()).with_received(value));
        }
        if let Some(msg) = self.today_or_before.as_ref().filter(|_| *v > today) {
            let code = IssueCode::TooBig {
                origin,
                maximum: Value::String(display),
                inclusive: true,
            };
            issues.push(ValidationIssue::with_override(code, msg.as_ref()).with_received(value));
        }
        issues
    }

    /// `base` plus `formatMinimum` / `formatMaximum`, `x-past` / `x-future`
    /// and `x-todayOrAfter` / `x-todayOrBefore`.
    #[cfg(feature = "openapi")]
    fn json_schema(&self, mut schema: Value) -> Value {
        if let Some(b) = &self.min {
            schema["formatMinimum"] = serde_json::json!(b.display);
        }
        if let Some(b) = &self.max {
            schema["formatMaximum"] = serde_json::json!(b.display);
        }
        if self.past.is_some() {
            schema["x-past"] = Value::Bool(true);
        }
        if self.future.is_some() {
            schema["x-future"] = Value::Bool(true);
        }
        if self.today_or_after.is_some() {
            schema["x-todayOrAfter"] = Value::Bool(true);
        }
        if self.today_or_before.is_some() {
            schema["x-todayOrBefore"] = Value::Bool(true);
        }
        schema
    }
}

/// Schema for date validation. Parses strict ISO 8601 dates (`YYYY-MM-DD`)
/// into the backend's date type (`chrono::NaiveDate`, `jiff::civil::Date` or
/// `time::Date`).
///
/// Created via `vld::chrono::date()`, `vld::jiff::date()` or `vld::time::date()`
/// (or `vld::date()` when exactly one backend is enabled).
#[derive(Clone)]
pub struct ZDate<B: DateBackend> {
    bounds: Bounds<B::Date>,
    custom_type_error: Option<String>,
    _backend: PhantomData<fn() -> B>,
}

impl<B: DateBackend> ZDate<B> {
    /// Create the schema (the same as its `vld::` constructor function).
    pub fn new() -> Self {
        Self {
            bounds: Bounds::new(),
            custom_type_error: None,
            _backend: PhantomData,
        }
    }

    /// Set a custom error message for type mismatch (non-string input).
    pub fn type_error(mut self, msg: impl Into<String>) -> Self {
        self.custom_type_error = Some(msg.into());
        self
    }

    fn literal(date: &str) -> B::Date {
        parse_date::<B>(date).unwrap_or_else(|| panic!("Invalid date literal: {}", date))
    }

    /// Minimum date (inclusive). Accepts `"YYYY-MM-DD"`; panics on an invalid literal.
    pub fn min(self, date: &str) -> Self {
        self.min_date(Self::literal(date))
    }

    /// Minimum date (inclusive) from a backend date value.
    pub fn min_date(mut self, date: B::Date) -> Self {
        let display = date.to_string();
        self.bounds.set_min(date, display);
        self
    }

    /// Maximum date (inclusive). Accepts `"YYYY-MM-DD"`; panics on an invalid literal.
    pub fn max(self, date: &str) -> Self {
        self.max_date(Self::literal(date))
    }

    /// Maximum date (inclusive) from a backend date value.
    pub fn max_date(mut self, date: B::Date) -> Self {
        let display = date.to_string();
        self.bounds.set_max(date, display);
        self
    }

    /// Date must be in the past (before today, UTC).
    pub fn past(mut self) -> Self {
        self.bounds.past = Some(None);
        self
    }

    /// Date must be in the past (before today), with custom message.
    pub fn past_msg(mut self, msg: impl Into<String>) -> Self {
        self.bounds.past = Some(Some(msg.into()));
        self
    }

    /// Date must be in the future (after today, UTC).
    pub fn future(mut self) -> Self {
        self.bounds.future = Some(None);
        self
    }

    /// Date must be in the future (after today), with custom message.
    pub fn future_msg(mut self, msg: impl Into<String>) -> Self {
        self.bounds.future = Some(Some(msg.into()));
        self
    }

    /// Date must be today or later (UTC): `too_small` (origin `date`) with
    /// today as the minimum; JSON Schema `x-todayOrAfter`. Laravel's
    /// `after_or_equal:today` (`after:today` is [`future`](Self::future)).
    pub fn today_or_after(mut self) -> Self {
        self.bounds.today_or_after = Some(None);
        self
    }

    /// [`today_or_after`](Self::today_or_after) with a custom message.
    pub fn today_or_after_msg(mut self, msg: impl Into<String>) -> Self {
        self.bounds.today_or_after = Some(Some(msg.into()));
        self
    }

    /// Date must be today or earlier (UTC): `too_big` (origin `date`) with
    /// today as the maximum; JSON Schema `x-todayOrBefore`. Laravel's
    /// `before_or_equal:today` (`before:today` is [`past`](Self::past)).
    pub fn today_or_before(mut self) -> Self {
        self.bounds.today_or_before = Some(None);
        self
    }

    /// [`today_or_before`](Self::today_or_before) with a custom message.
    pub fn today_or_before_msg(mut self, msg: impl Into<String>) -> Self {
        self.bounds.today_or_before = Some(Some(msg.into()));
        self
    }
}

impl<B: DateBackend> Default for ZDate<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: DateBackend> VldSchema for ZDate<B> {
    type Output = B::Date;

    fn output_json(&self, o: &B::Date) -> Option<Value> {
        Some(Value::String(o.to_string()))
    }

    fn parse_value(&self, value: &Value) -> Result<B::Date, VldError> {
        let s = value
            .as_str()
            .ok_or_else(|| crate::primitives::type_error(&self.custom_type_error, "date", value))?;
        let date = parse_date::<B>(s).ok_or_else(|| {
            VldError::from_code_with_value(
                IssueCode::InvalidDate {
                    kind: DateKind::Date,
                },
                value,
            )
        })?;
        let mut errors = self.bounds.check(&date, B::today, DateKind::Date, value);
        errors.issues.extend(self.bounds.check_today(
            &date,
            || {
                let today = B::today();
                let display = today.to_string();
                (today, display)
            },
            SizeOrigin::Date,
            value,
        ));
        if errors.is_empty() {
            Ok(date)
        } else {
            Err(errors)
        }
    }
}

/// `{"type": "string", "format": "date"}`; `min`/`max` become
/// `formatMinimum`/`formatMaximum`, `past()`/`future()` `x-past`/`x-future`,
/// `today_or_after()`/`today_or_before()` `x-todayOrAfter`/`x-todayOrBefore`.
#[cfg(feature = "openapi")]
impl<B: DateBackend> crate::openapi::JsonSchema for ZDate<B> {
    fn json_schema(&self) -> Value {
        self.bounds
            .json_schema(serde_json::json!({"type": "string", "format": "date"}))
    }
}

#[cfg(feature = "openapi")]
impl<B: DateBackend> crate::openapi::CollectNestedSchemas for ZDate<B> {}

/// Offset required by [`ZDateTime::timezone_offset_only`].
#[derive(Clone)]
struct RequiredOffset {
    seconds: i32,
    msg: Option<String>,
}

impl RequiredOffset {
    fn error(&self, value: &Value) -> VldError {
        issue_error(
            IssueCode::InvalidTimezoneOffset {
                expected: format_offset(self.seconds),
            },
            self.msg.as_ref(),
            value,
        )
    }
}

/// Schema for datetime validation. Parses strict RFC 3339 datetimes into the
/// backend's UTC instant (`chrono::DateTime<Utc>`, `jiff::Timestamp` or
/// `time::OffsetDateTime` at UTC).
///
/// Created via `vld::chrono::datetime()`, `vld::jiff::datetime()` or
/// `vld::time::datetime()` (or `vld::datetime()` when exactly one backend is
/// enabled).
///
/// Accepts `YYYY-MM-DDTHH:MM:SS[.fraction]` plus `Z` or `±HH:MM`, e.g.
/// `2024-01-15T10:30:00Z`, `2024-01-15T10:30:00+03:00`,
/// `2024-01-15T10:30:00.123Z`. Naive input (no offset) is accepted by default
/// and interpreted in [`naive_timezone_offset`](Self::naive_timezone_offset)
/// (UTC unless set); see [`naive_allowed`](Self::naive_allowed).
#[derive(Clone)]
pub struct ZDateTime<B: DateBackend> {
    bounds: Bounds<B::DateTime>,
    allow_naive: bool,
    naive_offset: i32,
    required_timezone_offset: Option<RequiredOffset>,
    unix: Option<UnixUnit>,
    coerce: bool,
    custom_type_error: Option<String>,
    _backend: PhantomData<fn() -> B>,
}

impl<B: DateBackend> ZDateTime<B> {
    /// Create the schema (the same as its `vld::` constructor function).
    pub fn new() -> Self {
        Self {
            bounds: Bounds::new(),
            allow_naive: true,
            naive_offset: 0,
            required_timezone_offset: None,
            unix: None,
            coerce: false,
            custom_type_error: None,
            _backend: PhantomData,
        }
    }

    /// Set a custom error message for type mismatch (non-string input).
    pub fn type_error(mut self, msg: impl Into<String>) -> Self {
        self.custom_type_error = Some(msg.into());
        self
    }

    /// Read a Unix timestamp in **seconds** (a JSON integer) instead of an
    /// RFC 3339 string.
    ///
    /// The value must land in the common range
    /// (`-62167219200..=253402207200`, i.e. `0000-01-01T00:00:00Z ..=
    /// 9999-12-30T22:00:00Z`), else `invalid_date`; a fraction is `not_int`;
    /// a string is `invalid_type` (`integer`) unless [`coerce`](Self::coerce)
    /// is on. `min` / `max` / `past` / `future` apply as usual; the offset
    /// options do not. JSON Schema: `{"type": "integer", "format":
    /// "unix-time", "minimum": .., "maximum": ..}`.
    ///
    /// ```
    /// use vld::prelude::*;
    ///
    /// let at = vld::jiff::datetime().unix_seconds().min("2000-01-01T00:00:00Z");
    /// assert_eq!(at.parse("1700000000").unwrap().to_string(), "2023-11-14T22:13:20Z");
    /// assert!(at.parse("0").is_err()); // 1970: before `min`
    /// assert!(at.parse(r#""1700000000""#).is_err()); // a string: needs `.coerce()`
    /// ```
    pub fn unix_seconds(mut self) -> Self {
        self.unix = Some(UnixUnit::Seconds);
        self
    }

    /// Like [`unix_seconds`](Self::unix_seconds), in **milliseconds**
    /// (range `-62167219200000..=253402207200999`, format `unix-time-ms`).
    pub fn unix_millis(mut self) -> Self {
        self.unix = Some(UnixUnit::Millis);
        self
    }

    /// With [`unix_seconds`](Self::unix_seconds) / [`unix_millis`](Self::unix_millis):
    /// also accept the timestamp as a string of digits with an optional
    /// leading `-` (`"1700000000"`, from query strings and forms).
    pub fn coerce(mut self) -> Self {
        self.coerce = true;
        self
    }

    /// The instant of a Unix timestamp input.
    fn parse_unix(&self, unit: UnixUnit, value: &Value) -> Result<B::DateTime, VldError> {
        let type_error =
            || crate::primitives::type_error(&self.custom_type_error, "integer", value);
        let n: i128 = match value {
            Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
                (Some(i), _, _) => i.into(),
                (_, Some(u), _) => u.into(),
                (_, _, Some(f)) if f.fract() != 0.0 => {
                    return Err(VldError::from_code_with_value(IssueCode::NotInt, value));
                }
                // Saturating: out of range either way.
                (_, _, Some(f)) => f as i128,
                _ => return Err(type_error()),
            },
            Value::String(s) if self.coerce => {
                let digits = s.strip_prefix('-').unwrap_or(s);
                if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(type_error());
                }
                s.parse::<i128>().unwrap_or(i128::MAX)
            }
            _ => return Err(type_error()),
        };
        n.checked_mul(unit.nanos())
            .filter(|t| (MIN_UNIX_NANOS..=MAX_UNIX_NANOS).contains(t))
            .and_then(B::from_unix_nanos)
            .ok_or_else(|| {
                VldError::from_code_with_value(
                    IssueCode::InvalidDate {
                        kind: DateKind::DateTime,
                    },
                    value,
                )
            })
    }

    fn literal(dt: &str) -> B::DateTime {
        parse_datetime::<B>(dt, None)
            .map(|(dt, _)| dt)
            .unwrap_or_else(|| panic!("Invalid datetime literal: {}", dt))
    }

    /// Minimum datetime (inclusive). Accepts RFC 3339 with offset; panics on an invalid literal.
    pub fn min(self, dt: &str) -> Self {
        self.min_datetime(Self::literal(dt))
    }

    /// Minimum datetime (inclusive) from a backend UTC datetime.
    pub fn min_datetime(mut self, dt: B::DateTime) -> Self {
        let display = B::format_datetime(&dt);
        self.bounds.set_min(dt, display);
        self
    }

    /// Maximum datetime (inclusive). Accepts RFC 3339 with offset; panics on an invalid literal.
    pub fn max(self, dt: &str) -> Self {
        self.max_datetime(Self::literal(dt))
    }

    /// Maximum datetime (inclusive) from a backend UTC datetime.
    pub fn max_datetime(mut self, dt: B::DateTime) -> Self {
        let display = B::format_datetime(&dt);
        self.bounds.set_max(dt, display);
        self
    }

    /// Datetime must be in the past.
    pub fn past(mut self) -> Self {
        self.bounds.past = Some(None);
        self
    }

    /// Datetime must be in the past, with custom message.
    pub fn past_msg(mut self, msg: impl Into<String>) -> Self {
        self.bounds.past = Some(Some(msg.into()));
        self
    }

    /// Datetime must be in the future.
    pub fn future(mut self) -> Self {
        self.bounds.future = Some(None);
        self
    }

    /// Datetime must be in the future, with custom message.
    pub fn future_msg(mut self, msg: impl Into<String>) -> Self {
        self.bounds.future = Some(Some(msg.into()));
        self
    }

    /// Allow or disallow naive datetime input without timezone.
    ///
    /// Default is `true` for backward compatibility. Ignored (naive input is
    /// always rejected) once [`timezone_offset_only`](Self::timezone_offset_only) is set.
    pub fn naive_allowed(mut self, allowed: bool) -> Self {
        self.allow_naive = allowed;
        self
    }

    /// Strict mode: require timezone in datetime input (RFC 3339).
    pub fn with_timezone_only(self) -> Self {
        self.naive_allowed(false)
    }

    /// Interpret naive datetimes (`YYYY-MM-DDTHH:MM:SS`) in the provided timezone offset.
    ///
    /// The parsed output is still normalized to UTC.
    ///
    /// # Panics
    /// If `|offset_seconds| >= 86400`.
    pub fn naive_timezone_offset(mut self, offset_seconds: i32) -> Self {
        self.naive_offset = check_offset(offset_seconds);
        self
    }

    /// Require the input to carry an explicit offset equal to `offset_seconds`.
    ///
    /// Naive input (no offset) is rejected as well — the offset cannot be
    /// verified — regardless of [`naive_allowed`](Self::naive_allowed).
    ///
    /// # Panics
    /// If `|offset_seconds| >= 86400`.
    pub fn timezone_offset_only(mut self, offset_seconds: i32) -> Self {
        self.required_timezone_offset = Some(RequiredOffset {
            seconds: check_offset(offset_seconds),
            msg: None,
        });
        self
    }

    /// Same as [`timezone_offset_only`](Self::timezone_offset_only), with custom message.
    pub fn timezone_offset_only_msg(mut self, offset_seconds: i32, msg: impl Into<String>) -> Self {
        self.required_timezone_offset = Some(RequiredOffset {
            seconds: check_offset(offset_seconds),
            msg: Some(msg.into()),
        });
        self
    }
}

impl<B: DateBackend> Default for ZDateTime<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: DateBackend> VldSchema for ZDateTime<B> {
    type Output = B::DateTime;

    fn output_json(&self, o: &B::DateTime) -> Option<Value> {
        Some(match self.unix {
            Some(unit) => {
                let n = B::unix_nanos(o).div_euclid(unit.nanos());
                i64::try_from(n).map_or(Value::Null, Value::from)
            }
            None => Value::String(B::format_datetime(o)),
        })
    }

    fn parse_value(&self, value: &Value) -> Result<B::DateTime, VldError> {
        if let Some(unit) = self.unix {
            let dt = self.parse_unix(unit, value)?;
            let errors = self.bounds.check(&dt, B::now, DateKind::DateTime, value);
            return if errors.is_empty() {
                Ok(dt)
            } else {
                Err(errors)
            };
        }
        let s = value.as_str().ok_or_else(|| {
            crate::primitives::type_error(&self.custom_type_error, "datetime", value)
        })?;

        let naive_offset = (self.allow_naive && self.required_timezone_offset.is_none())
            .then_some(self.naive_offset);
        let (dt, offset) = parse_datetime::<B>(s, naive_offset).ok_or_else(|| {
            // A well-formed naive input rejected only because of the offset rule.
            if let (Some(required), Some((_, None))) =
                (&self.required_timezone_offset, split_datetime(s))
            {
                return required.error(value);
            }
            VldError::from_code_with_value(
                IssueCode::InvalidDate {
                    kind: DateKind::DateTime,
                },
                value,
            )
        })?;

        if let Some(required) = &self.required_timezone_offset
            && offset != Some(required.seconds)
        {
            return Err(required.error(value));
        }

        let errors = self.bounds.check(&dt, B::now, DateKind::DateTime, value);
        if errors.is_empty() {
            Ok(dt)
        } else {
            Err(errors)
        }
    }
}

/// `{"type": "string", "format": "date-time"}` when an offset is required
/// ([`with_timezone_only`](ZDateTime::with_timezone_only),
/// [`timezone_offset_only`](ZDateTime::timezone_offset_only)). By default naive
/// input is accepted too, which `date-time` forbids, so the schema is
/// `{"type": "string", "anyOf": [{"format": "date-time"}, {"pattern": <naive>}]}`.
/// `min`/`max` become `formatMinimum`/`formatMaximum`, `past()`/`future()`
/// `x-past`/`x-future`.
#[cfg(feature = "openapi")]
impl<B: DateBackend> crate::openapi::JsonSchema for ZDateTime<B> {
    fn json_schema(&self) -> Value {
        if let Some(unit) = self.unix {
            return self.unix_json_schema(unit);
        }
        let base = if self.allow_naive && self.required_timezone_offset.is_none() {
            serde_json::json!({
                "type": "string",
                "anyOf": [
                    {"format": "date-time"},
                    {"format": "naive-date-time", "pattern": NAIVE_DATETIME_PATTERN},
                ],
            })
        } else {
            serde_json::json!({"type": "string", "format": "date-time"})
        };
        self.bounds.json_schema(base)
    }
}

#[cfg(feature = "openapi")]
impl<B: DateBackend> ZDateTime<B> {
    /// `{"type": "integer", "format": "unix-time" | "unix-time-ms",
    /// "minimum": .., "maximum": ..}` (the common range intersected with
    /// `min` / `max`) plus `x-past` / `x-future`.
    fn unix_json_schema(&self, unit: UnixUnit) -> Value {
        let u = unit.nanos();
        let ceil = |n: i128| -(-n).div_euclid(u);
        let lo = self.bounds.min.as_ref().map_or(MIN_UNIX_NANOS, |b| {
            B::unix_nanos(&b.value).max(MIN_UNIX_NANOS)
        });
        let hi = self.bounds.max.as_ref().map_or(MAX_UNIX_NANOS, |b| {
            B::unix_nanos(&b.value).min(MAX_UNIX_NANOS)
        });
        let (format, what) = match unit {
            UnixUnit::Seconds => ("unix-time", "seconds"),
            UnixUnit::Millis => ("unix-time-ms", "milliseconds"),
        };
        let int = |n: i128| i64::try_from(n).map_or(Value::Null, Value::from);
        let mut schema = serde_json::json!({
            "type": "integer",
            "format": format,
            "description": format!("Unix timestamp in {}", what),
            "minimum": int(ceil(lo)),
            "maximum": int(hi.div_euclid(u)),
        });
        if self.bounds.past.is_some() {
            schema["x-past"] = Value::Bool(true);
        }
        if self.bounds.future.is_some() {
            schema["x-future"] = Value::Bool(true);
        }
        schema
    }
}

/// Naive `YYYY-MM-DDTHH:MM:SS[.frac]` (the calendar is checked by the parser).
#[cfg(feature = "openapi")]
const NAIVE_DATETIME_PATTERN: &str =
    r"^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])[Tt]([01]\d|2[0-3]):[0-5]\d:[0-5]\d(\.\d{1,9})?$";

/// `HH:MM:SS[.frac]` with field ranges checked.
#[cfg(feature = "openapi")]
const TIME_OF_DAY_PATTERN: &str = r"^([01]\d|2[0-3]):[0-5]\d:[0-5]\d(\.\d{1,9})?$";

#[cfg(feature = "openapi")]
impl<B: DateBackend> crate::openapi::CollectNestedSchemas for ZDateTime<B> {}

/// Schema for a time of day: `HH:MM:SS[.fraction]` (no offset) into the
/// backend's time type (`chrono::NaiveTime`, `jiff::civil::Time` or
/// `time::Time`).
///
/// Created via `vld::chrono::time()`, `vld::jiff::time()` or `vld::time::time()`
/// (or `vld::time_of_day()` when exactly one backend is enabled). Malformed
/// input fails with `invalid_date` (kind `time`); bounds with `too_small` /
/// `too_big` (origin `time`). JSON Schema: a `pattern` for `HH:MM:SS[.frac]`
/// (`format: time` would require an offset).
#[derive(Clone)]
pub struct ZTime<B: DateBackend> {
    bounds: Bounds<B::Time>,
    custom_type_error: Option<String>,
    _backend: PhantomData<fn() -> B>,
}

impl<B: DateBackend> ZTime<B> {
    /// Create the schema (the same as its `vld::` constructor function).
    pub fn new() -> Self {
        Self {
            bounds: Bounds::new(),
            custom_type_error: None,
            _backend: PhantomData,
        }
    }

    /// Set a custom error message for type mismatch (non-string input).
    pub fn type_error(mut self, msg: impl Into<String>) -> Self {
        self.custom_type_error = Some(msg.into());
        self
    }

    fn literal(time: &str) -> B::Time {
        parse_time::<B>(time).unwrap_or_else(|| panic!("Invalid time literal: {}", time))
    }

    /// Earliest time (inclusive). Accepts `"HH:MM:SS[.frac]"`; panics on an invalid literal.
    pub fn min(mut self, time: &str) -> Self {
        self.bounds.set_min(Self::literal(time), time.to_string());
        self
    }

    /// Earliest time (inclusive) from a backend time value.
    pub fn min_time(mut self, time: B::Time) -> Self {
        let display = B::format_time(&time);
        self.bounds.set_min(time, display);
        self
    }

    /// Latest time (inclusive). Accepts `"HH:MM:SS[.frac]"`; panics on an invalid literal.
    pub fn max(mut self, time: &str) -> Self {
        self.bounds.set_max(Self::literal(time), time.to_string());
        self
    }

    /// Latest time (inclusive) from a backend time value.
    pub fn max_time(mut self, time: B::Time) -> Self {
        let display = B::format_time(&time);
        self.bounds.set_max(time, display);
        self
    }
}

impl<B: DateBackend> Default for ZTime<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: DateBackend> VldSchema for ZTime<B> {
    type Output = B::Time;

    fn output_json(&self, o: &B::Time) -> Option<Value> {
        Some(Value::String(B::format_time(o)))
    }

    fn parse_value(&self, value: &Value) -> Result<B::Time, VldError> {
        let s = value
            .as_str()
            .ok_or_else(|| crate::primitives::type_error(&self.custom_type_error, "time", value))?;
        let time = parse_time::<B>(s).ok_or_else(|| {
            VldError::from_code_with_value(
                IssueCode::InvalidDate {
                    kind: DateKind::Time,
                },
                value,
            )
        })?;
        // No past/future checks for a time of day, so `now` is never called.
        let errors = self
            .bounds
            .check(&time, || time.clone(), DateKind::Time, value);
        if errors.is_empty() {
            Ok(time)
        } else {
            Err(errors)
        }
    }
}

/// `{"type": "string", "format": "partial-time", "pattern": ...}` — RFC 3339
/// `partial-time` (not `format: time`, which requires an offset; validators
/// ignore the unknown format and use the pattern); `min`/`max` become
/// `formatMinimum`/`formatMaximum`.
#[cfg(feature = "openapi")]
impl<B: DateBackend> crate::openapi::JsonSchema for ZTime<B> {
    fn json_schema(&self) -> Value {
        self.bounds.json_schema(serde_json::json!({
            "type": "string",
            "format": "partial-time",
            "pattern": TIME_OF_DAY_PATTERN,
        }))
    }
}

#[cfg(feature = "openapi")]
impl<B: DateBackend> crate::openapi::CollectNestedSchemas for ZTime<B> {}

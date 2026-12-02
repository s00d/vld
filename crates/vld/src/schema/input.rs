use serde_json::Value;
use std::borrow::Cow;

use crate::error::{IssueCode, VldError};

/// Trait for types that can be used as input to schema parsing.
///
/// Implemented for JSON strings (`str`, `String`), raw bytes (`[u8]`), file
/// paths (`Path`, `PathBuf`) and `serde_json::Value` (borrowed, never cloned).
pub trait VldInput {
    /// The input as a JSON value: borrowed when it already is one, parsed otherwise.
    fn to_json_value(&self) -> Result<Cow<'_, Value>, VldError>;
}

impl VldInput for Value {
    fn to_json_value(&self) -> Result<Cow<'_, Value>, VldError> {
        Ok(Cow::Borrowed(self))
    }
}

/// Object keys serde_json reserves for itself: with its `arbitrary_precision`
/// (`raw_value`) feature on, `{"<key>": "5"}` deserializes to the number 5.
const RESERVED_KEYS: [&str; 2] = [
    "$serde_json::private::Number",
    "$serde_json::private::RawValue",
];

/// `true` when this build's serde_json turns a reserved-key object into
/// something else (`arbitrary_precision` / `raw_value` on in any crate).
fn reserved_keys_active() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| {
        RESERVED_KEYS.iter().any(|k| {
            serde_json::from_str::<Value>(&format!(r#"{{"{k}":"0"}}"#))
                .map_or(true, |v| !v.is_object())
        })
    })
}

/// The first object key in `json` (valid JSON text) that is a reserved key,
/// escaped spellings (`"$serde_json::…"`) included.
fn reserved_key(json: &[u8]) -> Option<&'static str> {
    let mut i = 0;
    while let Some(off) = json[i..].iter().position(|&b| b == b'"') {
        let start = i + off;
        let mut end = start + 1;
        while end < json.len() && json[end] != b'"' {
            end += if json[end] == b'\\' { 2 } else { 1 };
        }
        if end >= json.len() {
            return None;
        }
        i = end + 1;
        let is_key = json[i..].iter().find(|b| !b.is_ascii_whitespace()) == Some(&b':');
        if !is_key {
            continue;
        }
        let literal = &json[start..i];
        let key: Cow<'_, [u8]> = if literal.contains(&b'\\') {
            match serde_json::from_slice::<String>(literal) {
                Ok(k) => Cow::Owned(k.into_bytes()),
                Err(_) => continue,
            }
        } else {
            Cow::Borrowed(&literal[1..literal.len() - 1])
        };
        if let Some(k) = RESERVED_KEYS.iter().find(|k| k.as_bytes() == &*key) {
            return Some(k);
        }
    }
    None
}

/// Parse untrusted JSON text into a [`Value`] like `serde_json::from_slice`,
/// but reject serde_json's private object keys (`$serde_json::private::Number`,
/// `$serde_json::private::RawValue`) when any crate in the build enables
/// serde_json's `arbitrary_precision` / `raw_value` feature: there
/// `{"$serde_json::private::Number":"5"}` becomes the number 5 and passes
/// `vld::number()`. Without those features it is `serde_json::from_slice`.
pub fn json_from_slice(json: &[u8]) -> Result<Value, serde_json::Error> {
    let value = serde_json::from_slice(json)?;
    if reserved_keys_active()
        && let Some(key) = reserved_key(json)
    {
        return Err(serde::de::Error::custom(format!("reserved key `{key}`")));
    }
    Ok(value)
}

/// [`json_from_slice`] for a `&str`.
pub fn json_from_str(json: &str) -> Result<Value, serde_json::Error> {
    json_from_slice(json.as_bytes())
}

fn invalid_json(e: serde_json::Error) -> VldError {
    VldError::single(IssueCode::ParseError, format!("Invalid JSON: {}", e))
}

impl VldInput for str {
    fn to_json_value(&self) -> Result<Cow<'_, Value>, VldError> {
        json_from_str(self).map(Cow::Owned).map_err(invalid_json)
    }
}

impl VldInput for String {
    fn to_json_value(&self) -> Result<Cow<'_, Value>, VldError> {
        self.as_str().to_json_value()
    }
}

impl VldInput for [u8] {
    fn to_json_value(&self) -> Result<Cow<'_, Value>, VldError> {
        json_from_slice(self).map(Cow::Owned).map_err(invalid_json)
    }
}

impl VldInput for std::path::Path {
    fn to_json_value(&self) -> Result<Cow<'_, Value>, VldError> {
        let content = std::fs::read_to_string(self).map_err(|e| {
            VldError::single(IssueCode::IoError, format!("Failed to read file: {}", e))
        })?;
        json_from_str(&content)
            .map(Cow::Owned)
            .map_err(invalid_json)
    }
}

impl VldInput for std::path::PathBuf {
    fn to_json_value(&self) -> Result<Cow<'_, Value>, VldError> {
        self.as_path().to_json_value()
    }
}

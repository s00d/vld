//! [`IssueCode`] and the small enums it carries.

use serde_json::Value;
use std::borrow::Cow;

/// What a size / range bound (`TooSmall`, `TooBig`, `InvalidLength`) was
/// measured on. Selects the message template (`too_small.<origin>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SizeOrigin {
    /// String length in characters.
    String,
    /// Numeric value (`ZNumber`, `ZInt`, byte values).
    Number,
    /// Arbitrary-precision decimal value (bound is a string).
    Decimal,
    /// Array length.
    Array,
    /// Tuple length.
    Tuple,
    /// Number of unique set elements.
    Set,
    /// Number of record keys.
    Record,
    /// Number of object keys.
    Object,
    /// Decoded byte length.
    Bytes,
    /// Calendar date (bound is a `YYYY-MM-DD` string).
    Date,
    /// Datetime (bound is an RFC 3339 string).
    #[serde(rename = "datetime")]
    DateTime,
    /// Time of day (bound is an `HH:MM:SS[.frac]` string).
    Time,
    /// Duration in seconds.
    Duration,
    /// File size in bytes.
    File,
    /// Image width in pixels.
    ImageWidth,
    /// Image height in pixels.
    ImageHeight,
    /// Socket address port.
    Port,
    /// Number of array items equal to the `contains(...)` value.
    Contains,
    /// Digits after a decimal's point (`decimal().max_scale(n)` / `.scale(n)`, `money()`).
    Scale,
    /// Significant digits of a decimal (`decimal().max_precision(p)`).
    Precision,
    /// Decimal digits of an integer's absolute value (`min_digits` / `max_digits`; `0` has one).
    Digits,
}

impl SizeOrigin {
    /// Stable snake_case key (`"string"`, `"datetime"`, `"image_width"`, …).
    pub fn key(&self) -> &'static str {
        match self {
            SizeOrigin::String => "string",
            SizeOrigin::Number => "number",
            SizeOrigin::Decimal => "decimal",
            SizeOrigin::Array => "array",
            SizeOrigin::Tuple => "tuple",
            SizeOrigin::Set => "set",
            SizeOrigin::Record => "record",
            SizeOrigin::Object => "object",
            SizeOrigin::Bytes => "bytes",
            SizeOrigin::Date => "date",
            SizeOrigin::DateTime => "datetime",
            SizeOrigin::Time => "time",
            SizeOrigin::Duration => "duration",
            SizeOrigin::File => "file",
            SizeOrigin::ImageWidth => "image_width",
            SizeOrigin::ImageHeight => "image_height",
            SizeOrigin::Port => "port",
            SizeOrigin::Contains => "contains",
            SizeOrigin::Scale => "scale",
            SizeOrigin::Precision => "precision",
            SizeOrigin::Digits => "digits",
        }
    }
}

/// Date, datetime or time of day, for the date-specific issue codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DateKind {
    /// Calendar date (`YYYY-MM-DD`).
    Date,
    /// Date and time (RFC 3339).
    #[serde(rename = "datetime")]
    DateTime,
    /// Time of day (`HH:MM:SS[.frac]`).
    Time,
}

impl DateKind {
    /// `"date"`, `"datetime"` or `"time"`.
    pub fn key(&self) -> &'static str {
        match self {
            DateKind::Date => "date",
            DateKind::DateTime => "datetime",
            DateKind::Time => "time",
        }
    }
}

/// Non-string-schema value formats reported by [`IssueCode::InvalidFormat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FormatKind {
    /// Arbitrary-precision decimal (`vld::decimal()`).
    Decimal,
    /// IPv4 or IPv6 network in CIDR notation.
    IpNetwork,
    /// IPv4 network in CIDR notation.
    Ipv4Network,
    /// IPv6 network in CIDR notation.
    Ipv6Network,
    /// `host:port` socket address.
    SocketAddr,
    /// Standard base64 bytes.
    Base64,
    /// URL-safe base64 bytes.
    Base64Url,
    /// Hex-encoded bytes.
    Hex,
    /// Image data whose header could not be read.
    Image,
    /// A `FromStr` parse failed ([`vld::from_str()`](crate::from_str)).
    FromStr,
    /// An ISO 8601 duration with years or months (not a fixed length).
    DurationCalendarUnit,
}

impl FormatKind {
    /// Stable snake_case key.
    pub fn key(&self) -> &'static str {
        match self {
            FormatKind::Decimal => "decimal",
            FormatKind::IpNetwork => "ip_network",
            FormatKind::Ipv4Network => "ipv4_network",
            FormatKind::Ipv6Network => "ipv6_network",
            FormatKind::SocketAddr => "socket_addr",
            FormatKind::Base64 => "base64",
            FormatKind::Base64Url => "base64url",
            FormatKind::Hex => "hex",
            FormatKind::Image => "image",
            FormatKind::FromStr => "from_str",
            FormatKind::DurationCalendarUnit => "duration_calendar_unit",
        }
    }
}

/// Which file type property a file-type issue refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileTypeKind {
    /// File name extension (`.png`).
    Extension,
    /// Declared media type (`image/png`).
    MediaType,
    /// Type detected from the file's magic bytes.
    MagicType,
}

impl FileTypeKind {
    /// Stable snake_case key.
    pub fn key(&self) -> &'static str {
        match self {
            FileTypeKind::Extension => "extension",
            FileTypeKind::MediaType => "media_type",
            FileTypeKind::MagicType => "magic_type",
        }
    }

    /// Human-readable label used in messages (`"media type"`).
    pub fn label(&self) -> &'static str {
        match self {
            FileTypeKind::Extension => "extension",
            FileTypeKind::MediaType => "media type",
            FileTypeKind::MagicType => "magic type",
        }
    }
}

/// Why a cryptocurrency address was rejected ([`IssueCode::InvalidCryptoAddress`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CryptoAddressReason {
    /// Characters outside the encoding's alphabet, or undecodable data.
    Encoding,
    /// Wrong character or decoded byte length.
    Length,
    /// Wrong version byte, hrp, prefix or header.
    Prefix,
    /// Checksum mismatch (Base58Check, bech32 polymod, EIP-55 case, …).
    Checksum,
    /// Mixed case in a case-insensitive encoding (bech32, CashAddr).
    Case,
    /// A testnet address where mainnet is required, or the reverse.
    Network,
    /// An address kind that is not allowed.
    Kind,
}

impl CryptoAddressReason {
    /// Stable snake_case key (`"checksum"`, `"length"`, …).
    pub fn key(&self) -> &'static str {
        match self {
            CryptoAddressReason::Encoding => "encoding",
            CryptoAddressReason::Length => "length",
            CryptoAddressReason::Prefix => "prefix",
            CryptoAddressReason::Checksum => "checksum",
            CryptoAddressReason::Case => "case",
            CryptoAddressReason::Network => "network",
            CryptoAddressReason::Kind => "kind",
        }
    }
}

/// When a presence rule of [`ObjectRules`](crate::object::ObjectRules)
/// applies; carried by the presence codes ([`IssueCode::Required`], …) and
/// selecting their template sub-key ([`key`](Self::key)).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Condition {
    /// Always (`prohibited`, `present`, `missing`; no sub-key).
    Always,
    /// When `field` matches one of `values` (`*_if`).
    If {
        /// The other field (dotted JSON path).
        field: String,
        /// The values that trigger the rule.
        values: Vec<Value>,
    },
    /// Unless `field` matches one of `values` (`*_unless`).
    Unless {
        /// The other field (dotted JSON path).
        field: String,
        /// The values that switch the rule off.
        values: Vec<Value>,
    },
    /// When any of `fields` is non-empty (`*_with`).
    With {
        /// The other fields.
        fields: Vec<String>,
    },
    /// When all of `fields` are non-empty (`*_with_all`).
    WithAll {
        /// The other fields.
        fields: Vec<String>,
    },
    /// When any of `fields` is empty (`*_without`).
    Without {
        /// The other fields.
        fields: Vec<String>,
    },
    /// When all of `fields` are empty (`*_without_all`).
    WithoutAll {
        /// The other fields.
        fields: Vec<String>,
    },
    /// When `field` is accepted (`*_if_accepted`).
    IfAccepted {
        /// The other field.
        field: String,
    },
    /// When `field` is declined (`*_if_declined`).
    IfDeclined {
        /// The other field.
        field: String,
    },
}

impl Condition {
    /// Template sub-key (`"if"`, `"with_all"`, …); `None` for `Always`
    /// and for an `If` without values (hidden by
    /// [`redact()`](crate::schema::VldSchema::redact)).
    pub fn key(&self) -> Option<&'static str> {
        match self {
            Condition::Always => None,
            Condition::If { values, .. } if values.is_empty() => None,
            Condition::If { .. } => Some("if"),
            Condition::Unless { .. } => Some("unless"),
            Condition::With { .. } => Some("with"),
            Condition::WithAll { .. } => Some("with_all"),
            Condition::Without { .. } => Some("without"),
            Condition::WithoutAll { .. } => Some("without_all"),
            Condition::IfAccepted { .. } => Some("if_accepted"),
            Condition::IfDeclined { .. } => Some("if_declined"),
        }
    }

    fn param(&self, name: &str) -> Option<Cow<'_, str>> {
        use Condition::*;
        match (self, name) {
            (If { field, .. } | Unless { field, .. }, "field")
            | (IfAccepted { field } | IfDeclined { field }, "field") => Some(Cow::Borrowed(field)),
            (If { values, .. } | Unless { values, .. }, "values") => {
                Some(Cow::Owned(join(values, display_value)))
            }
            (
                With { fields } | WithAll { fields } | Without { fields } | WithoutAll { fields },
                "fields",
            ) => Some(Cow::Owned(fields.join(", "))),
            _ => None,
        }
    }
}

/// The comparison of [`IssueCode::FieldCompare`] (`ObjectRules::same`, `gt`,
/// `after`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CompareOp {
    /// Equal to the other field.
    Same,
    /// Different from the other field.
    Different,
    /// Equal to `<field>_confirmation`.
    Confirmed,
    /// Numerically greater.
    Gt,
    /// Numerically greater or equal.
    Gte,
    /// Numerically less.
    Lt,
    /// Numerically less or equal.
    Lte,
    /// A later date / moment.
    After,
    /// The same or a later date / moment.
    AfterOrEqual,
    /// An earlier date / moment.
    Before,
    /// The same or an earlier date / moment.
    BeforeOrEqual,
    /// The same date / moment.
    DateEquals,
}

impl CompareOp {
    /// Stable snake_case key, the Laravel rule name (`"same"`, `"after_or_equal"`, …).
    pub fn key(&self) -> &'static str {
        match self {
            CompareOp::Same => "same",
            CompareOp::Different => "different",
            CompareOp::Confirmed => "confirmed",
            CompareOp::Gt => "gt",
            CompareOp::Gte => "gte",
            CompareOp::Lt => "lt",
            CompareOp::Lte => "lte",
            CompareOp::After => "after",
            CompareOp::AfterOrEqual => "after_or_equal",
            CompareOp::Before => "before",
            CompareOp::BeforeOrEqual => "before_or_equal",
            CompareOp::DateEquals => "date_equals",
        }
    }
}

/// Type of string validation that failed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub enum StringValidation {
    /// Email address.
    Email,
    /// `http` / `https` URL.
    Url,
    /// URL whose host is not loopback, private or link-local (`url_strict()`).
    UrlStrict,
    /// Any absolute URI.
    Uri,
    /// UUID of any version.
    Uuid,
    /// Version 1 UUID.
    UuidV1,
    /// Version 4 UUID.
    UuidV4,
    /// Version 7 UUID.
    UuidV7,
    /// IPv4 or IPv6 address.
    Ip,
    /// Lowercase slug (`a-z`, `0-9`, `-`).
    Slug,
    /// CSS hex color.
    Color,
    /// Active ISO 4217 currency code (`currency_code()`).
    Currency,
    /// ISO 3166-1 alpha-2 country code.
    CountryCode,
    /// BCP 47 locale tag.
    Locale,
    /// Cron expression.
    Cron,
    /// Custom regular expression.
    Regex,
    /// Starts with `prefix`.
    StartsWith {
        /// Required prefix.
        prefix: String,
    },
    /// Ends with `suffix`.
    EndsWith {
        /// Required suffix.
        suffix: String,
    },
    /// Contains `substring`.
    Contains {
        /// Required substring.
        substring: String,
    },
    /// IPv4 address.
    Ipv4,
    /// IPv6 address.
    Ipv6,
    /// IP network in CIDR notation.
    Cidr,
    /// MAC address.
    Mac,
    /// Hexadecimal string.
    Hex,
    /// Credit card number (Luhn check).
    CreditCard,
    /// Phone number.
    Phone,
    /// Phone number in E.164 format.
    PhoneE164,
    /// Semantic version (`MAJOR.MINOR.PATCH`).
    Semver,
    /// Semantic version with optional pre-release and build metadata.
    SemverFull,
    /// JSON Web Token (three base64url parts).
    Jwt,
    /// ASCII-only text.
    Ascii,
    /// Letters only.
    Alpha,
    /// Letters and digits only.
    Alphanumeric,
    /// No uppercase letters.
    Lowercase,
    /// No lowercase letters.
    Uppercase,
    /// Standard base64.
    Base64,
    /// URL-safe base64.
    Base64Url,
    /// Valid JSON text.
    Json,
    /// ISO 8601 date (`YYYY-MM-DD`).
    IsoDate,
    /// ISO 8601 datetime.
    IsoDatetime,
    /// ISO 8601 time of day.
    IsoTime,
    /// DNS hostname.
    Hostname,
    /// CUID2 identifier.
    Cuid2,
    /// ULID identifier.
    Ulid,
    /// Nano ID.
    Nanoid,
    /// Emoji only.
    Emoji,
    /// Assigned ISO 3166-1 alpha-2 country code (`country()`).
    Country,
    /// Assigned ISO 3166-1 alpha-3 country code.
    CountryAlpha3,
    /// IBAN (registry length + mod-97).
    Iban,
    /// BIC / SWIFT code.
    Bic,
    /// ISBN-10 / ISBN-13.
    Isbn,
    /// EAN / GTIN.
    Ean,
    /// Vehicle identification number.
    Vin,
    /// IANA time zone name.
    Timezone,
    /// Media (MIME) type.
    Mime,
    /// MongoDB ObjectId.
    ObjectId,
    /// The value is not a valid regular expression (`regex_syntax()`).
    RegexSyntax,
    /// Mixes scripts (`single_script()`).
    SingleScript,
    /// Password without a lowercase letter.
    PasswordLowercase,
    /// Password without an uppercase letter.
    PasswordUppercase,
    /// Password without a digit.
    PasswordDigit,
    /// Password without a symbol (neither letter, digit nor whitespace).
    PasswordSymbol,
    /// Password repeats one character more than `max_repeat` times in a row.
    PasswordRepeat {
        /// Longest allowed run of one character.
        max_repeat: usize,
    },
    /// Password strength estimate below `min_score` (zxcvbn, 0-4).
    PasswordStrength {
        /// Required zxcvbn score.
        min_score: u8,
    },
    /// Unicode letters only (`alpha_unicode()`, `char::is_alphabetic`).
    AlphaUnicode,
    /// Unicode letters and digits only (`alphanumeric_unicode()`).
    AlphanumericUnicode,
    /// ASCII letters, digits, `-` and `_` only (`alpha_dash()`).
    AlphaDash,
    /// Unicode letters, digits, `-` and `_` only (`alpha_dash_unicode()`).
    AlphaDashUnicode,
    /// ASCII digits only (`only_digits()`, `digits(n)`).
    Digits,
    /// UUID of one version (`uuid_version(v)`).
    UuidVersion {
        /// Required version nibble (1-8).
        version: u8,
    },
    /// Date in a strftime format (`date_format(fmt)`).
    DateFormat {
        /// The strftime format (`%Y-%m-%d`).
        format: String,
    },
    /// Starts with a forbidden `prefix` (`not_starts_with()`).
    NotStartsWith {
        /// Forbidden prefix.
        prefix: String,
    },
    /// Ends with a forbidden `suffix` (`not_ends_with()`).
    NotEndsWith {
        /// Forbidden suffix.
        suffix: String,
    },
    /// Matches a forbidden regular expression (`not_pattern()`).
    NotRegex,
    /// Password without a letter (`require_letter()`).
    PasswordLetter,
}

impl StringValidation {
    /// Stable snake_case key (`invalid_string.<key>` message template).
    pub fn key(&self) -> &'static str {
        use StringValidation::*;
        match self {
            Email => "email",
            Url => "url",
            UrlStrict => "url_strict",
            Uri => "uri",
            Uuid => "uuid",
            UuidV1 => "uuid_v1",
            UuidV4 => "uuid_v4",
            UuidV7 => "uuid_v7",
            Ip => "ip",
            Slug => "slug",
            Color => "color",
            Currency => "currency",
            CountryCode => "country_code",
            Locale => "locale",
            Cron => "cron",
            Regex => "regex",
            StartsWith { .. } => "starts_with",
            EndsWith { .. } => "ends_with",
            Contains { .. } => "contains",
            Ipv4 => "ipv4",
            Ipv6 => "ipv6",
            Cidr => "cidr",
            Mac => "mac",
            Hex => "hex",
            CreditCard => "credit_card",
            Phone => "phone",
            PhoneE164 => "phone_e164",
            Semver => "semver",
            SemverFull => "semver_full",
            Jwt => "jwt",
            Ascii => "ascii",
            Alpha => "alpha",
            Alphanumeric => "alphanumeric",
            Lowercase => "lowercase",
            Uppercase => "uppercase",
            Base64 => "base64",
            Base64Url => "base64url",
            Json => "json",
            IsoDate => "iso_date",
            IsoDatetime => "iso_datetime",
            IsoTime => "iso_time",
            Hostname => "hostname",
            Cuid2 => "cuid2",
            Ulid => "ulid",
            Nanoid => "nanoid",
            Emoji => "emoji",
            Country => "country",
            CountryAlpha3 => "country_alpha3",
            Iban => "iban",
            Bic => "bic",
            Isbn => "isbn",
            Ean => "ean",
            Vin => "vin",
            Timezone => "timezone",
            Mime => "mime",
            ObjectId => "object_id",
            RegexSyntax => "regex_syntax",
            SingleScript => "single_script",
            PasswordLowercase => "password_lowercase",
            PasswordUppercase => "password_uppercase",
            PasswordDigit => "password_digit",
            PasswordSymbol => "password_symbol",
            PasswordRepeat { .. } => "password_repeat",
            PasswordStrength { .. } => "password_strength",
            AlphaUnicode => "alpha_unicode",
            AlphanumericUnicode => "alphanumeric_unicode",
            AlphaDash => "alpha_dash",
            AlphaDashUnicode => "alpha_dash_unicode",
            Digits => "digits",
            UuidVersion { .. } => "uuid_version",
            DateFormat { .. } => "date_format",
            NotStartsWith { .. } => "not_starts_with",
            NotEndsWith { .. } => "not_ends_with",
            NotRegex => "not_regex",
            PasswordLetter => "password_letter",
        }
    }
}

/// Validation issue code — describes what went wrong.
///
/// Every variant except [`Custom`](IssueCode::Custom) is produced by `vld`
/// itself; `Custom` is reserved for user-defined codes (`refine`, `custom`,
/// `super_refine`, `IssueBuilder`). See the [module docs](crate::error) for
/// the key of every variant.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub enum IssueCode {
    /// Wrong JSON type.
    InvalidType {
        /// Expected type name (`"string"`, `"object"`, …).
        expected: String,
        /// Received JSON type name.
        received: String,
    },
    /// Below a lower bound. `minimum` is a JSON number, or a string for
    /// `Decimal` / `Date` / `DateTime` origins.
    TooSmall {
        /// What the bound was measured on.
        origin: SizeOrigin,
        /// The lower bound.
        minimum: Value,
        /// `true` for `>=`, `false` for `>`.
        inclusive: bool,
    },
    /// Above an upper bound (see `TooSmall`).
    TooBig {
        /// What the bound was measured on.
        origin: SizeOrigin,
        /// The upper bound.
        maximum: Value,
        /// `true` for `<=`, `false` for `<`.
        inclusive: bool,
    },
    /// Exact length mismatch.
    InvalidLength {
        /// What the length was measured on.
        origin: SizeOrigin,
        /// Required exact length.
        expected: usize,
    },
    /// String format / content check failed.
    InvalidString {
        /// The check that failed.
        validation: StringValidation,
    },
    /// A non-string schema could not parse its textual format.
    InvalidFormat {
        /// The format that could not be parsed.
        format: FormatKind,
    },
    /// Not a valid date / datetime.
    InvalidDate {
        /// Date, datetime or time.
        kind: DateKind,
    },
    /// Datetime offset differs from the required one (`±HH:MM`).
    InvalidTimezoneOffset {
        /// Required offset (`±HH:MM`).
        expected: String,
    },
    /// Date / datetime is not in the past.
    NotInPast {
        /// Date or datetime.
        kind: DateKind,
    },
    /// Date / datetime is not in the future.
    NotInFuture {
        /// Date or datetime.
        kind: DateKind,
    },
    /// Number is not an integer.
    NotInt,
    /// Number is NaN or infinite.
    NotFinite,
    /// Number is not a multiple of `divisor`.
    NotMultipleOf {
        /// The required divisor.
        divisor: Value,
    },
    /// Number is outside `-(2^53-1)..=2^53-1`.
    NotSafeInteger,
    /// Value differs from the literal.
    InvalidLiteral {
        /// The literal value.
        expected: Value,
    },
    /// String is not one of the enum options.
    InvalidEnumValue {
        /// Allowed values.
        options: Vec<String>,
    },
    /// No union variant matched (followed by every variant's issues).
    InvalidUnion,
    /// Discriminator value matches no variant.
    InvalidDiscriminator {
        /// Discriminator values of the variants.
        options: Vec<Value>,
    },
    /// Array item repeats an earlier one (`unique()`).
    NotUnique,
    /// Array lacks the `contains(...)` value.
    MissingContains,
    /// Map key repeats an earlier one.
    DuplicateKey,
    /// Map entry is not a `[key, value]` pair.
    InvalidMapEntry,
    /// A GeoJSON polygon ring whose last position differs from its first.
    RingNotClosed,
    /// The end of a [`vld::range()`](crate::range) is before its start.
    RangeOrder {
        /// Name of the start field.
        start: String,
        /// Name of the end field.
        end: String,
    },
    /// Required field is missing or null.
    MissingField,
    /// Field not declared by a strict object.
    UnrecognizedField,
    /// Path escapes the `within(base)` directory.
    PathOutsideBase {
        /// The base directory.
        base: String,
    },
    /// Path must be absolute.
    PathNotAbsolute,
    /// Path must be relative.
    PathNotRelative,
    /// Path does not exist (`exists()`, `file()`, `dir()`, `vld::file()`).
    PathNotFound,
    /// Path exists but is not a regular file.
    PathNotFile,
    /// Path exists but is not a directory.
    PathNotDir,
    /// JSON nesting is deeper than `max_depth`.
    JsonTooDeep {
        /// Allowed nesting depth.
        max_depth: usize,
    },
    /// File extension / media type / magic type is not in the allow list.
    FileTypeNotAllowed {
        /// Which property was checked.
        kind: FileTypeKind,
        /// The file's value.
        actual: String,
        /// Allowed values.
        allowed: Vec<String>,
    },
    /// File extension / media type / magic type is on the deny list.
    FileTypeDenied {
        /// Which property was checked.
        kind: FileTypeKind,
        /// The file's value.
        actual: String,
    },
    /// File media / magic type could not be detected.
    FileTypeUnknown {
        /// Which property could not be detected.
        kind: FileTypeKind,
    },
    /// Not a valid cryptocurrency address for `network`
    /// (`vld::crypto`, feature `crypto`).
    InvalidCryptoAddress {
        /// Network name (`"bitcoin"`; several joined with `|` when none
        /// recognised the shape).
        network: String,
        /// What was wrong.
        reason: CryptoAddressReason,
    },
    /// File hash differs (`algorithm` is `"SHA-256"` or `"MD5"`).
    ChecksumMismatch {
        /// `"SHA-256"` or `"MD5"`.
        algorithm: String,
    },
    /// Image has no EXIF metadata.
    MissingExif,
    /// A validated value could not be serialized to JSON.
    SerializeError {
        /// The serializer's message.
        detail: String,
    },
    /// Filesystem error.
    IoError,
    /// Input is not valid JSON.
    ParseError,
    /// Value is one of the excluded `options` (`not_one_of()`, array
    /// `doesnt_contain()`).
    ExcludedValue {
        /// Excluded values.
        options: Vec<String>,
    },
    /// Array lacks one of the `contains_all(...)` values (one issue per value).
    MissingItem {
        /// The missing value.
        value: Value,
    },
    /// The field is empty but required ([`ObjectRules`](crate::object::ObjectRules)
    /// `required_if`, `required_with`, …).
    Required {
        /// When the rule applies.
        when: Condition,
    },
    /// The field must be empty (`prohibited*`).
    Prohibited {
        /// When the rule applies.
        when: Condition,
    },
    /// The key must be present (`present*`; `null` counts as present).
    Present {
        /// When the rule applies.
        when: Condition,
    },
    /// The key must be absent (Laravel's `missing*`).
    MustBeMissing {
        /// When the rule applies.
        when: Condition,
    },
    /// The field is present but empty (`filled`).
    Filled,
    /// Not `"yes"`, `"on"`, `"1"`, `1`, `true` or `"true"` (`vld::accepted()`,
    /// `accepted_if`).
    Accepted {
        /// When the rule applies.
        when: Condition,
    },
    /// Not `"no"`, `"off"`, `"0"`, `0`, `false` or `"false"` (`vld::declined()`,
    /// `declined_if`).
    Declined {
        /// When the rule applies.
        when: Condition,
    },
    /// The field is present, so these `fields` must be empty (`prohibits`).
    Prohibits {
        /// The fields that must be empty.
        fields: Vec<String>,
    },
    /// A comparison with another field failed (`same`, `confirmed`, `gt`,
    /// `after`, …).
    FieldCompare {
        /// The comparison.
        op: CompareOp,
        /// The other field (dotted JSON path).
        other: String,
    },
    /// User-defined code.
    Custom {
        /// The user-defined code.
        code: String,
    },
}

/// Render a bound / literal for messages: strings without quotes, integral
/// floats without a fraction (`5`, not `5.0`).
pub(crate) fn display_value(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 1e15 => (f as i64).to_string(),
            _ => n.to_string(),
        },
        other => other.to_string(),
    }
}

fn join<T>(items: &[T], f: impl Fn(&T) -> String) -> String {
    items.iter().map(f).collect::<Vec<_>>().join(", ")
}

impl IssueCode {
    /// Stable snake_case key for this code (the user code for `Custom`).
    pub fn key(&self) -> &str {
        use IssueCode::*;
        match self {
            InvalidType { .. } => "invalid_type",
            TooSmall { .. } => "too_small",
            TooBig { .. } => "too_big",
            InvalidLength { .. } => "invalid_length",
            InvalidString { .. } => "invalid_string",
            InvalidFormat { .. } => "invalid_format",
            InvalidDate { .. } => "invalid_date",
            InvalidTimezoneOffset { .. } => "invalid_timezone_offset",
            NotInPast { .. } => "not_in_past",
            NotInFuture { .. } => "not_in_future",
            NotInt => "not_int",
            NotFinite => "not_finite",
            NotMultipleOf { .. } => "not_multiple_of",
            NotSafeInteger => "not_safe_integer",
            InvalidLiteral { .. } => "invalid_literal",
            InvalidEnumValue { .. } => "invalid_enum_value",
            InvalidUnion => "invalid_union",
            InvalidDiscriminator { .. } => "invalid_discriminator",
            NotUnique => "not_unique",
            MissingContains => "missing_contains",
            DuplicateKey => "duplicate_key",
            InvalidMapEntry => "invalid_map_entry",
            RingNotClosed => "ring_not_closed",
            RangeOrder { .. } => "range_order",
            MissingField => "missing_field",
            UnrecognizedField => "unrecognized_field",
            PathOutsideBase { .. } => "path_outside_base",
            PathNotAbsolute => "path_not_absolute",
            PathNotRelative => "path_not_relative",
            PathNotFound => "path_not_found",
            PathNotFile => "path_not_file",
            PathNotDir => "path_not_dir",
            JsonTooDeep { .. } => "json_too_deep",
            FileTypeNotAllowed { .. } => "file_type_not_allowed",
            FileTypeDenied { .. } => "file_type_denied",
            FileTypeUnknown { .. } => "file_type_unknown",
            InvalidCryptoAddress { .. } => "invalid_crypto_address",
            ChecksumMismatch { .. } => "checksum_mismatch",
            MissingExif => "missing_exif",
            SerializeError { .. } => "serialize_error",
            IoError => "io_error",
            ParseError => "parse_error",
            ExcludedValue { .. } => "excluded_value",
            MissingItem { .. } => "missing_item",
            Required { .. } => "required",
            Prohibited { .. } => "prohibited",
            Present { .. } => "present",
            MustBeMissing { .. } => "must_be_missing",
            Filled => "filled",
            Accepted { .. } => "accepted",
            Declined { .. } => "declined",
            Prohibits { .. } => "prohibits",
            FieldCompare { .. } => "field_compare",
            Custom { code } => code,
        }
    }

    /// Template key parts: the generic key and, when the code has one, the
    /// specific sub-key (`("too_small", Some("string"))`).
    fn template_key(&self) -> (&str, Option<&'static str>) {
        use IssueCode::*;
        match self {
            TooSmall {
                origin, inclusive, ..
            } => (
                if *inclusive {
                    "too_small"
                } else {
                    "too_small_exclusive"
                },
                Some(origin.key()),
            ),
            TooBig {
                origin, inclusive, ..
            } => (
                if *inclusive {
                    "too_big"
                } else {
                    "too_big_exclusive"
                },
                Some(origin.key()),
            ),
            InvalidLength { origin, .. } => ("invalid_length", Some(origin.key())),
            InvalidString { validation } => ("invalid_string", Some(validation.key())),
            InvalidFormat { format } => ("invalid_format", Some(format.key())),
            InvalidDate { kind } => ("invalid_date", Some(kind.key())),
            NotInPast { kind } => ("not_in_past", Some(kind.key())),
            NotInFuture { kind } => ("not_in_future", Some(kind.key())),
            Required { when }
            | Prohibited { when }
            | Present { when }
            | MustBeMissing { when }
            | Accepted { when }
            | Declined { when } => (self.key(), when.key()),
            FieldCompare { op, .. } => ("field_compare", Some(op.key())),
            ExcludedValue { options } if options.is_empty() => ("excluded_value", Some("hidden")),
            other => (other.key(), None),
        }
    }

    /// Drop the parameters that can echo the input, for
    /// [`redact()`](crate::schema::VldSchema::redact): the options of
    /// `excluded_value` (the value is one of them) and the values of an `If`
    /// condition (the other field holds one of them).
    pub(crate) fn hide_input(&mut self) {
        use IssueCode::*;
        match self {
            ExcludedValue { options } => options.clear(),
            Required { when }
            | Prohibited { when }
            | Present { when }
            | MustBeMissing { when }
            | Accepted { when }
            | Declined { when } => {
                if let Condition::If { values, .. } = when {
                    values.clear();
                }
            }
            _ => {}
        }
    }

    /// Message-template keys, most specific first.
    ///
    /// E.g. `["too_small.string", "too_small"]`; exclusive bounds use
    /// `too_small_exclusive` / `too_big_exclusive`; `Custom` codes fall back
    /// to `"custom"`. Resolvers ([`MessageResolver`](super::i18n::MessageResolver))
    /// are asked in this order.
    pub fn message_keys(&self) -> Vec<String> {
        let (base, sub) = self.template_key();
        let mut keys = Vec::with_capacity(2);
        if let Some(sub) = sub {
            keys.push(format!("{}.{}", base, sub));
        }
        keys.push(base.to_string());
        if let IssueCode::Custom { .. } = self {
            keys.push("custom".to_string());
        }
        keys
    }

    /// Count selecting a plural template variant: the `minimum` / `maximum`
    /// of `too_small` / `too_big` or the `expected` of `invalid_length`,
    /// when it is a non-negative integer.
    pub fn plural_count(&self) -> Option<u64> {
        match self {
            IssueCode::TooSmall { minimum, .. } => minimum.as_u64(),
            IssueCode::TooBig { maximum, .. } => maximum.as_u64(),
            IssueCode::InvalidLength { expected, .. } => Some(*expected as u64),
            _ => None,
        }
    }

    /// One template parameter by name (`"minimum"`, `"expected"`, …).
    fn param(&self, name: &str) -> Option<Cow<'_, str>> {
        use IssueCode::*;
        let b = |v: &'static str| Some(Cow::Borrowed(v));
        match (self, name) {
            (InvalidType { expected, .. }, "expected") => Some(Cow::Borrowed(expected)),
            (InvalidType { received, .. }, "received") => Some(Cow::Borrowed(received)),
            (TooSmall { origin, .. }, "origin")
            | (TooBig { origin, .. }, "origin")
            | (InvalidLength { origin, .. }, "origin") => b(origin.key()),
            (TooSmall { minimum, .. }, "minimum") => Some(Cow::Owned(display_value(minimum))),
            (TooBig { maximum, .. }, "maximum") => Some(Cow::Owned(display_value(maximum))),
            (TooSmall { inclusive, .. }, "inclusive") | (TooBig { inclusive, .. }, "inclusive") => {
                b(if *inclusive { "true" } else { "false" })
            }
            (InvalidLength { expected, .. }, "expected") => Some(Cow::Owned(expected.to_string())),
            (InvalidString { validation }, "validation") => b(validation.key()),
            (InvalidString { validation }, _) => match (validation, name) {
                (StringValidation::StartsWith { prefix }, "prefix") => Some(Cow::Borrowed(prefix)),
                (StringValidation::EndsWith { suffix }, "suffix") => Some(Cow::Borrowed(suffix)),
                (StringValidation::Contains { substring }, "substring") => {
                    Some(Cow::Borrowed(substring))
                }
                (StringValidation::NotStartsWith { prefix }, "prefix") => {
                    Some(Cow::Borrowed(prefix))
                }
                (StringValidation::NotEndsWith { suffix }, "suffix") => Some(Cow::Borrowed(suffix)),
                (StringValidation::UuidVersion { version }, "version") => {
                    Some(Cow::Owned(version.to_string()))
                }
                (StringValidation::DateFormat { format }, "format") => Some(Cow::Borrowed(format)),
                (StringValidation::PasswordRepeat { max_repeat }, "max_repeat") => {
                    Some(Cow::Owned(max_repeat.to_string()))
                }
                (StringValidation::PasswordStrength { min_score }, "min_score") => {
                    Some(Cow::Owned(min_score.to_string()))
                }
                _ => None,
            },
            (InvalidFormat { format }, "format") => b(format.key()),
            (InvalidDate { kind }, "kind")
            | (NotInPast { kind }, "kind")
            | (NotInFuture { kind }, "kind") => b(kind.key()),
            (InvalidTimezoneOffset { expected }, "expected") => Some(Cow::Borrowed(expected)),
            (NotMultipleOf { divisor }, "divisor") => Some(Cow::Owned(display_value(divisor))),
            (InvalidLiteral { expected }, "expected") => Some(Cow::Owned(expected.to_string())),
            (InvalidEnumValue { options }, "options") | (ExcludedValue { options }, "options") => {
                Some(Cow::Owned(join(options, |o| format!("\"{}\"", o))))
            }
            (MissingItem { value }, "value") => Some(Cow::Owned(display_value(value))),
            (
                Required { when }
                | Prohibited { when }
                | Present { when }
                | MustBeMissing { when }
                | Accepted { when }
                | Declined { when },
                _,
            ) => when.param(name),
            (Prohibits { fields }, "fields") => Some(Cow::Owned(fields.join(", "))),
            (FieldCompare { op, .. }, "op") => b(op.key()),
            (FieldCompare { other, .. }, "other") => Some(Cow::Borrowed(other)),
            (InvalidDiscriminator { options }, "options") => {
                Some(Cow::Owned(join(options, |o| o.to_string())))
            }
            (RangeOrder { start, .. }, "start") => Some(Cow::Borrowed(start)),
            (RangeOrder { end, .. }, "end") => Some(Cow::Borrowed(end)),
            (PathOutsideBase { base }, "base") => Some(Cow::Borrowed(base)),
            (JsonTooDeep { max_depth }, "max_depth") => Some(Cow::Owned(max_depth.to_string())),
            (FileTypeNotAllowed { kind, .. }, "kind")
            | (FileTypeDenied { kind, .. }, "kind")
            | (FileTypeUnknown { kind }, "kind") => b(kind.label()),
            (FileTypeNotAllowed { actual, .. }, "actual")
            | (FileTypeDenied { actual, .. }, "actual") => Some(Cow::Borrowed(actual)),
            (FileTypeNotAllowed { allowed, .. }, "allowed") => Some(Cow::Owned(allowed.join(", "))),
            (ChecksumMismatch { algorithm }, "algorithm") => Some(Cow::Borrowed(algorithm)),
            (InvalidCryptoAddress { network, .. }, "network") => Some(Cow::Borrowed(network)),
            (InvalidCryptoAddress { reason, .. }, "reason") => b(reason.key()),
            (SerializeError { detail }, "detail") => Some(Cow::Borrowed(detail)),
            (Custom { code }, "code") => Some(Cow::Borrowed(code)),
            _ => None,
        }
    }

    /// Key-value parameters for message templates (`{minimum}`, `{expected}`, …).
    pub fn params(&self) -> Vec<(&'static str, String)> {
        PARAM_NAMES
            .iter()
            .filter_map(|name| self.param(name).map(|v| (*name, v.into_owned())))
            .collect()
    }

    /// Fill the `{name}` placeholders of `template` from this code's
    /// parameters (unknown placeholders are kept as is).
    #[cfg(test)]
    pub(crate) fn render(&self, template: &str) -> String {
        self.render_with(template, |_, _| None)
    }

    /// [`render`](Self::render) with `map(name, value)` able to replace a
    /// parameter value (e.g. translated type names).
    pub(crate) fn render_with(
        &self,
        template: &str,
        map: impl Fn(&str, &str) -> Option<String>,
    ) -> String {
        let mut out = String::with_capacity(template.len() + 16);
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else {
                out.push_str(&rest[open..]);
                return out;
            };
            let name = &after[..close];
            match self.param(name) {
                Some(v) => out.push_str(&map(name, &v).unwrap_or_else(|| v.into_owned())),
                None => out.push_str(&rest[open..open + close + 2]),
            }
            rest = &after[close + 1..];
        }
        out.push_str(rest);
        out
    }

    /// Default English message, rendered from the
    /// [`english()`](super::i18n::english) template table and [`params()`](Self::params).
    ///
    /// Size checks with a count of 1 use the `_one` variant
    /// (`"String must be exactly 1 character"`); `invalid_type` type keys
    /// render through their `type.<key>` label when one exists.
    pub fn default_message(&self) -> String {
        let (base, sub) = match self {
            IssueCode::Custom { .. } => ("custom", None),
            other => other.template_key(),
        };
        let one = sub
            .filter(|_| self.plural_count() == Some(1))
            .and_then(|s| super::i18n::english_template_exact(base, &format!("{s}_one")));
        let template = one
            .or_else(|| super::i18n::english_template_for(base, sub))
            .unwrap_or("{code}");
        self.render_with(template, |name, value| match (self, name) {
            (IssueCode::InvalidType { .. }, "expected" | "received") => {
                super::i18n::english_template_for("type", Some(value)).map(str::to_string)
            }
            _ => None,
        })
    }
}

/// Every parameter name a built-in code can provide (order of [`IssueCode::params`]).
const PARAM_NAMES: &[&str] = &[
    "expected",
    "received",
    "origin",
    "minimum",
    "maximum",
    "inclusive",
    "validation",
    "prefix",
    "suffix",
    "substring",
    "max_repeat",
    "min_score",
    "version",
    "format",
    "kind",
    "divisor",
    "options",
    "value",
    "field",
    "fields",
    "values",
    "op",
    "other",
    "start",
    "end",
    "base",
    "max_depth",
    "actual",
    "allowed",
    "algorithm",
    "network",
    "reason",
    "detail",
    "code",
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// One value of every variant; the exhaustive `match` breaks the build
    /// when a variant is added without a sample here.
    fn samples() -> Vec<IssueCode> {
        use IssueCode::*;
        let all = vec![
            InvalidType {
                expected: "string".into(),
                received: "number".into(),
            },
            TooSmall {
                origin: SizeOrigin::String,
                minimum: json!(1),
                inclusive: true,
            },
            TooBig {
                origin: SizeOrigin::Number,
                maximum: json!(1),
                inclusive: false,
            },
            InvalidLength {
                origin: SizeOrigin::Array,
                expected: 2,
            },
            InvalidString {
                validation: StringValidation::StartsWith { prefix: "a".into() },
            },
            InvalidFormat {
                format: FormatKind::Hex,
            },
            InvalidDate {
                kind: DateKind::Date,
            },
            InvalidTimezoneOffset {
                expected: "+03:00".into(),
            },
            NotInPast {
                kind: DateKind::Date,
            },
            NotInFuture {
                kind: DateKind::DateTime,
            },
            NotInt,
            NotFinite,
            NotMultipleOf { divisor: json!(2) },
            NotSafeInteger,
            InvalidLiteral { expected: json!(1) },
            InvalidEnumValue {
                options: vec!["a".into()],
            },
            InvalidUnion,
            InvalidDiscriminator {
                options: vec![json!("a")],
            },
            NotUnique,
            MissingContains,
            DuplicateKey,
            InvalidMapEntry,
            RingNotClosed,
            RangeOrder {
                start: "start".into(),
                end: "end".into(),
            },
            MissingField,
            UnrecognizedField,
            PathOutsideBase { base: "/b".into() },
            PathNotAbsolute,
            PathNotRelative,
            PathNotFound,
            PathNotFile,
            PathNotDir,
            JsonTooDeep { max_depth: 1 },
            FileTypeNotAllowed {
                kind: FileTypeKind::Extension,
                actual: "exe".into(),
                allowed: vec!["png".into()],
            },
            FileTypeDenied {
                kind: FileTypeKind::MediaType,
                actual: "x".into(),
            },
            FileTypeUnknown {
                kind: FileTypeKind::MagicType,
            },
            InvalidCryptoAddress {
                network: "bitcoin".into(),
                reason: CryptoAddressReason::Checksum,
            },
            ChecksumMismatch {
                algorithm: "MD5".into(),
            },
            MissingExif,
            SerializeError { detail: "x".into() },
            IoError,
            ParseError,
            ExcludedValue {
                options: vec!["a".into()],
            },
            ExcludedValue { options: vec![] },
            MissingItem { value: json!("a") },
            Required {
                when: Condition::If {
                    field: "f".into(),
                    values: vec![json!(1)],
                },
            },
            Prohibited {
                when: Condition::Always,
            },
            Present {
                when: Condition::With {
                    fields: vec!["a".into()],
                },
            },
            MustBeMissing {
                when: Condition::Unless {
                    field: "f".into(),
                    values: vec![json!("x")],
                },
            },
            Filled,
            Accepted {
                when: Condition::Always,
            },
            Declined {
                when: Condition::If {
                    field: "f".into(),
                    values: vec![json!(true)],
                },
            },
            Prohibits {
                fields: vec!["a".into()],
            },
            FieldCompare {
                op: CompareOp::Gt,
                other: "o".into(),
            },
            Custom {
                code: "mine".into(),
            },
        ];
        for c in &all {
            match c {
                InvalidType { .. }
                | TooSmall { .. }
                | TooBig { .. }
                | InvalidLength { .. }
                | InvalidString { .. }
                | InvalidFormat { .. }
                | InvalidDate { .. }
                | InvalidTimezoneOffset { .. }
                | NotInPast { .. }
                | NotInFuture { .. }
                | NotInt
                | NotFinite
                | NotMultipleOf { .. }
                | NotSafeInteger
                | InvalidLiteral { .. }
                | InvalidEnumValue { .. }
                | InvalidUnion
                | InvalidDiscriminator { .. }
                | NotUnique
                | MissingContains
                | DuplicateKey
                | InvalidMapEntry
                | RingNotClosed
                | RangeOrder { .. }
                | MissingField
                | UnrecognizedField
                | PathOutsideBase { .. }
                | PathNotAbsolute
                | PathNotRelative
                | PathNotFound
                | PathNotFile
                | PathNotDir
                | JsonTooDeep { .. }
                | FileTypeNotAllowed { .. }
                | FileTypeDenied { .. }
                | FileTypeUnknown { .. }
                | InvalidCryptoAddress { .. }
                | ChecksumMismatch { .. }
                | MissingExif
                | SerializeError { .. }
                | IoError
                | ParseError
                | ExcludedValue { .. }
                | MissingItem { .. }
                | Required { .. }
                | Prohibited { .. }
                | Present { .. }
                | MustBeMissing { .. }
                | Filled
                | Accepted { .. }
                | Declined { .. }
                | Prohibits { .. }
                | FieldCompare { .. }
                | Custom { .. } => {}
            }
        }
        all
    }

    #[test]
    fn every_code_has_an_english_template() {
        for code in samples() {
            let generic = code.message_keys().pop().unwrap();
            assert!(
                crate::error::i18n::english_template(&generic).is_some(),
                "missing English template for `{}`",
                generic
            );
        }
        for key in ["too_small_exclusive", "too_big_exclusive"] {
            assert!(crate::error::i18n::english_template(key).is_some());
        }
    }

    #[test]
    fn templates_only_use_known_params() {
        for code in samples() {
            for key in code.message_keys() {
                if let Some(t) = crate::error::i18n::english_template(&key) {
                    let filled = code.render(t);
                    assert!(!filled.contains('{'), "{}: {}", key, filled);
                }
            }
        }
    }

    #[test]
    fn every_size_origin_has_templates() {
        use SizeOrigin::*;
        for o in [
            String,
            Number,
            Decimal,
            Array,
            Set,
            Record,
            Object,
            Bytes,
            Date,
            DateTime,
            Time,
            Duration,
            File,
            ImageWidth,
            ImageHeight,
            Port,
            Contains,
            Digits,
        ] {
            for base in ["too_small", "too_big"] {
                let key = format!("{}.{}", base, o.key());
                assert!(
                    crate::error::i18n::english_template(&key).is_some(),
                    "{key}"
                );
            }
        }
    }
}

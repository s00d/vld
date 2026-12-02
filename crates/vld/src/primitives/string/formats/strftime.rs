//! The strftime subset behind `ZString::date_format`: a parser (format →
//! items, once at build time), a validator (shape **and** calendar) and a
//! formatter (used by the fake data generator).
//!
//! Supported: `%Y %y %m %d %e %H %I %M %S %f %p %j %b %B %a %A %z %%` plus
//! literal text. Weekday names are not checked against the date.
// The formatter serves only the fake generator.
#![cfg_attr(not(feature = "fake"), allow(dead_code))]

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Item {
    Literal(String),
    Spec(char),
}

/// A parsed strftime-subset format.
#[derive(Clone, Debug)]
pub(crate) struct StrftimeFormat {
    source: String,
    items: Vec<Item>,
}

/// The fields a value sets (`None`: not in the format).
#[derive(Default)]
struct Fields {
    year: Option<i64>,
    month: Option<u32>,
    day: Option<u32>,
    hour24: Option<u32>,
    hour12: Option<u32>,
    pm: Option<bool>,
    yday: Option<u32>,
}

/// The values the formatter writes.
pub(crate) struct DateParts {
    pub(crate) year: i64,
    pub(crate) month: u32,
    pub(crate) day: u32,
    pub(crate) hour: u32,
    pub(crate) minute: u32,
    pub(crate) second: u32,
    pub(crate) nanos: u32,
    /// UTC offset in minutes.
    pub(crate) offset: i32,
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn day_of_year(y: i64, m: u32, d: u32) -> u32 {
    (1..m).map(|k| days_in_month(y, k)).sum::<u32>() + d
}

impl StrftimeFormat {
    /// Parse `fmt`; `Err` names the first unsupported specifier.
    pub(crate) fn parse(fmt: &str) -> Result<Self, String> {
        let mut items = Vec::new();
        let mut lit = String::new();
        let mut chars = fmt.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                lit.push(c);
                continue;
            }
            match chars.next() {
                Some('%') => lit.push('%'),
                Some(
                    s @ ('Y' | 'y' | 'm' | 'd' | 'e' | 'H' | 'I' | 'M' | 'S' | 'f' | 'p' | 'j'
                    | 'b' | 'B' | 'a' | 'A' | 'z'),
                ) => {
                    if !lit.is_empty() {
                        items.push(Item::Literal(std::mem::take(&mut lit)));
                    }
                    items.push(Item::Spec(s));
                }
                Some(other) => return Err(format!("unsupported specifier `%{other}`")),
                None => return Err("trailing `%`".to_string()),
            }
        }
        if !lit.is_empty() {
            items.push(Item::Literal(lit));
        }
        Ok(Self {
            source: fmt.to_string(),
            items,
        })
    }

    /// The format as written (`%Y-%m-%d`).
    pub(crate) fn as_str(&self) -> &str {
        &self.source
    }

    /// `s` has the format's shape and names a real calendar moment.
    pub(crate) fn is_match(&self, s: &str) -> bool {
        let mut rest = s.as_bytes();
        let mut f = Fields::default();
        for item in &self.items {
            match item {
                Item::Literal(l) => match rest.strip_prefix(l.as_bytes()) {
                    Some(r) => rest = r,
                    None => return false,
                },
                Item::Spec(c) => match parse_spec(*c, rest, &mut f) {
                    Some(r) => rest = r,
                    None => return false,
                },
            }
        }
        rest.is_empty() && calendar_ok(&f)
    }

    /// ECMA-262 (and regex-lite) pattern of the shape, anchored.
    #[cfg_attr(not(feature = "openapi"), allow(dead_code))]
    pub(crate) fn shape_pattern(&self) -> String {
        let mut out = String::from("^");
        for item in &self.items {
            match item {
                Item::Literal(l) => {
                    for c in l.chars() {
                        if "^$\\.*+?()[]{}|/".contains(c) {
                            out.push('\\');
                        }
                        out.push(c);
                    }
                }
                Item::Spec(c) => out.push_str(match c {
                    'Y' => r"\d{4}",
                    'y' => r"\d{2}",
                    'm' => r"(0[1-9]|1[0-2])",
                    'd' => r"(0[1-9]|[12]\d|3[01])",
                    'e' => r"( [1-9]|0[1-9]|[12]\d|3[01])",
                    'H' => r"([01]\d|2[0-3])",
                    'I' => r"(0[1-9]|1[0-2])",
                    'M' | 'S' => r"[0-5]\d",
                    'f' => r"\d{1,9}",
                    'p' => "(AM|PM)",
                    'j' => r"(00[1-9]|0[1-9]\d|[12]\d\d|3[0-5]\d|36[0-6])",
                    'b' => "(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)",
                    'B' => {
                        "(January|February|March|April|May|June|July|August|September|October|November|December)"
                    }
                    'a' => "(Mon|Tue|Wed|Thu|Fri|Sat|Sun)",
                    'A' => "(Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday)",
                    _ => r"[+-]([01]\d|2[0-3])[0-5]\d",
                }),
            }
        }
        out.push('$');
        out
    }

    /// Write `p` in this format (`%j` and the weekday follow the date).
    pub(crate) fn format(&self, p: &DateParts) -> String {
        let mut out = String::new();
        for item in &self.items {
            match item {
                Item::Literal(l) => out.push_str(l),
                Item::Spec(c) => {
                    let h12 = match p.hour % 12 {
                        0 => 12,
                        h => h,
                    };
                    let weekday = (days_from_civil(p.year, p.month, p.day) + 3).rem_euclid(7);
                    let month = MONTHS[p.month as usize - 1];
                    let s = match c {
                        'Y' => format!("{:04}", p.year),
                        'y' => format!("{:02}", p.year.rem_euclid(100)),
                        'm' => format!("{:02}", p.month),
                        'd' => format!("{:02}", p.day),
                        'e' => format!("{:>2}", p.day),
                        'H' => format!("{:02}", p.hour),
                        'I' => format!("{h12:02}"),
                        'M' => format!("{:02}", p.minute),
                        'S' => format!("{:02}", p.second),
                        'f' => format!("{:09}", p.nanos),
                        'p' => (if p.hour < 12 { "AM" } else { "PM" }).to_string(),
                        'j' => format!("{:03}", day_of_year(p.year, p.month, p.day)),
                        'b' => month[..3].to_string(),
                        'B' => month.to_string(),
                        'a' => WEEKDAYS[weekday as usize][..3].to_string(),
                        'A' => WEEKDAYS[weekday as usize].to_string(),
                        _ => {
                            let sign = if p.offset < 0 { '-' } else { '+' };
                            let o = p.offset.unsigned_abs();
                            format!("{sign}{:02}{:02}", o / 60, o % 60)
                        }
                    };
                    out.push_str(&s);
                }
            }
        }
        out
    }
}

/// Exactly `n` ASCII digits at the start of `b`.
fn num(b: &[u8], n: usize) -> Option<(u32, &[u8])> {
    let d = b.get(..n)?;
    if !d.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some((
        d.iter().fold(0, |a, x| a * 10 + u32::from(x - b'0')),
        &b[n..],
    ))
}

/// One of `names` (longest first, so `%B` never stops at a prefix).
fn name<'a>(b: &'a [u8], names: &[&str], abbrev: bool) -> Option<(u32, &'a [u8])> {
    names.iter().enumerate().find_map(|(i, n)| {
        let n = if abbrev { &n[..3] } else { n };
        b.strip_prefix(n.as_bytes()).map(|r| (i as u32 + 1, r))
    })
}

fn parse_spec<'a>(c: char, b: &'a [u8], f: &mut Fields) -> Option<&'a [u8]> {
    let in_range =
        |(v, r): (u32, &'a [u8]), lo: u32, hi: u32| (lo..=hi).contains(&v).then_some((v, r));
    Some(match c {
        'Y' => {
            let (v, r) = num(b, 4)?;
            f.year = Some(i64::from(v));
            r
        }
        'y' => {
            let (v, r) = num(b, 2)?;
            // POSIX: 69-99 → 19xx, 00-68 → 20xx.
            f.year = Some(i64::from(if v >= 69 { 1900 + v } else { 2000 + v }));
            r
        }
        'm' => {
            let (v, r) = in_range(num(b, 2)?, 1, 12)?;
            f.month = Some(v);
            r
        }
        'b' | 'B' => {
            let (v, r) = name(b, &MONTHS, c == 'b')?;
            f.month = Some(v);
            r
        }
        'd' => {
            let (v, r) = in_range(num(b, 2)?, 1, 31)?;
            f.day = Some(v);
            r
        }
        'e' => {
            let (v, r) = match b.first() {
                Some(b' ') => num(&b[1..], 1)?,
                _ => num(b, 2)?,
            };
            let (v, r) = in_range((v, r), 1, 31)?;
            f.day = Some(v);
            r
        }
        'H' => {
            let (v, r) = in_range(num(b, 2)?, 0, 23)?;
            f.hour24 = Some(v);
            r
        }
        'I' => {
            let (v, r) = in_range(num(b, 2)?, 1, 12)?;
            f.hour12 = Some(v);
            r
        }
        'M' | 'S' => in_range(num(b, 2)?, 0, 59)?.1,
        'f' => {
            let n = b.iter().take_while(|x| x.is_ascii_digit()).count();
            if !(1..=9).contains(&n) {
                return None;
            }
            &b[n..]
        }
        'p' => {
            let (pm, r) = if let Some(r) = b.strip_prefix(b"AM") {
                (false, r)
            } else {
                (true, b.strip_prefix(b"PM")?)
            };
            f.pm = Some(pm);
            r
        }
        'j' => {
            let (v, r) = in_range(num(b, 3)?, 1, 366)?;
            f.yday = Some(v);
            r
        }
        'a' | 'A' => name(b, &WEEKDAYS, c == 'a')?.1,
        _ => {
            let r = b.strip_prefix(b"+").or_else(|| b.strip_prefix(b"-"))?;
            let (_, r) = in_range(num(r, 2)?, 0, 23)?;
            in_range(num(r, 2)?, 0, 59)?.1
        }
    })
}

fn calendar_ok(f: &Fields) -> bool {
    // Without a year, 29 February is allowed (some year has it).
    let year = f.year.unwrap_or(2000);
    if let (Some(m), Some(d)) = (f.month, f.day)
        && d > days_in_month(year, m)
    {
        return false;
    }
    if let Some(j) = f.yday
        && j == 366
        && !is_leap(year)
    {
        return false;
    }
    // `%H` with `%I %p`: both must name the same hour.
    if let (Some(h24), Some(h12), Some(pm)) = (f.hour24, f.hour12, f.pm)
        && h24 != h12 % 12 + if pm { 12 } else { 0 }
    {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_validates_and_formats() {
        let f = StrftimeFormat::parse("%Y-%m-%d %H:%M:%S").unwrap();
        assert!(f.is_match("2024-02-29 23:59:59"));
        assert!(!f.is_match("2023-02-29 00:00:00"));
        assert!(!f.is_match("2024-02-29 24:00:00"));
        assert!(!f.is_match("2024-2-29 00:00:00"));
        assert!(StrftimeFormat::parse("%Q").is_err());
        assert!(StrftimeFormat::parse("50%").is_err());
        let all = StrftimeFormat::parse("%a %A %b %B %e %I%p %j %y %f %z %%").unwrap();
        let p = DateParts {
            year: 2024,
            month: 3,
            day: 5,
            hour: 0,
            minute: 7,
            second: 9,
            nanos: 5,
            offset: -90,
        };
        let s = all.format(&p);
        assert_eq!(s, "Tue Tuesday Mar March  5 12AM 065 24 000000005 -0130 %");
        assert!(all.is_match(&s), "{s}");
        #[cfg(any(feature = "regex", feature = "fake"))]
        let re = regex_lite::Regex::new(&all.shape_pattern()).unwrap();
        #[cfg(any(feature = "regex", feature = "fake"))]
        assert!(re.is_match(&s));
    }
}

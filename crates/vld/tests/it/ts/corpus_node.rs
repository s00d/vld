//! Corpus (differential, optional): schemas with samples, vld's verdict for
//! each, and the generated Zod 3 / Zod 4 / Valibot code run under node must
//! agree. Runs when `VLD_TS_NODE_DIR` is set (see the test's doc comment).

use super::story_typescript_module::Shape;
use serde_json::{Value, json};
use vld::schema::VldSchema;

/// One schema, its generated code and vld's verdict for each sample.
struct Case {
    zod: String,
    zod4: String,
    valibot: String,
    samples: Vec<(Value, bool)>,
    /// Compare the issue paths too (sorted, distinct), when the sample fails.
    paths: Option<Vec<Vec<String>>>,
}

fn case<S>(schema: S, samples: Vec<Value>) -> Case
where
    S: VldSchema + vld::openapi::JsonSchema,
{
    Case {
        zod: vld::ts::to_zod(&schema),
        zod4: vld::ts::to_zod4(&schema),
        valibot: vld::ts::to_valibot(&schema),
        samples: samples
            .into_iter()
            .map(|s| {
                let ok = schema.parse_value(&s).is_ok();
                (s, ok)
            })
            .collect(),
        paths: None,
    }
}

/// [`case`] that also compares the issue paths (cross-field rules report at
/// the target field).
fn case_with_paths<S>(schema: S, samples: Vec<Value>) -> Case
where
    S: VldSchema + vld::openapi::JsonSchema,
{
    let paths = samples
        .iter()
        .map(|s| {
            let mut p: Vec<String> = schema
                .parse_value(s)
                .err()
                .into_iter()
                .flat_map(|e| e.issues)
                .map(|i| i.path_string())
                .collect();
            p.sort();
            p.dedup();
            p
        })
        .collect();
    Case {
        paths: Some(paths),
        ..case(schema, samples)
    }
}

/// A passthrough object with only `rules`: every key is `{}` (any value).
fn rules_case(rules: vld::object::ObjectRules, samples: Vec<Value>) -> Case {
    case_with_paths(vld::object().passthrough().rules(rules), samples)
}

fn node_cases() -> Vec<Case> {
    let s = |v: &[&str]| v.iter().map(|x| json!(x)).collect::<Vec<_>>();
    let long_label = "a".repeat(64);
    vec![
        case(
            vld::string().min(3).starts_with("a").ends_with("z"),
            s(&["abz", "abcz", "az", "bcz", "abc"]),
        ),
        case(
            vld::number().multiple_of(3.).multiple_of(5.),
            vec![json!(15), json!(30), json!(9), json!(10)],
        ),
        case(vld::never(), vec![json!(1), json!(null), json!("x")]),
        case(
            vld::string().pattern("(?i)^abc$"),
            s(&["abc", "ABC", "abcd"]),
        ),
        case(vld::string().pattern(r"\Aa+\z"), s(&["aaa", "Aa", "aab"])),
        case(
            (vld::string(), vld::number().int()),
            vec![
                json!(["a", 1]),
                json!(["a"]),
                json!(["a", 1, 2]),
                json!([1, "a"]),
            ],
        ),
        case(
            vld::map(vld::string(), vld::boolean()),
            vec![
                json!([["a", true]]),
                json!([["a"]]),
                json!([["a", 1]]),
                json!([]),
            ],
        ),
        case(
            vld::string().iso_datetime(),
            s(&[
                "2020-01-01T10:00:00Z",
                "2020-01-01T10:00:00+03:00",
                "2020-01-01T10:00:00-05:30",
                "2020-01-01T10:00",
                "2020-01-01T10:00:00",
                "2020-01-01T10:00:00.123456789Z",
                "2020-01-01T10:00:00.1234567890Z",
                "2020-01-01t10:00:00z",
                "2020-02-30T10:00:00Z",
                "2020-01-01T10:00:00+0300",
                "2020-01-01 10:00:00Z",
                "2020-01-01T25:00:00Z",
            ]),
        ),
        case(
            vld::string().iso_date(),
            s(&[
                "2020-02-29",
                "2021-02-29",
                "2020-04-31",
                "2020-13-01",
                "20-01-01",
            ]),
        ),
        case(
            vld::string().iso_time(),
            s(&[
                "10:00",
                "10:00:00",
                "10:00:00.5",
                "10:00:00.1234567890",
                "24:00",
                "10:60",
                "1:00",
            ]),
        ),
        case(vld::string().email(), s(&["a@b.co", "a@@b.co", "x"])),
        case(
            vld::string().url(),
            s(&[
                "https://a.b/c",
                "http://x",
                "ftp://a.b",
                "mailto:a@b.c",
                "https://",
            ]),
        ),
        case(
            vld::string().uuid_v4(),
            s(&[
                "9f3c4e7a-1b2d-4c3e-8f9a-0b1c2d3e4f5a",
                "9f3c4e7a-1b2d-1c3e-8f9a-0b1c2d3e4f5a",
                "nope",
            ]),
        ),
        case(
            vld::string().ipv4(),
            s(&["1.2.3.4", "256.1.1.1", "01.2.3.4", "::1"]),
        ),
        case(
            vld::string().cidr(),
            s(&[
                "10.0.0.0/8",
                "10.0.0.0/33",
                "::1/128",
                "::1/129",
                "10.0.0.0/08",
                "10.0.0.0",
            ]),
        ),
        case(
            vld::string().hostname(),
            s(&["a.b", "localhost", "-a.b", "a..b", "a_b.c", &long_label]),
        ),
        case(
            vld::string().mac(),
            s(&["aa:bb:cc:dd:ee:ff", "aa:bb:cc:dd:ee", "gg:bb:cc:dd:ee:ff"]),
        ),
        case(vld::string().hex(), s(&["deadBEEF", "", "xyz"])),
        case(vld::string().slug(), s(&["a-b-c", "a--b", "-a", "A", "a-"])),
        case(
            vld::string().semver(),
            s(&["1.2.3", "v1.2.3", " 1.2.3-rc.1 ", "1.2", "1.2.x", "1.2.3+b"]),
        ),
        case(
            vld::string().jwt(),
            s(&["a.b.c", "a.b", "a.b.c=", "a-_.b.c"]),
        ),
        case(vld::string().ascii(), s(&["abc~", "é"])),
        case(vld::string().alpha(), s(&["abc", "ab1"])),
        case(vld::string().alphanumeric(), s(&["ab1", "ab-1"])),
        case(vld::string().lowercase(), s(&["abc", "aBc", "1-2"])),
        case(vld::string().uppercase(), s(&["ABC", "aBC"])),
        case(
            vld::string().locale(),
            s(&["en", "en-US", "EN", "en_US", "en-us"]),
        ),
        case(vld::string().country_code(), s(&["US", "us", "USA"])),
        case(
            vld::string().currency_code(),
            s(&["USD", "usd", "US", "HRK", "XAU"]),
        ),
        case(
            vld::string().cron(),
            s(&["*/5 * * * *", "0 0 * * * *", "* * *", "a * * * *"]),
        ),
        case(
            vld::string().credit_card(),
            s(&[
                "4111 1111 1111 1111",
                "4111-1111-1111-1112",
                "4111",
                "4111x1111111111111",
            ]),
        ),
        case(
            vld::string().phone(),
            s(&[
                "+1 (555) 123-4567",
                "+12345",
                "123456789",
                "+1234567890123456",
            ]),
        ),
        case(
            vld::string().color(),
            s(&[
                "#aabbcc",
                "#AABBCCDD",
                "#abc",
                "rgb(1, 2, 255)",
                "RGB(1,2,3)",
                "rgb(1,2,256)",
                "hsl(360, 100%, 0%)",
                "hsl(361,0%,0%)",
                "hsl(1, 50 %, 1%)",
            ]),
        ),
        case(
            vld::string().base64(),
            s(&["YWJj", "YWI=", "YQ==", "YWJ", "", "Y*=="]),
        ),
        case(
            vld::string().base64url(),
            s(&["YWJj", "YWI", "YW-_", "a", "YW+/"]),
        ),
        case(vld::string().json(), s(&["{\"a\":1}", "[1", "1", ""])),
        case(vld::string().cuid2(), s(&["ab1", "1ab", "a", "aB"])),
        case(
            vld::string().ulid(),
            s(&[
                "01ARZ3NDEKTSV4RRFFQ69G5FAV",
                "01ARZ3NDEKTSV4RRFFQ69G5FAI",
                "01arz3ndektsv4rrffq69g5fav",
            ]),
        ),
        case(
            vld::string().nanoid(),
            s(&["V1StGXR8_Z5jdHi6B-myT", "a b", ""]),
        ),
        case(vld::string().emoji(), s(&["😀", "😀a", ""])),
        case(
            vld::string().cron(),
            s(&[
                "0 9-17 * * MON-FRI",
                "30 2 1,15 * ?",
                "@daily",
                "@reboot",
                "60 * * * *",
                "*/0 * * * *",
                "5-1 * * * *",
                "? * * * *",
                "1/2/3 * * * *",
                "0 0 * * 7",
                "0 0 1 jan *",
            ]),
        ),
        case(vld::string().country(), s(&["US", "UK", "us", "ZW", "XX"])),
        case(
            vld::string().country_alpha3(),
            s(&["USA", "UKR", "XXX", "GB"]),
        ),
        case(
            vld::string().iban(),
            s(&[
                "DE89370400440532013000",
                "DE89 3704 0044 0532 0130 00",
                "DE89370400440532013001",
                "DE8937040044053201300",
                "DE89  3704 0044 0532 0130 00",
                "NO9386011117947",
                "XX89370400440532013000",
            ]),
        ),
        case(
            vld::string().bic(),
            s(&[
                "DEUTDEFF",
                "DEUTDEFF500",
                "DEUTZZFF",
                "BKPRXKPR",
                "deutdeff",
            ]),
        ),
        case(
            vld::string().isbn(),
            s(&[
                "978-3-16-148410-0",
                "978-3-16-148410-1",
                "080442957X",
                "080442957x",
                "0 306 40615 2",
                "0--306406152",
                "9773161484100",
            ]),
        ),
        case(
            vld::string().ean(),
            s(&[
                "4006381333931",
                "4006381333932",
                "73513537",
                "036000291452",
                "123456789",
            ]),
        ),
        case(
            vld::string().vin(),
            s(&[
                "1M8GDM9AXKP042788",
                "1M8GDM9A1KP042788",
                "11111111111111111",
                "IM8GDM9AXKP042788",
            ]),
        ),
        case(
            vld::string().mime(),
            s(&[
                "text/html; charset=utf-8",
                "application/vnd.api+json",
                "multipart/form-data; boundary=\"a b\"",
                "text/html;",
                "text/html; charset=\"open",
                "text",
            ]),
        ),
        case(
            vld::string().object_id(),
            s(&[
                "507f1f77bcf86cd799439011",
                "507f1f77bcf86cd79943901g",
                "507f",
            ]),
        ),
        case(
            vld::string()
                .min(8)
                .require_lowercase()
                .require_uppercase()
                .require_digit()
                .require_symbol()
                .max_repeat(2),
            s(&[
                "Abcdef1!",
                "abcdef1!",
                "ABCDEF1!",
                "Abcdefg!",
                "Abcdefg1",
                "Abbbcd1!",
                "Ab cd1 é",
            ]),
        ),
        case(
            vld::string().email().starts_with("ab"),
            s(&["ab@x.io", "b@x.io"]),
        ),
        case(
            vld::array(vld::number())
                .contains(3)
                .min_contains(2)
                .max_contains(3),
            vec![
                json!([3, 3]),
                json!([3]),
                json!([3, 3, 3, 3]),
                json!([1, 3, 3, 3]),
            ],
        ),
        case(
            vld::array(vld::number()).unique(),
            vec![json!([1, 2]), json!([1, 1])],
        ),
        // Laravel-style string rules.
        case(
            vld::string()
                .not_one_of(["root", "admin"])
                .not_starts_with("_")
                .not_ends_with("."),
            s(&["alice", "root", "admin", "_x", "x.", "x_", "Root"]),
        ),
        case(
            vld::string().alpha_unicode(),
            s(&["Straße", "日本", "кот", "Ⅰ", "a1", "a b", "e\u{301}", ""]),
        ),
        case(
            vld::string().alphanumeric_unicode(),
            s(&["a1", "٣٤", "é9", "a-1", "a_"]),
        ),
        case(vld::string().alpha_dash(), s(&["a-b_1", "é", "a b", "-_"])),
        case(
            vld::string().alpha_dash_unicode(),
            s(&["é-b_1", "日本-1", "a b", "a.b"]),
        ),
        case(vld::string().digits(3), s(&["123", "12", "12a", "١٢٣"])),
        case(
            vld::string().uuid_version(8),
            s(&[
                "0190c4b0-8b8a-8c3e-9f1a-0123456789ab",
                "0190c4b0-8b8a-4c3e-9f1a-0123456789ab",
                "0190c4b0-8b8a-8c3e-9f1a-0123456789a",
            ]),
        ),
        case(
            vld::string().uuid_version(3),
            s(&[
                "0190c4b0-8b8a-3c3e-9f1a-0123456789ab",
                "0190c4b0-8b8a-4c3e-9f1a-0123456789ab",
            ]),
        ),
        case(
            vld::string().date_format("%d.%m.%Y %H:%M"),
            s(&[
                "29.02.2024 23:59",
                "1.02.2024 10:00",
                "29.13.2024 10:00",
                "29.02.2024 24:00",
            ]),
        ),
        case(
            vld::string().min(4).require_letter(),
            s(&["abc1", "1234", "é123", "12345!"]),
        ),
        case(
            vld::i64().not_one_of(&[0, 7]).min_digits(2).max_digits(3),
            vec![
                json!(10),
                json!(-10),
                json!(999),
                json!(-999),
                json!(1000),
                json!(9),
                json!(-9),
                json!(0),
                json!(7),
            ],
        ),
        case(
            vld::array(vld::number())
                .contains_all([1, 2])
                .doesnt_contain([0]),
            vec![
                json!([1, 2]),
                json!([2.0, 1.0, 3]),
                json!([1]),
                json!([1, 2, 0]),
                json!([]),
            ],
        ),
        case(
            vld::record(vld::boolean())
                .required_keys(["a"])
                .allowed_keys(["a", "b"]),
            vec![
                json!({"a": true}),
                json!({"a": true, "b": false}),
                json!({"b": false}),
                json!({"a": true, "c": true}),
            ],
        ),
        case(
            vld::record_with_keys(vld::enumeration(&["x", "y"]), vld::number()),
            vec![json!({"x": 1}), json!({}), json!({"z": 1})],
        ),
        case(
            vld::number().not_one_of(&[1.5, 2.0]),
            vec![json!(1.5), json!(2), json!(2.5), json!("1.5")],
        ),
        #[cfg(feature = "chrono")]
        case(
            vld::chrono::date().today_or_after(),
            s(&["2999-01-01", "1900-01-01", "2000-02-30"]),
        ),
        #[cfg(feature = "chrono")]
        case(
            vld::chrono::date().today_or_before(),
            s(&["2999-01-01", "1900-01-01"]),
        ),
        case(animal(), animal_samples()),
        Case {
            zod: <Shape as vld::ts::ToZod>::to_zod(),
            zod4: <Shape as vld::ts::ToZod4>::to_zod4(),
            valibot: <Shape as vld::ts::ToValibot>::to_valibot(),
            paths: None,
            samples: shape_samples()
                .into_iter()
                .map(|s| {
                    let ok = <Shape as vld::schema::VldParse>::vld_parse_value(&s).is_ok();
                    (s, ok)
                })
                .collect(),
        },
        case_with_paths(
            vld::object()
                .field("country", vld::string())
                .field_optional("vat_id", vld::string())
                .field("password", vld::string())
                .strict()
                .rules(
                    vld::object_rules()
                        .required_if("vat_id", "country", ["DE", "FR"])
                        .confirmed("password"),
                ),
            vec![
                json!({"country": "DE", "vat_id": "X1", "password": "a", "password_confirmation": "a"}),
                json!({"country": "DE", "password": "a", "password_confirmation": "a"}),
                json!({"country": "US", "password": "a", "password_confirmation": "a"}),
                json!({"country": "US", "password": "a", "password_confirmation": "b"}),
                json!({"country": "US", "password": "a"}),
                json!({"country": "FR", "vat_id": "  ", "password": "a", "password_confirmation": "a"}),
                json!({"country": "US", "password": ""}),
            ],
        ),
        rules_case(
            vld::object_rules()
                .required_with("a", ["b", "c"])
                .prohibited_unless("d", "b", [true])
                .filled("e"),
            vec![
                json!({}),
                json!({"b": 1}),
                json!({"b": 1, "a": "x"}),
                json!({"c": [], "d": 1}),
                json!({"b": "on", "a": [0], "d": 1}),
                json!({"b": true, "a": {"k": 1}, "d": {}}),
                json!({"a": {}, "b": 1}),
                json!({"e": "  "}),
                json!({"e": null}),
                json!({"e": 0}),
            ],
        ),
        rules_case(
            vld::object_rules()
                .present_if("a", "b", [json!(1), json!("x")])
                .missing_with_all("c", ["b", "d"])
                .prohibits("e", ["a"]),
            vec![
                json!({}),
                json!({"b": "1"}),
                json!({"b": 1.0, "a": null}),
                json!({"b": "x"}),
                json!({"b": 2, "d": 1, "c": null}),
                json!({"b": 2, "d": 1}),
                json!({"e": 1, "a": null}),
                json!({"e": 1, "a": 0, "b": 0}),
                json!({"e": "", "a": 0, "b": 0}),
            ],
        ),
        rules_case(
            vld::object_rules()
                .required_without_all("a", ["b", "c"])
                .accepted_if("d", "b", [false])
                .declined_if("e", "c", [Value::Null])
                .required_if_accepted("f", "a"),
            vec![
                json!({"a": 1, "c": 1}),
                json!({"b": 1, "c": 1}),
                json!({"c": 1}),
                json!({"b": "0", "d": "on", "c": 1}),
                json!({"b": "off", "d": "nope", "c": 1}),
                json!({"a": "yes", "c": 1, "f": "x"}),
                json!({"a": "yes", "c": 1}),
                json!({"a": 2, "e": "no"}),
                json!({"a": 2, "e": "yes"}),
                json!({"a": 2, "c": null, "e": 0}),
            ],
        ),
        rules_case(
            vld::object_rules()
                .gt("max", "min")
                .different("a", "b")
                .after_or_equal("end", "start")
                .same("shipping.country", "billing.country"),
            vec![
                json!({}),
                json!({"max": 2, "min": 1}),
                json!({"max": "2.5", "min": 2}),
                json!({"max": 1, "min": 1}),
                json!({"max": 2}),
                json!({"max": "02", "min": 1}),
                json!({"a": 1, "b": 1.0}),
                json!({"a": 1, "b": "1"}),
                json!({"a": 1}),
                json!({"end": "2024-01-02", "start": "2024-01-01T23:00:00-02:00"}),
                json!({"end": "2024-01-02", "start": "2024-01-01T23:00:00+02:00"}),
                json!({"end": "2024-01-01T10:00:00Z", "start": "2024-01-01T12:00:00+02:00"}),
                json!({"end": "2024-02-30", "start": "2024-01-01"}),
                json!({"end": "2024-13-01", "start": "2024-01-01"}),
                json!({"end": 10, "start": 9}),
                json!({"end": 10, "start": "2024-01-01"}),
                json!({"shipping": {"country": "DE"}, "billing": {"country": "DE"}}),
                json!({"shipping": {"country": "DE"}, "billing": "DE"}),
                json!({"shipping": {"country": ""}}),
                json!({"max": "10.50", "min": "10.49"}),
                json!({"max": "1e3", "min": 999}),
                json!({"max": " 2 ", "min": "007"}),
                json!({"max": "0x1A", "min": 1}),
                json!({"a": "1.0", "b": 1}),
                json!({"a": "1e3", "b": 1000}),
                json!({"a": true, "b": "true"}),
                json!({"a": true, "b": 1}),
                json!({"a": [1, {"x": "2"}], "b": ["1", {"x": 2}]}),
                json!({"a": {"x": 1}, "b": {"x": 1, "y": null}}),
            ],
        ),
        rules_case(
            vld::object_rules()
                .required_if("a", "b", ["true", "7.50"])
                .present_with("c", ["d"])
                .missing_with_all("e", ["b", "d"]),
            vec![
                json!({}),
                json!({"b": true}),
                json!({"b": "on"}),
                json!({"b": 7.5}),
                json!({"b": "7.5"}),
                json!({"b": " 75e-1 "}),
                json!({"b": "7.500"}),
                json!({"b": "7.5x"}),
                json!({"d": null}),
                json!({"d": "", "c": null}),
                json!({"b": null, "d": null, "e": 1}),
                json!({"b": false, "d": [], "c": 0}),
            ],
        ),
        case(
            vld::accepted(),
            vec![
                json!("on"),
                json!("yes"),
                json!(1),
                json!(true),
                json!("true"),
                json!("1"),
                json!("no"),
                json!(false),
                json!(2),
                json!("ON"),
            ],
        ),
        case(
            vld::declined(),
            vec![
                json!("off"),
                json!(0),
                json!(false),
                json!("yes"),
                json!(null),
            ],
        ),
        case(
            vld::array(vld::number()).len(3),
            vec![json!([1, 2, 3]), json!([1, 2]), json!([1, 2, 3, 4])],
        ),
        case(
            vld::record_with_keys(vld::string().min(2), vld::number())
                .min_keys(1)
                .max_keys(2),
            vec![
                json!({"ab": 1}),
                json!({"a": 1}),
                json!({}),
                json!({"ab": 1, "cd": 2, "ef": 3}),
            ],
        ),
    ]
}

/// Runs the generated Zod 3, Zod 4 and Valibot 1 code under node when
/// `VLD_TS_NODE_DIR` points at a directory whose `node_modules` has `zod`
/// (>= 3.25, for the `zod/v3` and `zod/v4` entry points) and, optionally,
/// `valibot@1`, and compares every verdict with vld's. Skipped otherwise.
#[test]
fn generated_code_agrees_with_vld_under_node() {
    let cases = node_cases();
    let Ok(dir) = std::env::var("VLD_TS_NODE_DIR") else {
        return;
    };
    let mut js = String::from(
        "import { z as z3 } from 'zod/v3';\nimport { z as z4 } from 'zod/v4';\n\
         const v = await import('valibot').catch(() => null);\n\
         if (!v) console.log('valibot not installed: Valibot code not checked');\n\
         let bad = 0;\nconst cases = [\n",
    );
    for c in &cases {
        let samples: Vec<Value> = c
            .samples
            .iter()
            .enumerate()
            .map(|(i, (s, ok))| json!([s, ok, c.paths.as_ref().map(|p| &p[i])]))
            .collect();
        js.push_str(&format!(
            "  [{}, (z) => {}, (z) => {}, (v) => {}, {}],\n",
            serde_json::to_string(&c.zod).unwrap(),
            c.zod,
            c.zod4,
            c.valibot,
            Value::Array(samples)
        ));
    }
    js.push_str(
        "];\n\
         for (const [name, z3f, z4f, vf, samples] of cases) {\n\
         \x20 let s3, s4, sv;\n\
         \x20 try { s3 = z3f(z3); s4 = z4f(z4); sv = v && vf(v); } catch (e) { bad++; console.log('THROWS', name, String(e)); continue; }\n\
         \x20 for (const [s, ok, paths] of samples) {\n\
         \x20   const r3 = s3.safeParse(s), r4 = s4.safeParse(s), rv = v ? v.safeParse(sv, s) : null;\n\
         \x20   const o3 = r3.success, o4 = r4.success, ov = rv ? rv.success : ok;\n\
         \x20   if (o3 !== ok || o4 !== ok || ov !== ok) { bad++; console.log('MISMATCH', name, JSON.stringify(s), 'vld', ok, 'zod3', o3, 'zod4', o4, 'valibot', ov); continue; }\n\
         \x20   if (ok || !paths) continue;\n\
         \x20   const fmt = (ps) => [...new Set(ps.map((p) => p.map((k) => typeof k === 'number' ? `[${k}]` : `.${k}`).join('')))].sort();\n\
         \x20   const got = [['zod3', fmt(r3.error.issues.map((i) => i.path))], ['zod4', fmt(r4.error.issues.map((i) => i.path))]];\n\
         \x20   if (rv) got.push(['valibot', fmt(rv.issues.map((i) => (i.path ?? []).map((p) => p.key)))]);\n\
         \x20   for (const [lib, ps] of got) if (JSON.stringify(ps) !== JSON.stringify(paths)) { bad++; console.log('PATHS', lib, JSON.stringify(s), 'vld', JSON.stringify(paths), lib, JSON.stringify(ps)); }\n\
         \x20 }\n\
         }\n\
         console.log('cases', cases.length, 'mismatches', bad);\n\
         process.exit(bad ? 1 : 0);\n",
    );
    let path = std::path::Path::new(&dir).join("vld_ts_cross_check.mjs");
    std::fs::write(&path, js).unwrap();
    let out = std::process::Command::new("node")
        .arg(&path)
        .current_dir(&dir)
        .output()
        .expect("node");
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
fn animal() -> vld::combinators::ZDiscriminatedUnion {
    vld::discriminated_union("type")
        .variant_str(
            "dog",
            vld::object()
                .field("type", vld::literal("dog"))
                .field("bark", vld::boolean()),
        )
        .variant_str(
            "cat",
            vld::object()
                .field("type", vld::literal("cat"))
                .field("lives", vld::number().int()),
        )
}

fn animal_samples() -> Vec<Value> {
    vec![
        json!({"type": "dog", "bark": true}),
        json!({"type": "cat", "lives": 9}),
        json!({"type": "cat", "bark": true}),
        json!({"type": "fish"}),
        json!({"bark": true}),
    ]
}

fn shape_samples() -> Vec<Value> {
    vec![
        json!({"kind": "empty"}),
        json!({"kind": "circle", "radius": 1}),
        json!({"kind": "circle", "radius": -1}),
        json!({"kind": "rect", "w": 1, "h": 2}),
        json!({"kind": "rect", "w": 1}),
        json!({"kind": "square"}),
    ]
}

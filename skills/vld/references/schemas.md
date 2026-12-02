# Schemas

```rust
use vld::prelude::*;

let user = vld::object()
    .field("name", vld::string().trim().min(2).max(50))
    .field("email", vld::string().email())
    .field_optional("age", vld::u8().min(18))
    .strict();                                   // reject unknown keys (default: strip)
let value = user.parse(r#"{"name": "Ada", "email": "ada@example.com"}"#)?;
```

- Strings: `min` / `max` / `len`, formats `email()`, `url()`, `uuid()`, `ip()`, `iban()`, …
  (each has a `_msg` twin), `pattern(r"...")` (feature `regex`), `.coerce()` for text input.
- Numbers: `vld::number()` (f64) with `.int()`, `vld::i32()`, `vld::u64()`, … read exactly;
  `vld::decimal()` / `vld::money()` (feature `decimal`), `vld::percent()`.
- Dates: `vld::chrono::date()`, `vld::jiff::datetime()`, `vld::time::time()` (features
  `chrono` / `jiff` / `time`); `vld::range(item)` for an ordered `{start, end}` pair.
- Collections: `vld::array(s).min_len(1).max_len(10)`, `vld::set(s)`, `vld::record(s)`.
  Sizes are named after what they count (`min` for characters, `min_len` for items).
- Modifiers on every schema: `.optional()` (absent or null → `None`), `.nullable()`,
  `.nullish()`, `.with_default(v)`, `.catch(v)`.
- Combinators: `vld::union!(a, b)` / `a.or(b)` (returns `Either`), `vld::discriminated_union("type")`,
  `vld::enumeration(&["a", "b"])`, `vld::literal(..)`, `vld::lazy(..)`, `.refine(..)`,
  `.transform(..)`, `.pipe(..)`, `vld::preprocess(..)`.
- Nesting a struct: `vld::nested!(Address)` (a `$ref` in OpenAPI).
- Reusable checks: `vld::rules::Rule` / `vld::rules::from_fn(key, |v| ..)` attached with
  `.rule(..)`; a reusable schema is a function returning `impl vld::Schema<Output = T>`.
- Absent key on a required field is `missing_field`; present `null` is `invalid_type`.

Docs: https://s00d.github.io/vld/schemas/strings (also `/schemas/numbers`, `/schemas/dates`,
`/schemas/collections`, `/schemas/objects`, `/schemas/modifiers`, `/schemas/combinators`,
`/schemas/special-types`, `/schemas/rules`)

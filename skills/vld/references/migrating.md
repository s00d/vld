# Migrating to vld

## From Laravel

| Laravel | vld |
|---|---|
| `required` / `sometimes` / `nullable` | plain field / `.optional()` / `.nullable()`, `.nullish()` |
| `string\|min:2\|max:255` | `vld::string().min(2).max(255)` |
| `integer\|between:1,10` | `vld::number().int().min(1).max(10)` or `vld::u8().min(1).max(10)` |
| `in:a,b` | `vld::enumeration(&["a", "b"])` |
| `email`, `url`, `uuid`, `regex:/../` | `.email()`, `.url()`, `.uuid()`, `.pattern(r"..")` (feature `regex`) |
| `array\|min:1`, `distinct` | `vld::array(item).min_len(1).unique()` |
| `accepted` / `declined` | `vld::accepted()` / `vld::declined()` |
| `confirmed`, `required_if`, `same`, `gt`, `after`, `prohibited*`, … | `vld::object_rules()` (see `rules.md`) |
| `unique`, `exists` | Laravel's own rules through `request.vld_with(rules)` |
| custom `Rule` object | `vld::rules::Rule` with `.rule(..)` |
| `bail` | none: vld reports every issue |

## From Zod

Same names almost everywhere: `vld::string().min(2).email()`, `.optional()`, `.nullish()`,
`.refine()`, `.transform()`, `.pipe()`, `vld::lazy()`, `vld::number().coerce()`. Differences:
`z.object` → `vld::schema!` / `#[derive(Validate)]` / `vld::object()`; `.default(x)` →
`.with_default(x)`; array sizes are `min_len` / `max_len`; `z.union` → `vld::union!(a, b)`
(returns `Either`); `z.enum` → `vld::enumeration(&[..])`; `error.flatten()` →
`flatten_error(&err)`. The frontend Zod schema is generated: `vld::ts::impl_to_zod!(T)`.

## From the validator crate

| validator | vld (`#[vld(..)]` with `#[derive(Validate)]`) |
|---|---|
| `#[validate(length(min = 1, max = 50))]` | `vld::string().min(1).max(50)` (arrays: `min_len` / `max_len`) |
| `#[validate(range(min = 18, max = 99))]` | `vld::u8().min(18).max(99)` |
| `email`, `url`, `regex(path = ..)`, `contains(pattern = ..)` | `.email()`, `.url()`, `.pattern(..)`, `.contains(..)` |
| `must_match(other = "password")` | `#[vld(rules = vld::object_rules().same("password2", "password"))]` |
| `custom(function = ..)` | `.rule(vld::rules::from_fn("key", \|v\| ..))` or `.refine(..)` |
| `#[validate(nested)]` | nothing: a derived field type gets `vld::nested!` automatically |
| `ValidationErrors` | `VldError` with every issue, code and path |

Keep one derive: drop `validator::Validate` and serde-only request structs; extractors and
DB wrappers take the vld type.

Docs: https://s00d.github.io/vld/guides/from-laravel, https://s00d.github.io/vld/getting-started/introduction

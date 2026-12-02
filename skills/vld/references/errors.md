# Errors, messages, translations, redaction

A failed parse returns `VldError { issues }` with **every** problem. Each `ValidationIssue`
has `code: IssueCode`, `message`, `path` and `received`.

```rust
use vld::prelude::*;

let err = schema.parse(input).unwrap_err();
for issue in &err.issues {
    match issue.code.key() {                     // stable snake_case key, not the message
        "missing_field" | "invalid_type" => {}
        "too_small" | "too_big" | "invalid_length" | "invalid_string" => {}
        "required" | "field_compare" => {}       // cross-field rules
        _ => {}                                  // IssueCode is #[non_exhaustive]
    }
    println!("{}: {}", issue.path_string(), issue.message); // ".items[0].sku"
}
```

- Messages, most specific first: `min_msg(3, "..")` (every check has a `_msg` twin),
  `with_messages(|key| ..)` by issue key, `type_error("..")`, `.message("..")` for the
  whole schema. Rules: `rule_msg(rule, "..")` or `Rule::message()`.
- Formatting (prelude): `flatten_error(&err)` (`field_errors` / `form_errors` for forms),
  `treeify_error(&err)`, `prettify_error(&err)`.
- Translations (feature `i18n` = en, ru, de, es; `i18n-<lang>` adds one, `i18n-all` all 29):
  `vld::i18n::translate_error(&err, &vld::i18n::translator("ru-RU"))`. Custom messages are
  kept, only built-in templates are translated; `vld::i18n::MapResolver` for your own table.
- Secrets: `.redact()` on any schema makes `received` `"[redacted]"`
  (`vld::error::REDACTED`) in `Display`, `Debug`, serialized errors, HTTP bodies and LLM
  feedback. Redact the outermost schema that sees the value
  (`vld::array(vld::string()).unique().redact()`).
- Web adapters turn a `VldError` into a 422 body with `message`, `path`, `code` per issue;
  never return `err.to_string()` with `received` values to clients.
- Build errors yourself: `VldError::new()`, `push(code, msg)`, `with_prefix(..)`, `merge(..)`.

Docs: https://s00d.github.io/vld/errors/overview, https://s00d.github.io/vld/errors/issue-codes,
https://s00d.github.io/vld/errors/custom-messages, https://s00d.github.io/vld/errors/i18n,
https://s00d.github.io/vld/guides/security#secrets-in-errors

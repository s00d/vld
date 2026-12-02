# Config, env, CLI, Tauri (vld-app)

`vld-app = { version = "0.10", features = [..] }`. Every source is text-heavy: the modules
coerce values by the schema (`PORT=8080` is a number for `vld::u16()`), and errors name the
key or variable. Never parse env / config strings into numbers yourself.

| Module | Feature | API |
|---|---|---|
| `vld_app::config` | `config-rs` (config 0.15) | `from_config::<T>(&config)`, `from_builder::<T>(builder)` |
| `vld_app::config` | `figment` (figment 0.10) | `from_figment::<T>(&figment)` |
| `vld_app::env` | `env` | `from_env::<T>()`, `from_env_prefixed::<T>("APP_")`, `from_vars(..)` |
| `vld_app::env` | `dotenv` | `from_dotenv::<T>(".env")`, `read_dotenv(path)` |
| `vld_app::clap` | `clap` (clap 4, turns on `vld/derive`) | `validate(&cli)`, `validate_cli(&cli)`, `validate_or_exit(&cli)` |
| `vld_app::tauri` | — (no `tauri` dependency) | `validate::<T>(value)`, `validate_args::<T>(json)`, `VldPayload<T>`, `VldTauriError` |

```rust
use vld_app::env::from_env_prefixed;

vld::schema! {
    #[derive(Debug)]
    pub struct Settings {
        pub port: u16 => vld::u16().min(1024),
        pub database_url: String => vld::string().min(1).redact(), // url() is http(s) only
    }
}
let settings: Settings = from_env_prefixed("APP_")?; // APP_PORT, APP_DATABASE_URL
```

- env: the prefix is stripped, the rest lower-cased, and `__` nests (`APP_DB__POOL_SIZE` →
  `{"db": {"pool_size": ..}}`), so field names are lower snake case.
- clap: put `#[derive(Parser, serde::Serialize, Validate)]` and `#[vld(..)]` on the clap
  struct itself; `validate_or_exit` prints clap-style errors and exits.
- Tauri: return `Result<_, VldTauriError>` from a command so the frontend gets the issues
  as JSON; `VldPayload<T>` validates the command argument.
- Secrets read from env or config get `.redact()`.

Docs: https://s00d.github.io/vld/integrations/config-cli/config,
https://s00d.github.io/vld/integrations/config-cli/env, https://s00d.github.io/vld/integrations/config-cli/clap,
https://s00d.github.io/vld/integrations/ui/tauri

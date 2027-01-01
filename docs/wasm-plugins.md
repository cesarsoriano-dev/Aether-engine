# Sandboxed WASM Plugins (`wasmi`)

Aether Engine supports strictly sandboxed, on-demand WebAssembly widget plugins powered by `wasmi` (`0.46`) behind an **opt-in Cargo feature** (`wasm-plugins`). Default release builds do **not** compile `wasmi` (and never use `wasmtime`).

## Building with `wasm-plugins`

Default build (`wasmi` excluded, zero plugin runtime overhead):

```bash
cargo build --release --workspace
```

Feature-enabled build and verification:

```bash
cargo clippy -p aether-core -p aetherd --all-targets --features wasm-plugins -- -D warnings
cargo nextest run -p aether-core -p aetherd --features wasm-plugins --no-fail-fast
cargo build --release -p aetherd --features wasm-plugins
```

## Plugin Directory & `plugin.json` Schema

Plugins live under `$XDG_CONFIG_HOME/aether/plugins/<plugin-id>/` with a regular non-symlink `plugin.json` manifest:

```json
{
  "id": "cpu-widget",
  "version": "1.0.0",
  "entry_wasm": "bin/widget.wasm",
  "max_memory_mib": 16,
  "fuel_budget": 500000,
  "timeout_ms": 200,
  "permissions": ["read_system_metrics", "emit_widget_metric"]
}
```

## Hard Resource & Security Caps (Fail-Closed)

| Guard | Hard Limit |
| :--- | :--- |
| Binary Magic Header | Exact 8-byte `\0asm\x01\0\0\0` (`WASM_MAGIC_HEADER`) |
| `.wasm` Binary Size | `<= 4 MiB` (`MAX_WASM_BINARY_BYTES`) |
| Linear Memory | `<= 32 MiB` (`MAX_WASM_MEMORY_MIB`, enforced via `StoreLimitsBuilder`) |
| Fuel Budget | `<= 10,000,000` (`MAX_WASM_FUEL_BUDGET`, via `Config::consume_fuel(true)` + `Store::set_fuel`) |
| Execution Timeout | `<= 500 ms` (`MAX_WASM_TIMEOUT_MS`, bounded `spawn_blocking` + Tokio timeout) |
| Plugin ID | `1..=64` ASCII lowercase/digit/`-`/`_` chars, no traversal |
| Symlinks / Traversal | **0 symlinks** permitted across plugin root, `plugin.json`, and every segment of `entry_wasm` |
| Idle Polling | **Zero** unconditional polling timers; plugins execute strictly on-demand |

## Declarative Permissions & Host Imports

`WasmPluginPermission` is strictly declarative (`none` cannot be combined with any other permission):

| Permission | Host Import Enabled | Purpose |
| :--- | :--- | :--- |
| `none` | *(none)* | Pure computation only |
| `read_system_metrics` | *(gated capability check)* | Allows system-metric tick invocation |
| `read_clock` | `aether.aether_read_clock() -> i64` | Current Unix timestamp in seconds |
| `read_active_theme` | `aether.aether_read_theme_mode() -> i32` | Active theme mode signal |
| `emit_widget_metric` | `aether.aether_emit_metric(i32) -> i32` | Records emitted widget metric for NDJSON output |

Modules importing any undeclared or disallowed host function fail closed before instantiation. Emitted widget outputs are validated as `DeclarativeWidgetPayload` NDJSON (`sdk_version: 1`, `<= 64 KiB`, see [aether-ipc-sdk.md](aether-ipc-sdk.md)).

## CLI Workflow (`aetherctl plugin`)

```bash
aetherctl plugin list --json
aetherctl plugin validate ~/.config/aether/plugins/cpu-widget --json
aetherctl plugin inspect cpu-widget --json
aetherctl plugin smoke ~/.config/aether/plugins/cpu-widget --json
```

In default builds compiled without `--features wasm-plugins`, `list`, `validate`, and `inspect` perform full manifest, magic-header, quota, and symlink verification via pure `aether-core::wasm_sandbox`, while `smoke` / runtime execution returns an honest `FeatureDisabled("wasm-plugins")` diagnostic.

Related docs: [aether-ipc-sdk.md](aether-ipc-sdk.md), [benchmarks.md](benchmarks.md).

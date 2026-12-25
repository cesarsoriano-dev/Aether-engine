# Aether IPC SDK (`aether-ipc`)

Public, zero-overhead NDJSON contract exported by `aether_protocol::ipc_sdk` for language-agnostic external bar widgets.

## Security Contract

- **Transport:** Unix domain socket (`$XDG_RUNTIME_DIR/aether/aether.sock`, mode `0600`).
- **Authentication:** `SO_PEERCRED` same-UID check enforced via `so_peercred_allows(peer_uid, daemon_uid)`.
- **Frame Budget:** Strictly `<= 65,536` bytes (`MAX_IPC_FRAME_BYTES`) per newline-delimited JSON frame.
- **Schema Strictness:** `#[serde(deny_unknown_fields)]` on all structs and enum variants.

## Declarative Primitives

`DeclarativeWidgetPayload` supports `1..=8` elements of:

- `metric`: `{ "kind": "metric", "label": "CPU", "value": "42", "unit": "%", "accent": "#ff9e64" }`
- `sparkline`: `{ "kind": "sparkline", "label": "Trend", "samples": [12, 18, 25, 42] }` (`1..=64` points)
- `action_button`: `{ "kind": "action_button", "label": "Rebuild", "action_id": "build:trigger" }` (`[A-Za-z0-9_:-]{1..=64}`)

## Runnable Example

```bash
cargo run -p aether-protocol --example external_widget_sdk
```

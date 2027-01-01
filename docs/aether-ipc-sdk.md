# Aether IPC SDK (`aether-ipc`)

Public, zero-overhead NDJSON contract exported by `aether_protocol::ipc_sdk` for language-agnostic external bar widgets, plus an optional opt-in loopback REST & WebSocket API for local automation.

## Unix Socket Security Contract (Default)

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

## Opt-In Loopback REST & WebSocket API

Disabled by default (`LocalApiConfig.enabled = false`). When disabled, `aetherd` binds **zero** TCP listeners and spawns **zero** background tasks.

### Security & Limits

- **Loopback Only:** Rejects any non-loopback bind address (`0.0.0.0`, `::`, LAN IPs) before binding. Defaults to `127.0.0.1:39481` (or `::1`).
- **Bearer Authentication:** Requires `Authorization: Bearer <token>` (32–256 printable ASCII bytes) compared in constant time via `Zeroizing<String>` + `constant_time_eq_bytes`. Tokens are never logged or returned in API responses.
- **Request Body Cap:** Default `16 KiB` (`DEFAULT_LOCAL_API_MAX_BODY_BYTES`), hard maximum `64 KiB` (`MAX_LOCAL_API_BODY_BYTES`).
- **Rate Limiter:** Default `60` requests/minute (`DEFAULT_LOCAL_API_RATE_LIMIT_PER_MIN`).
- **WebSocket Cap:** Maximum `8` concurrent `/v1/ws` clients, bounded per-client send queue (slow consumers drop cleanly), `5 s` I/O timeouts.
- **HTTP Status Codes:** `200`, `400` (bad JSON/slug/malformed `Content-Length`/`Transfer-Encoding`), `401` (unauthorized), `404` (disallowed route), `405` (disallowed method), `413` (payload too large), `429` (rate limit / WS client limit), `431` (headers too large).

### Enable & Manage with `aetherctl api`

Generate a cryptographically strong 32-byte (64-char hex) token from `/dev/urandom` and save it atomically with mode `0600` (never pass secrets via argv):

```bash
aetherctl api generate-token --save --json
```

Create `~/.config/aether/local-api.json`:

```json
{
  "enabled": true,
  "bind_addr": "127.0.0.1",
  "port": 39481,
  "max_body_bytes": 16384,
  "max_requests_per_minute": 60
}
```

Inspect runtime status (never prints the secret token):

```bash
aetherctl api status --json
aetherctl status --json
```

### REST Examples

```bash
TOKEN="$(cat "${XDG_CONFIG_HOME:-$HOME/.config}/aether/local-api.token")"

curl -sS -H "Authorization: Bearer ${TOKEN}" \
  http://127.0.0.1:39481/v1/status

curl -sS -H "Authorization: Bearer ${TOKEN}" \
  http://127.0.0.1:39481/v1/theme

curl -sS -X POST \
  -H "Authorization: Bearer ${TOKEN}" \
  -H "Content-Type: application/json" \
  -d '{"theme_id":"obsidian-eden"}' \
  http://127.0.0.1:39481/v1/theme
```

- `GET /v1/status` returns strictly 5 sanitized fields: `active_edition`, `active_theme`, `mode`, `compositor`, and `local_api_enabled`.
- `GET /v1/theme` returns `active_theme`, `mode`, `accent_color`, and `installed_themes`.
- `POST /v1/theme` validates `theme_id` via `ThemeId::new` and applies it through `aetherd`.

### WebSocket Event Stream (`GET /v1/ws`)

Requires the same `Authorization: Bearer ${TOKEN}` header during the RFC 6455 upgrade handshake. Forwards **only** sanitized public events:
- `theme_changed`
- `edition_changed`
- `workspace_changed`

Sensitive events (full state snapshots, clipboard, notifications, Wi-Fi/account payloads) are never broadcast on `/v1/ws`. Client `Ping` frames receive matching `Pong` replies; `Close` frames terminate cleanly and release the client slot.

Related docs: [benchmarks.md](benchmarks.md), [wasm-plugins.md](wasm-plugins.md).

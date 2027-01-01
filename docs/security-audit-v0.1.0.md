# Security Audit — Aether Engine v0.1.0

Automated static and regression security audit covering `aether-protocol`, `aether-core`, `aether-compositor`, `aetherd`, and `aetherctl` (Prompt 098/100).

## Verified Security Controls

| Control | Implementation | Verification |
| :--- | :--- | :--- |
| Memory Safety | `unsafe_code = "forbid"` in workspace `[workspace.lints.rust]` | `0` `unsafe` blocks/fns/impls across `crates/*/src/` |
| Zero Shell Interpolation | Typed `std::process::Command` / `tokio::process::Command` argv arrays | `0` `sh -c` / `bash -c` invocations in `crates/*/src/` |
| Panic-Free Production Rust | `unwrap_used`, `expect_used`, `panic` set to `deny` in workspace Clippy lints | `cargo clippy --workspace --all-targets -- -D warnings` |
| Unix IPC Isolation | `$XDG_RUNTIME_DIR/aether/aether.sock` (`0700` dir / `0600` socket) + `SO_PEERCRED` same-UID check | `aether-protocol::ipc` + `aetherd` server tests |
| Secret Handling | `Zeroizing<String>`, redacted `Debug` (`[REDACTED]`), constant-time comparison, atomic `0600` token files, zero tokens in argv | `security_invariants_v010.rs`, `local_api_security.rs` |
| Loopback REST/WS API | Disabled by default (`enabled: false`), rejects `0.0.0.0`/`::`/LAN binds, `60 req/min`, `16/64 KiB` body cap, `<= 8` WS clients, sanitized event allowlist | `local_api_security.rs`, `local_api_server` unit tests |
| Anti-Zip-Bomb Supply Chain | `<= 50 MiB` unpacked, `<= 50` files, `0` symlinks, SHA-256 sidecar verification, optional Ed25519 signing | `supply_chain_security.rs`, `theme_creation_studio_contract.rs` |
| Path Traversal & Symlinks | `SafeRelativePath` + `symlink_metadata` checks across `supply_chain`, `portal_gen`, `markdown_notes`, and `wasm_sandbox` | `security_invariants_v010.rs` |
| Process Signal Guardrails | Rejects PID `<= 1`, foreign UID, protected PID list, and protected daemon names (`aetherd`, `systemd`) | `security_invariants_v010.rs` |
| Compositor Codegen Hygiene | Strict validation/sanitization for River `xcursor-theme`, Qtile Python palette, and AwesomeWM Lua table | `crates/aether-compositor/tests/security_codegen.rs` |
| WASM Sandbox (`wasm-plugins`) | Optional `wasmi` (default OFF, zero `wasmtime`), `\0asm\x01\0\0\0` magic, `4 MiB` binary, `32 MiB` RAM, `10M` fuel, `500 ms` timeout, permission-gated host links | `wasmi_runtime.rs`, `plugin_host_contract.rs` |

## Supply-Chain Advisory Check (`cargo deny`)

- `cargo-deny` is **not installed** in the local build environment used for this audit, so automated RUSTSEC advisory checking was not executed locally.
- Run `cargo deny check` in CI or after installing `cargo-deny` (`cargo install cargo-deny --locked`) against the repository's `deny.toml` before cutting a public release tag.
- No unrequested dependency upgrades were made to `Cargo.toml` or `Cargo.lock` during this audit.

## Regression Suites

- `crates/aether-core/tests/security_invariants_v010.rs`
- `crates/aether-compositor/tests/security_codegen.rs`
- `crates/aetherd/tests/local_api_security.rs`
- `crates/aetherd/tests/plugin_host_contract.rs`

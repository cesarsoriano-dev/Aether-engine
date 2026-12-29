# Security Policy

## Supported Versions

Security fixes are applied to the latest commit on `main` and the most recent tagged release.

| Version | Supported |
| :--- | :---: |
| `main` / latest release | Yes |
| Older snapshots | No |

## Security Architecture Highlights

Aether Engine is engineered with defense-in-depth defaults:

- **Memory safety:** `#![forbid(unsafe_code)]` across the Rust workspace, with zero `unwrap()` / `expect()` / `panic!` calls in production paths.
- **IPC isolation:** The daemon Unix socket is created with `0600` permissions, verified with `SO_PEERCRED` UID checks, and bounded to `64 KiB` NDJSON frames.
- **Secrets hygiene:** Sensitive values use `Zeroizing` / `RedactedSecret`; password changes require a 2-step PAM + PTY re-authentication token (`120 s`, single-use).
- **Supply-chain hardening:** Theme bundles support Ed25519 signature verification, streaming SHA-256 validation, anti Zip-Slip path sanitization, anti Zip-Bomb quotas (`≤ 50 MiB` uncompressed, `≤ 50` files), and zero symlinks.
- **Lockscreen resilience:** Isolated supervised lockscreen with `< 500 ms` fail-safe fallback.

## Reporting a Vulnerability

**Please do not open a public GitHub Issue for security vulnerabilities.**

1. Use **GitHub Private Vulnerability Reporting** under the repository's **Security → Advisories → Report a vulnerability** tab.
2. Include:
   - Affected component (`aetherd`, `aetherctl`, `aether-core`, `shell/`, or `install.sh`).
   - Clear reproduction steps or proof-of-concept.
   - Compositor, distro, and commit hash (`git rev-parse --short HEAD`).
3. You will receive an acknowledgement within **72 hours** and coordinated disclosure once a fix is verified.

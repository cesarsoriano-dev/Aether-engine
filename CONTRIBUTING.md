# Contributing to Aether Engine

Thank you for your interest in **Aether Engine**! Whether you are fixing a bug, improving Wayland compositor support, refining Qt6/QML UX, or crafting a new native theme, this guide will help you get your PR merged smoothly.

## Quick Setup

```bash
git clone https://github.com/cesarsoriano-dev/Aether-engine.git
cd Aether-engine
```

## Engineering Standards

1. **Rust safety:** Keep `unsafe_code = "forbid"` and avoid `unwrap()`, `expect()`, or `panic!` in production code.
2. **Zero-Idle discipline:** Never introduce `FrameAnimation` loops or unconditional timers in `shell/`. Idle wakeups must remain `0.0/s`.
3. **Multi-compositor purity:** Avoid hardcoding Hyprland-only behavior in shared shell overlays (`AetherFiles`, `AetherSettingsHub`, popovers).
4. **Theme tokens & i18n:** Use active theme tokens instead of hardcoded hex colors in QML, and maintain exact **15/15** key parity in `shell/bridge/i18n/lang/*.json` (alphabetical order).
5. **Installer changes:** Keep `install.sh` and `scripts/installer/*.sh` POSIX/Bash 5+ portable (`set -euo pipefail`, zero hardcoded personal paths, 6-locale i18n parity).

## Pre-PR Verification Gates

Run the relevant checks before opening a Pull Request:

```bash
# Rust formatting, lints, and test suite
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace --no-fail-fast

# Offline Zero-Idle & performance budgets
cargo build --release -p aetherctl
./target/release/aetherctl bench --offline --report json --shell-dir shell --check-budgets

# QML lint (if shell/ was modified)
/usr/lib/qt6/bin/qmllint -I shell shell/shell.qml

# Installer isolated E2E suite (if install.sh or scripts/installer/ was modified)
./scripts/installer/test_installer.sh
```

## Submitting a New Theme

You do not need to know Rust to contribute a theme:

1. Check the starter templates and guidelines in [`docs/creator-kit/README.md`](./docs/creator-kit/README.md) ([Español](./docs/creator-kit/README.es.md)).
2. Keep your theme under **50 MiB uncompressed**, **50 files**, **0 symlinks**, and passing **APCA `|Lc| ≥ 75`** contrast.
3. Validate locally:
   ```bash
   aetherctl validate themes/<your-theme>/manifest.json
   aetherctl theme audit themes/<your-theme>
   ```
4. Open a PR using the **Theme Submission** template and include a screenshot of your theme live on desktop.

## License

By contributing, you agree that your contributions will be dual-licensed under **MIT OR Apache-2.0** (see [LICENSE-MIT](./LICENSE-MIT) and [LICENSE-APACHE](./LICENSE-APACHE)).

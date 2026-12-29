## Summary

- What does this PR change and why?

## Verification Checklist

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo nextest run --workspace --no-fail-fast`
- [ ] `./target/release/aetherctl bench --offline --report json --shell-dir shell --check-budgets` (`0.0 wakeups/s`)
- [ ] `/usr/lib/qt6/bin/qmllint -I shell` (if QML files were modified)
- [ ] `./scripts/installer/test_installer.sh` (if installer scripts were modified)
- [ ] Zero new `unsafe`, `unwrap()`, `expect()`, or `panic!` in production paths

## Screenshots / Notes (if UI changed)

<!-- Attach before/after screenshots for dark and light themes if applicable. -->

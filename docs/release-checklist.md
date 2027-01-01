# Aether Engine Release Checklist

Repeat these exact checks before cutting any `v*` release tag (e.g., `v0.1.0`).

## 1. Pre-Tag Verification

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace --no-fail-fast
cargo build --release --workspace
./target/release/aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

If `cargo-deny` is installed:

```sh
cargo deny check
```

Confirm `docs/window-multitasking.md`, `README.md`, and `README.es.md` have zero broken links and `CITATION.cff` matches the release version.

## 2. Tag & Publish Release (Triggers `.github/workflows/release.yml`)

```sh
git status -s
git tag -s v0.1.0 -m "Aether Engine v0.1.0"
git push origin main --tags
```

Wait for `.github/workflows/release.yml` (`ubuntu-22.04`) to publish:
- `aether-engine-v0.1.0-x86_64-linux-gnu.tar.zst`
- `aether-engine-v0.1.0-x86_64-linux-gnu.tar.gz`
- `SHA256SUMS`

## 3. Update AUR `PKGBUILD-bin` Checksums

1. Download `SHA256SUMS` from the published GitHub Release.
2. Update `pkgver` and `sha256sums_x86_64` in `packaging/arch/PKGBUILD-bin`.
3. Regenerate `.SRCINFO`:

```sh
makepkg --printsrcinfo > .SRCINFO
```

## 4. Refresh GitHub Pages 53-Theme Gallery

```sh
./target/release/aetherctl portal build --themes-root themes --out docs
```

Verify `docs/index.html` renders cleanly and commit updated gallery assets before publishing Pages.

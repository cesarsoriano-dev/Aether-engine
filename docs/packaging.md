# Packaging, Prebuilt Releases, User-Space Setup & Demo VM

## Interactive 53-Theme Gallery

Browse all 53 native themes, filter by mode/family, and copy edition install commands on GitHub Pages:

- Live gallery: `https://cesarsoriano-dev.github.io/Aether-engine/`
- Local verification: `./scripts/verify-pages-gallery.sh`

## Prebuilt GitHub Release Binaries (5-Second Install)

Prebuilt `x86_64-linux-gnu` archives (`.tar.zst` and `.tar.gz`) with `SHA256SUMS` are published automatically on `v*` tags via [.github/workflows/release.yml](../.github/workflows/release.yml).

`install.sh --prebuilt` downloads the archive and `SHA256SUMS` over HTTPS (`--proto '=https' --tlsv1.2`) into a private `mktemp -d`, verifies `sha256sum -c` strictly **before** extraction, and installs `aetherd` and `aetherctl` atomically to `~/.local/bin/`:

```bash
./install.sh --edition hyprland --prebuilt
./install.sh --edition i3 --prebuilt --release-tag latest
./install.sh --edition niri --prebuilt --dry-run
```

Pass `--from-source` to compile locally instead of fetching release binaries.

## Arch Linux / AUR Split Packages

[packaging/arch/PKGBUILD-bin](../packaging/arch/PKGBUILD-bin) splits the release tarball into 8 minimal packages so you install only what your compositor needs:

- Core (no Quickshell): `aether-engine-bin` (`aetherd`, `aetherctl`, `aetherd.service`, `editions/`)
- Tier 1/2 Wayland editions: `aether-engine-hyprland`, `aether-engine-niri`, `aether-engine-sway`, `aether-engine-river`, `aether-engine-labwc`, `aether-engine-mangowc`
- Tier 3 X11 / Theme Bridge (no Quickshell): `aether-engine-x11-bridge`

Update `pkgver`, `sha256sums`, and `.SRCINFO` on each release via [packaging/arch/update-aur-checksums.sh](../packaging/arch/update-aur-checksums.sh):

```bash
./packaging/arch/update-aur-checksums.sh 0.1.0 SHA256SUMS
```

Source-build packaging remains available in [packaging/arch/PKGBUILD](../packaging/arch/PKGBUILD).

## Fedora & openSUSE RPM Specs

Both specs separate core (`aetherd`, `aetherctl`, `aetherd.service`, `editions/`, `LICENSE-*`), `wayland-shell` (`shell/`, `aether-shell.service`, `quickshell`), and 11 `noarch` edition snippet subpackages (Tier 3 editions require only core):

- Fedora: [packaging/fedora/aether-engine.spec](../packaging/fedora/aether-engine.spec)
- openSUSE: [packaging/opensuse/aether-engine.spec](../packaging/opensuse/aether-engine.spec)

## NixOS / Home Manager Flake

Evaluate or build directly from [flake.nix](../flake.nix):

```bash
nix build .#aether-engine
nix develop
```

In Home Manager ([packaging/nixos/home-manager-module.nix](../packaging/nixos/home-manager-module.nix)), select your edition declaratively:

```nix
programs.aether-engine = {
  enable = true;
  edition = "niri"; # hyprland | niri | sway | river | labwc | mangowc | i3 | bspwm | openbox | qtile | awesome
  enableBootCursorHydration = true;
};
```

Tier 1/2 Wayland editions enable both `aetherd.service` (`Type=notify`, `WatchdogSec=15`) and `aether-shell.service`. Tier 3 editions enable **only** `aetherd.service` with zero Quickshell dependency. Legacy `services.aether-engine` options remain supported.

## Ubuntu / Debian / Linux Mint (`apt-get` Honesty Policy)

`./install.sh` inspects `/etc/os-release` without modifying `apt` sources:

- **Ubuntu 24.10+ & Debian Testing (Trixie/Sid):** Supported via assisted `apt-get` dependencies + verified `--prebuilt` binaries for all 11 editions.
- **Linux Mint, Debian Stable (Bookworm or older), & Ubuntu <= 24.04:**
  - **Tier 1/2 Wayland editions** are **refused cleanly** because packaged Qt6/Quickshell versions are too old.
  - **Tier 3 Theme Bridge editions** (`i3`, `bspwm`, `openbox`, `qtile`, `awesome`) **are allowed** via `--prebuilt` since they do not require Quickshell.

## Native User-Space Installer

Install binaries, shell files, desktop handler, and systemd user units without modifying system directories:

```bash
./packaging/aether-setup.sh --dry-run
./packaging/aether-setup.sh --apply
```

## 2-Minute Isolated Demo VM / NixOS Live ISO (`#98`)

Use [scripts/build-demo-vm.sh](../scripts/build-demo-vm.sh) to inspect host virtualization capabilities and produce an isolated QEMU image or NixOS flake build without touching host configuration:

```bash
./scripts/build-demo-vm.sh --mode qemu --arch x86_64 --out /tmp/aether-demo --dry-run
./scripts/build-demo-vm.sh --mode nix-iso --arch x86_64 --out /tmp/aether-iso --dry-run
```

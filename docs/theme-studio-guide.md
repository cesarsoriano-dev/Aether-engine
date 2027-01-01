# Theme Studio & Custom Creation Guide

Turn any wallpaper into an APCA-verified, shareable Aether theme in seconds—either with one CLI command or inside the visual 3-column Theme Studio. Everything stays non-destructive, strictly budgeted against supply-chain limits, and reversible.

## 1. One-Command Wallpaper Theming

Generate a complete, validated Schema v2 theme directly from a local wallpaper image:

```bash
aetherctl theme from-wallpaper ~/Pictures/evergreen-dusk.jpg \
  --mascot evergreen \
  --mode auto \
  --variant balanced \
  --panel-transition origami-fold \
  --surface-grain paper-fiber \
  --apply
```

Key flags:

- `--id <slug>` / `--name <display>`: Optional identifiers (Latin accents are folded automatically, e.g., `"Bosque Neón"` → `bosque-neon`). When omitted, Aether derives `chameleon-<stem>`.
- `--mode auto|dark|light`: Automatically detects dark vs. light mood or forces one.
- `--variant balanced|vibrant|soft`: Chooses one of three OKLCH extractions; every variant enforces **APCA `|Lc| >= 75`** via hue-preserving lightness correction.
- `--mascot <theme-id>`: Reuses an existing theme's mascot pack without duplicating files.
- `--panel-transition auto|none|pixel-dissolve|ink-wipe|origami-fold|holo-scan`: Sets the zero-idle `.frag.qsb` panel transition preset.
- `--surface-grain auto|none|bayer-dither|paper-fiber|film-subtle`: Sets the `64×64` tileable surface texture preset.
- `--apply`: Activates the generated theme immediately after saving it under `$XDG_STATE_HOME/aether/themes/generated/`.
- `--json`: Prints structured output for scripting.

## 2. Visual 3-Column Theme Studio (`aetherctl studio`)

Launch the studio UI from any running session:

```bash
aetherctl studio
```

Layout (`minimumWidth: 1120`):

1. **Top Bar**
   - Live kebab-case Theme ID and Dark/Light mode switch.
   - **APCA Traffic Light**: Reports live base-text contrast against the `|Lc| >= 75` threshold, turns semantic warning when contrast drops below target, and offers a 1-click **Auto-Fix** backed by Rust OKLCH correction.
   - **15 s Live Preview Safety Net**: Tests your draft live on the desktop with a countdown progress bar. If you do not click **Keep Preview** before the 15-second timer expires, `aetherd` atomically reverts to your previous theme so a broken draft can never strand your session.
2. **Assets Column (Left)**
   - Drag-and-drop or browse Dropzones for the static wallpaper, optional `.webm` live wallpaper, and desktop / fetch `.webp` mascots.
   - Toggles for **Pixel Art Mode** (nearest-neighbor preview scaling) and reusing the desktop mascot for fetch.
3. **Preview & Quota Column (Center)**
   - Live miniature **Desktop** (with optional tiled surface grain) and **Terminal (AetherFetch v2)** canvases plus ANSI swatches.
   - Real-time **Anti-Zip-Bomb Security Quota Bar**: Tracks unpacked size (`<= 50 MiB`), file count (`<= 50`), symlink count (`0`), and any validation violations. Bars escalate visually at `>= 85%` (warning) and `>= 100%` or invalid (danger).
4. **Palette & Export Column (Right)**
   - Select between the 3 extracted OKLCH variants (`Balanced`, `Vibrant`, `Soft`), fine-tune swatch hex values, and pick `panel_transition`, `surface_grain`, `clock_silhouette`, and PCM audio profile.
   - Export emits `<theme-id>.aether.tar.zst` and `<theme-id>.aether.tar.zst.sha256`. Click the footer SHA-256 chip to copy the digest in one click.

## 3. Safe Opt-In App Palette Sync & Rollback

Aether renders isolated OKLCH palette exports for **10 desktop targets** under `$XDG_STATE_HOME/aether/generated/apps/`:

- Terminals & editors: `kitty`, `ghostty`, `alacritty`, `neovim`, `btop`, `starship`
- Toolkits: `gtk3`, `gtk4` (libadwaita-safe `@define-color` tokens), `qt6ct`, and `kvantum` (`aether.kvconfig`)

Inspect, link, and revert safely without losing your personal configs (pre-existing files are backed up as `.aether.bak`):

```bash
aetherctl apps status
aetherctl apps sync kitty
aetherctl apps sync ghostty
aetherctl apps rollback kitty
aetherctl restore
```

- `aetherctl apps status` prints link state, generated file paths, and non-destructive include hints.
- `aetherctl apps sync <target>` atomically symlinks a single target (or omit `<target>` to sync non-opt-in targets).
- `aetherctl apps rollback <target>` removes the Aether symlink (and Ghostty's managed block) and restores your original file verbatim.
- `aetherctl restore` rolls `$XDG_STATE_HOME/aether/generated/` back to the latest snapshot (`--snapshot <dir>` for an explicit snapshot).

## 4. Packaging & Publishing a Community Theme

Before sharing a custom theme, audit and pack it with the Anti-Zip-Bomb gates:

```bash
aetherctl theme pack ~/my-theme --audit-only --json
aetherctl theme pack ~/my-theme --out ./dist --json
```

`theme pack` fails closed if the directory contains any symlink, exceeds **50 files**, exceeds **50 MiB** unpacked, fails Schema v2 validation, or misses APCA contrast thresholds. On success it writes `<id>.aether.tar.zst` and `<id>.aether.tar.zst.sha256`.

For full asset templates (Figma/Krita/Aseprite safe zones, dual Hyprcursor/XCursor builds, `aether-icon-forge`, optional Ed25519 signing, and the Pull Request checklist), see [docs/creator-kit/README.md](creator-kit/README.md).

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.jpg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/banner-light.png">
    <img alt="Aether Engine" src="docs/assets/banner-dark.jpg" width="880">
  </picture>

  <h3>One Rust daemon. 53 native themes. <code>0.0</code> idle wakeups/s.</h3>
  <p>
    <strong>A cohesive, Zero-Idle Linux desktop engine built with Rust 2024, Qt6/QML (Quickshell), and GLSL 440.</strong><br>
    Switch entire desktop worlds—wallpapers, OKLCH palettes, bar shaders, cursors, icons, pets &amp; UI sounds—in milliseconds.
  </p>

  <p>
    <a href="README.md"><strong>English</strong></a> ·
    <a href="README.es.md">Español</a>
  </p>

  <p>
    <a href="https://github.com/cesarsoriano-dev/Aether-engine/actions/workflows/ci.yml"><img src="https://github.com/cesarsoriano-dev/Aether-engine/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <img src="https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust" alt="Rust 2024">
    <img src="https://img.shields.io/badge/UI-Qt6%2FQML%20(Quickshell)-41CD52?style=flat-square&logo=qt" alt="Qt6/QML">
    <img src="https://img.shields.io/badge/Idle-0.0%20wakeups%2Fs-00C853?style=flat-square" alt="Zero-Idle">
    <img src="https://img.shields.io/badge/unsafe__code-forbid-0284C7?style=flat-square" alt="No Unsafe">
    <img src="https://img.shields.io/badge/tests-1034%2F1034%20passing-10B981?style=flat-square" alt="Tests Passing">
    <img src="https://img.shields.io/badge/themes-53%20native-8B5CF6?style=flat-square" alt="53 Native Themes">
    <img src="https://img.shields.io/badge/editions-11%20modular-06B6D4?style=flat-square" alt="11 Modular Editions">
    <img src="https://img.shields.io/badge/i18n-15%20languages%20%2B%20RTL-EC4899?style=flat-square" alt="15 Languages + RTL">
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-3B82F6?style=flat-square" alt="License"></a>
  </p>

  <p>
    <a href="https://cesarsoriano-dev.github.io/Aether-engine/">53-Theme Web Gallery</a> ·
    <a href="#53-native-themes-built-in">Themes</a> ·
    <a href="#signature-identity-pets-cursors--freedom-of-choice">Signature Craft</a> ·
    <a href="#live-previews">Live Previews</a> ·
    <a href="#what-makes-it-different">Features</a> ·
    <a href="#architecture--compositor-support">Architecture</a> ·
    <a href="#installation">Install</a> ·
    <a href="#keyboard-shortcuts">Shortcuts</a>
  </p>
</div>

<br>

<div align="center">
  <img src="docs/assets/demos/demo-hero.webp" alt="Aether Engine Live Desktop Showcase" width="880">
  <br>
  <sub><em>Pixel Art cauldron → Theme Picker → FastPicker → Lo-fi train → rainy balcony with animated pet &amp; GLSL 440 transitions.</em></sub>
</div>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Why Aether Engine Exists

Building a modern Wayland desktop usually means duct-taping six unrelated tools together: a bar here, a launcher there, a notification daemon, a wallpaper script, fragile terminal color hooks, and a lockscreen you hope never hangs. It looks great in a screenshot—until your laptop fan spins up while reading a PDF, or one update breaks half your rice.

**Aether Engine** replaces that fragile glue with a **single, event-driven desktop platform**:

- One lightweight Rust daemon (**`aetherd`**) owns state, validates themes, derives contrast-safe colors, and talks natively to your compositor.
- One reactive Qt6/QML shell (**`Quickshell`**) redraws only what actually changes—and goes dead silent the moment you stop touching it.
- One CLI (**`aetherctl`**) gives you, your keybinds, and your scripts full control over the same hardened Unix socket.

<br>

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/benchmarks-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/benchmarks-light.svg">
    <img src="docs/assets/benchmarks-dark.svg" alt="Aether Engine Verified Benchmarks Chart" width="900">
  </picture>
</div>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## 53 Native Themes Built In

Stop hunting for matching wallpapers, cursors, icon packs, and color schemes across five websites. **Aether Engine ships with 53 curated native themes (`34 Dark` · `19 Light`)**—every single one switches your **static &amp; live VP9 wallpapers, OKLCH/APCA UI palette, GLSL 440 bar shader, dual Hyprcursor/XCursor pack, 64 forged SVG icons, animated desktop pet, terminal fetch sprite, and procedural PCM sound profile** in one click or one command (`aetherctl theme apply <id>`).

<div align="center">
  <img src="docs/assets/themes-showcase.jpg" alt="Aether Engine 53 Native Themes Showcase" width="900">
</div>

<br>

| Collection | Palette | Count | Aesthetic &amp; Signature Mood | Featured Themes |
| :--- | :---: | :---: | :--- | :--- |
| **Nature, Botanical &amp; Atmospheric** | ![Nature](https://img.shields.io/badge/Nature-10B981?style=flat-square) | **14** | Deep forests, alpine peaks, auroras, sunlit meadows &amp; ocean depths | `evergreen`, `sunflower-haven`, `inti-andes`, `polar-aurora`, `glacial`, `aquascape`, `abyssal-dive`, `biolum-mycelium` |
| **Light, Paper &amp; Cozy Editorial** | ![Light](https://img.shields.io/badge/Light%20%26%20Cozy-F59E0B?style=flat-square) | **11** | High-contrast paper, matcha ceramic, pastel clouds, Bauhaus &amp; warm terracotta | `matcha-latte`, `e-ink-paper`, `bauhaus-swiss`, `sakura-cherry`, `terracotta-dune`, `cottage-berry`, `strawberry-milk`, `peach-cloud` |
| **Dark Editorial, Myth &amp; Craft** | ![Craft](https://img.shields.io/badge/Craft%20%26%20Myth-8B5CF6?style=flat-square) | **10** | Gold-veined kintsugi, stained glass, brass clockwork, noir art deco &amp; classical heritage | `kintsugi-lacquer`, `stained-cathedral`, `dark-academia`, `clockwork-brass`, `noir-artdeco`, `sparta`, `hellas-polychroma`, `espresso-craft` |
| **Pixel Art &amp; Retro Gaming** | ![Pixel](https://img.shields.io/badge/Pixel%20%26%20Retro-EC4899?style=flat-square) | **7** | Crisp nearest-neighbor pixel worlds, CRT phosphor, handheld DMG sage &amp; lo-fi rain | `pixel-dungeon`, `pixel-lofi`, `pixel-valley`, `pixel-arcade`, `gameboy-sage`, `cyber-bit`, `crt-phosphor` |
| **Cosmic, Sci-Fi &amp; Dev** | ![Cosmic](https://img.shields.io/badge/Cosmic%20%26%20Dev-0284C7?style=flat-square) | **6** | Black-hole accretion disks, CAD blueprints, kernel minimal &amp; neon synthwave | `event-horizon`, `deep-cosmos`, `chrono-eclipse`, `synthwave-84`, `blueprint-cad`, `kernel-dev` |
| **Prismatic, Pop &amp; Surreal Art** | ![Prism](https://img.shields.io/badge/Prismatic%20Art-06B6D4?style=flat-square) | **5** | Iridescent bismuth crystals, chromatic prisms, pop halftone &amp; hypnotic mandalas | `bismuth-paradox`, `prog-prism`, `chroma-flow`, `acid-mandala`, `psychedelic-gears`, `pop-halftone` *(light)* |

<details>
<summary><strong>Browse the complete directory of all 53 native themes (34 Dark · 19 Light)</strong></summary>

<br>

| # | Theme | ID | Mode | Aesthetic / Mood |
| :---: | :--- | :--- | :---: | :--- |
| 1 | **Abyssal Dive** | `abyssal-dive` | Dark | Deep-sea bioluminescence &amp; abyssal teal |
| 2 | **Acid Mandala** | `acid-mandala` | Dark | Psychedelic geometric neon &amp; chameleon |
| 3 | **Analog Dread** | `analog-dread` | Dark | Moody VHS / analog horror atmosphere |
| 4 | **Aquascape** | `aquascape` | Dark | Tranquil aquatic flora &amp; emerald water |
| 5 | **Bauhaus Swiss** | `bauhaus-swiss` | Light | Bold modernist grid &amp; Swiss primary accents |
| 6 | **Biolum Mycelium** | `biolum-mycelium` | Dark | Glowing nocturnal fungi &amp; axolotl cave |
| 7 | **Bismuth Paradox** | `bismuth-paradox` | Dark | Iridescent crystal geometry (`prism_spectrum`) |
| 8 | **Blueprint CAD** | `blueprint-cad` | Dark | Technical drafting grid &amp; engineering cyan |
| 9 | **Chroma Flow** | `chroma-flow` | Dark | Fluid iridescent gradients &amp; spectral light |
| 10 | **Chrono Eclipse** | `chrono-eclipse` | Dark | Total solar eclipse corona &amp; obsidian sky |
| 11 | **Clockwork Brass** | `clockwork-brass` | Dark | Steampunk gears, warm brass &amp; amber glow |
| 12 | **Cottage Berry** | `cottage-berry` | Light | Cozy pastoral berry tones &amp; warm cream |
| 13 | **CRT Phosphor** | `crt-phosphor` | Dark | Classic green phosphor terminal scanlines |
| 14 | **Cyber Bit** | `cyber-bit` | Dark | Cyberpunk pixel metropolis &amp; neon monorail |
| 15 | **Dark Academia** | `dark-academia` | Dark | Candlelit library, leather &amp; mahogany |
| 16 | **Deep Cosmos** | `deep-cosmos` | Dark | Starfield nebulae &amp; astronaut exploration |
| 17 | **E-Ink Paper** | `e-ink-paper` | Light | Distraction-free monochrome e-reader paper |
| 18 | **Espresso Craft** | `espresso-craft` | Dark | Warm roasted coffee, walnut &amp; crema |
| 19 | **Event Horizon** | `event-horizon` | Dark | Relativistic black hole &amp; molten gold arc |
| 20 | **Evergreen** | `evergreen` | Dark | Misty Nordic pine forest &amp; moss emerald |
| 21 | **Frutiger Aqua** | `frutiger-aqua` | Light | Glossy 2000s aqua glass, bubbles &amp; sky |
| 22 | **Gameboy Sage** | `gameboy-sage` | Light | Classic handheld olive-sage monochrome |
| 23 | **Glacial** | `glacial` | Light | Crisp arctic ice shelves &amp; frost blue |
| 24 | **Hellas Polychroma** | `hellas-polychroma` | Dark | Polychrome classical marble (`prism_spectrum`) |
| 25 | **Inti Andes** | `inti-andes` | Dark | High Andean peaks, gold contours &amp; condor |
| 26 | **Kernel Dev** | `kernel-dev` | Dark | Minimalist low-glare systems engineering |
| 27 | **Kintsugi Lacquer** | `kintsugi-lacquer` | Dark | Black Japanese lacquer &amp; molten gold veins |
| 28 | **Lavender Mist** | `lavender-mist` | Light | Soft morning fog &amp; botanical lavender |
| 29 | **Lilac Dream** | `lilac-dream` | Light | Airy pastel lilac &amp; dreamy daylight |
| 30 | **Matcha Latte** | `matcha-latte` | Light | Warm linen, Japanese matcha tea &amp; Shiba |
| 31 | **Moonlight Pearl** | `moonlight-pearl` | Light | Luminous pearl white &amp; cool silver mist |
| 32 | **Noir Art Deco** | `noir-artdeco` | Dark | 1920s gold geometric luxury &amp; deep charcoal |
| 33 | **Obsidian Eden** | `obsidian-eden` | Dark | Volcanic black stone &amp; lush dark foliage |
| 34 | **Paleo Amber** | `paleo-amber` | Dark | Fossilized amber resin &amp; warm prehistoric dusk |
| 35 | **Peach Cloud** | `peach-cloud` | Light | Sunset peach pastel &amp; soft airy surfaces |
| 36 | **Pixel Arcade** | `pixel-arcade` | Dark | Vibrant 16-bit neon arcade cabinet glow |
| 37 | **Pixel Dungeon** | `pixel-dungeon` | Dark | Retro alchemy cauldron &amp; pixel wizardry |
| 38 | **Pixel Lo-Fi** | `pixel-lofi` | Dark | Rainy midnight train, vinyl &amp; lo-fi cat |
| 39 | **Pixel Valley** | `pixel-valley` | Light | Sunny pixel-art countryside &amp; windmill |
| 40 | **Polar Aurora** | `polar-aurora` | Dark | Northern lights sky &amp; arctic fox snowscape |
| 41 | **Pop Halftone** | `pop-halftone` | Light | Bold comic pop-art dots &amp; editorial punch |
| 42 | **Prog Prism** | `prog-prism` | Dark | Iconic optical light refraction &amp; spectrum |
| 43 | **Psychedelic Gears** | `psychedelic-gears` | Dark | Surreal kaleidoscopic clockwork (`prism_spectrum`) |
| 44 | **Sakura Cherry** | `sakura-cherry` | Light | Spring cherry blossoms, shrine &amp; kitsune |
| 45 | **Solarpunk Bloom** | `solarpunk-bloom` | Light | Sunlit botanical eco-architecture &amp; gold |
| 46 | **Sparta** | `sparta` | Dark | Crimson bronze &amp; ancient Spartan steel |
| 47 | **Stained Cathedral** | `stained-cathedral` | Dark | Gothic rose-window stained glass &amp; violet |
| 48 | **Strawberry Milk** | `strawberry-milk` | Light | Sweet strawberry cream pastel aesthetic |
| 49 | **Sunflower Haven** | `sunflower-haven` | Light | Golden sunflower meadow &amp; hummingbird |
| 50 | **Synthwave 84** | `synthwave-84` | Dark | Retro-futuristic grid, magenta sun &amp; chrome |
| 51 | **Terracotta Dune** | `terracotta-dune` | Light | Warm Mediterranean clay, linen &amp; fennec |
| 52 | **Ukiyo Ink** | `ukiyo-ink` | Light | Woodblock Great Wave, Fuji &amp; washi paper |
| 53 | **Velvet Rose** | `velvet-rose` | Dark | Deep burgundy velvet &amp; romantic rose glow |

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Signature Identity: Pets, Cursors &amp; Freedom of Choice

Most desktop setups stop at changing your wallpaper and bar color. **Aether Engine gives every theme its own living personality—while always respecting your favorite tools.**

<div align="center">
  <img src="docs/assets/demos/demo-terminal-files.webp" alt="Aether Engine terminal with animated mascot and native AetherFiles synced to Obsidian Eden" width="840">
  <br>
  <sub><em><strong>Obsidian Eden</strong> in action: custom crystal cursor, desktop fox pet, animated terminal mascot (<strong>AetherFetch v2</strong>), and native <strong>AetherFiles</strong> seamlessly fused to the active theme.</em></sub>
</div>

<br>

- **🐾 Animated Companions on Your Desktop *and* in Your Terminal** — Every theme ships with its own companion pet that patrols your desktop (pausing automatically at `0 FPS` in fullscreen, Eco, or GameMode) **plus** an animated terminal mascot inside **`AetherFetch v2`** (Kitty / Sixel / Unicode half-block) as an unmistakable Aether Engine trademark.
- **🖱️ A Dedicated Cursor for Every Single Theme** — No mismatched default arrow ruining your vibe. Each theme pairs with its own calibrated **Hyprcursor** pack (with automatic **XCursor** fallback) that swaps instantly alongside your palette, wallpaper, and bar shader.
- **🗂️ 100% Respect for Your File Manager Choice** — Aether Engine includes **AetherFiles** out of the box—fast, native Qt6/QML, dual-pane, 50-step Undo/Redo, XDG Trash, and safe `Drag.Automatic` drag-and-drop—**styled automatically to melt into your active theme**. Already love Thunar, Dolphin, Nautilus, Nemo, or Yazi? Set your preferred file manager once and Aether Engine respects it completely—zero lock-in, ever.
- **🎨 Total Cohesion, Zero Effort** — Open a terminal, browse files, hover a button, switch workspaces, or lock your screen: every surface, border, icon, cursor, mascot, and subtle UI sound moves together as one cohesive world.

<br>

### Animated Terminal (`AetherFetch v2`)

Your terminal adapts automatically to dark and light themes with **animated transparent WebP mascots** rendered natively via Kitty Graphics, Sixel, or Unicode half-block:

| Dark Terminal (`Ghostty` + Animated Mascot) | Light Terminal (`Kitty` + Animated Mascot) |
| :---: | :---: |
| <img src="docs/assets/demos/terminal-dark.jpg" width="430" alt="Dark terminal with animated AetherFetch v2 mascot"> | <img src="docs/assets/demos/terminal-light.jpg" width="430" alt="Light terminal with animated AetherFetch v2 mascot"> |

<div align="center">
  <h4>Meet 10 of the 53 Animated Companions</h4>
  <sub><em>Every theme brings its own living mascot on your desktop <strong>and</strong> inside your terminal (<code>AetherFetch v2</code>) — shown live below.</em></sub>
</div>

<br>

| <img src="docs/assets/demos/mascots/obsidian-eden.webp" width="124" alt="Obsidian Eden"> | <img src="docs/assets/demos/mascots/polar-aurora.webp" width="124" alt="Polar Aurora"> | <img src="docs/assets/demos/mascots/event-horizon.webp" width="124" alt="Event Horizon"> | <img src="docs/assets/demos/mascots/prog-prism.webp" width="124" alt="Prog Prism"> | <img src="docs/assets/demos/mascots/pixel-dungeon.webp" width="124" alt="Pixel Dungeon"> |
| :---: | :---: | :---: | :---: | :---: |
| **`obsidian-eden`**<br><sub>Crystal Fox</sub> | **`polar-aurora`**<br><sub>Arctic Fox</sub> | **`event-horizon`**<br><sub>Cosmic Whale</sub> | **`prog-prism`**<br><sub>Prismatic Owl</sub> | **`pixel-dungeon`**<br><sub>Wizard Ghost</sub> |
| <img src="docs/assets/demos/mascots/sakura-cherry.webp" width="124" alt="Sakura Cherry"> | <img src="docs/assets/demos/mascots/cottage-berry.webp" width="124" alt="Cottage Berry"> | <img src="docs/assets/demos/mascots/e-ink-paper.webp" width="124" alt="E-Ink Paper"> | <img src="docs/assets/demos/mascots/terracotta-dune.webp" width="124" alt="Terracotta Dune"> | <img src="docs/assets/demos/mascots/pixel-lofi.webp" width="124" alt="Pixel Lo-Fi"> |
| **`sakura-cherry`**<br><sub>Blossom Kitsune</sub> | **`cottage-berry`**<br><sub>Berry Hedgehog</sub> | **`e-ink-paper`**<br><sub>Origami Cat</sub> | **`terracotta-dune`**<br><sub>Fennec Fox</sub> | **`pixel-lofi`**<br><sub>Lo-Fi Cat</sub> |

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Live Previews

| Settings Hub &amp; 8 Launcher Layouts | Theme Switching &amp; Animated Pets |
| :---: | :---: |
| <img src="docs/assets/demos/demo-hub.webp" width="430" alt="Aether Settings Hub and Launcher Personalities"> | <img src="docs/assets/demos/demo-themes.webp" width="430" alt="Live Theme Switching and Animated Pets"> |
| **Dark → Light (*Matcha Latte* + Shiba)** | **Light Themes &amp; FastPicker (*Ukiyo Ink*)** |
| <img src="docs/assets/demos/demo-dark-light.webp" width="430" alt="Dark to Light Matcha Latte Transition"> | <img src="docs/assets/demos/demo-fastpicker.webp" width="430" alt="Light Themes and FastPicker"> |

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## What Makes It Different

- **True Zero-Idle Discipline (`0.0 wakeups/s`)** — Statically audited across all `137` QML files: **0 `FrameAnimation` loops** and **0 unconditional timers**. Heavy overlays (*Settings Hub, Launcher, Palette, Files, Theme Studio*) mount lazily via asynchronous `Loader` and release memory on close. Even audio reactivity is strictly event-gated—tearing down to `0 FPS` in silence when no MPRIS player or Zen Focus sound is active. Solar light/dark automation sleeps until the exact astronomical sunrise or sunset via `tokio::time::sleep_until`.
- **Perceptual Color Engine (`OKLCH` + `APCA`)** — No muddy sRGB grays mid-transition. Palettes are derived in OKLCH and verified with APCA contrast thresholds (`|Lc| ≥ 75` base text, `≥ 60` syntax tokens, `≥ 90` high contrast), including color-vision accessibility profiles (*Deuteranopia, Protanopia, Tritanopia*).
- **GLSL 440 Shaders, Surface Grain &amp; Chameleon Craft** — Precompiled `.frag.qsb` shaders power 27 bar &amp; dock materials **plus 4 one-shot panel entrance transitions** (*Pixel Dissolve, Ink Wipe, Origami Fold, Holo Scan*), all auto-degrading cleanly in Eco or GameMode. Glass cards add zero-CPU static `64×64` surface grain (*Bayer Dither, Paper Fiber, Film Subtle*) and a subtle one-shot focus rim sweep. The desktop clock ships 4 parametric silhouettes (*Prism, Seal, Scallop, Pixel Bubble*) with dynamic safe-zone framing so your time always sits balanced inside the border, paired with small, bounded pet micro-hops when things happen.
- **Built-In 3-Column Theme Studio &amp; CLI Generator** — Drop in a wallpaper (plus optional `.webm` loop and `.webp` desktop/fetch mascot), pick one of 3 Rust-extracted OKLCH variants (*Balanced, Vibrant, Soft*), hit the 1-click APCA Auto-Fix if contrast dips, watch the live anti-zip-bomb quota bar, and test it with a **15-second safe live preview** that auto-reverts if you change your mind. Prefer the terminal? `aetherctl theme from-wallpaper` and `aetherctl theme pack` run the exact same Rust pipeline.
- **8 Launcher Personalities (`Super + A`) &amp; Universal Palette (`Super + K`)** — Switch instantly between *Classic, Spotlight, Categories, Dock, SmartList, Carousel, Compact,* and *Modular* layouts. The palette bundles a safe recursive math parser (zero `eval()`), live HEX/RGB/HSL/OKLCH converter, local `tr:` technical dictionary, and `@` window/workspace/theme jumping.
- **Daily Suite &amp; Dev Ergonomics** — Native dual-pane file manager (**AetherFiles**) with 50-step Undo/Redo, XDG Trash, archive safety quotas, and native `Drag.Automatic` `text/uri-list` drag-and-drop; Control Center **Quick Dev &amp; Power** card (power profile switcher, on-demand VPN toggle, copyable local dev ports) plus a zero-polling `/proc` top-3 CPU/RAM culprit inspector; bidirectional **Markdown checklist sync** (`- [ ]` ↔ `- [x]`) for Quick Notes via event-driven `inotify`; pure-Rust **44.1 kHz PCM** UI sound profiles &amp; Zen Focus; GPU screen recorder (`NVENC`/`VAAPI`); **AetherFetch v2** (Kitty / Sixel / Unicode half-block); hardware **DDC/CI** brightness; tablet profiles; reversible isolated palette exports for 8 apps (*Kitty, Ghostty, Alacritty, Neovim, btop, Starship, GTK3/4, Qt5/6 + Kvantum*); and **15 languages** (`1,115` keys each) with full Arabic **RTL** mirroring.
- **Defense-in-Depth Security** — `unsafe_code = "forbid"` across the entire Rust workspace, `0` `unwrap()`/`expect()`/`panic!` in production, `SO_PEERCRED` UID-verified Unix socket (`64 KiB` NDJSON cap), `Zeroizing` / `RedactedSecret` memory hygiene, 2-step PAM + PTY password changes (`120 s` single-use token), **Ed25519** signed theme bundles, and an isolated supervised lockscreen with `< 500 ms` fail-safe fallback (`0.025 ms` simulated).

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Architecture &amp; Compositor Support

```mermaid
flowchart LR
  classDef client fill:#0284c7,stroke:#38bdf8,stroke-width:2px,color:#ffffff
  classDef socket fill:#10b981,stroke:#6ee7b7,stroke-width:2px,color:#ffffff
  classDef daemon fill:#7c3aed,stroke:#c4b5fd,stroke-width:2px,color:#ffffff
  classDef core fill:#db2777,stroke:#f9a8d4,stroke-width:2px,color:#ffffff
  classDef comp fill:#d97706,stroke:#fcd34d,stroke-width:2px,color:#ffffff
  classDef target fill:#0f172a,stroke:#38bdf8,stroke-width:1.5px,color:#f8fafc
  classDef optin fill:#1e293b,stroke:#f59e0b,stroke-width:1.5px,stroke-dasharray: 5 5,color:#fde68a

  CLI["aetherctl (CLI)"]:::client
  SDK["aether-ipc SDK"]:::client
  UI["Quickshell (Qt6/QML)\n4 sub-stores + StateDiff.js"]:::client

  SOCK(("Unix Socket\n0600 · SO_PEERCRED\nNDJSON ≤ 64 KiB")):::socket
  API(("Loopback API (opt-in)\n127.0.0.1 · Bearer\nREST / WS")):::optin

  DAEMON["aetherd (Tokio)\nstate · zbus · PTY\nSmartPauseEngine"]:::daemon
  CORE["aether-core (pure)\nOKLCH/APCA · BLAKE3\nEd25519 · PCM audio"]:::core
  COMP["aether-compositor\nCompositorBackend"]:::comp

  HYPR["Hyprland (Lua / IPC)"]:::target
  NIRI["Niri (KDL / socket)"]:::target
  SWAY["Sway / SwayFX (i3-ipc)"]:::target
  WLR["River · LabWC · MangoWC"]:::target
  I3["i3 X11 (daemon + theme)"]:::optin

  CLI <--> SOCK
  SDK <--> SOCK
  UI <--> SOCK
  SOCK <--> DAEMON
  API -.-> DAEMON
  DAEMON --> CORE
  DAEMON --> COMP
  COMP --> HYPR
  COMP --> NIRI
  COMP --> SWAY
  COMP --> WLR
  COMP -.-> I3
```

| Compositor | Tier | Display | Integration |
| :--- | :--- | :--- | :--- |
| **Hyprland (`Aether-HY`)** | Tier 1 | Wayland | Full Wayland shell (`layer-shell`), floating islands, special workspace badge, cinematic spring |
| **Niri (`Aether-Niri`)** | Tier 1 | Wayland | Full Wayland shell, scrollable column ribbon + Overview, isolated `niri_aether.kdl` |
| **Sway / SwayFX (`Aether-Sway`)** | Tier 1 | Wayland | Full Wayland shell, keyboard-first bar, modes/layouts/scratchpad popover, auto SwayFX blur |
| **River (`Aether-River`)** | Tier 2 | Wayland | Full Wayland shell (`wlroots`), `u32` multi-tag union matrix, `rivertile`/`riverctl` planner |
| **LabWC (`Aether-LabWC`)** | Tier 2 | Wayland | Full Wayland shell (`wlroots`), open-window stacking taskbar + atomic `themerc-override` |
| **MangoWC (`Aether-Mango`)** | Tier 2 | Wayland | Full Wayland shell (`wlroots`), ultra-minimal dwm-style tags (`1..9`) + layout glyph |
| **i3 (`Aether-i3`)** | Tier 3 | X11 | Daemon &amp; Theme Bridge (preserves `i3bar`/`polybar`), `aether-theme.conf`, eco-aware `picom.conf`, `.Xresources`/`rofi` |
| **bspwm (`Aether-bspwm`)** | Tier 3 | X11 | Daemon &amp; Theme Bridge (preserves `polybar`/`sxhkd`), `bspc` report parser &amp; `aether-theme.sh` |
| **Openbox (`Aether-Openbox`)** | Tier 3 | X11 | Daemon &amp; Theme Bridge (preserves `tint2`/menu), shared OKLCH `themerc` + `openbox --reconfigure` |
| **Qtile (`Aether-Qtile`)** | Tier 3 | Wayland &amp; X11 | Daemon &amp; Theme Bridge (preserves Qtile bar), typed `aether_palette.py` + `qtile cmd-obj` |
| **AwesomeWM (`Aether-Awesome`)** | Tier 3 | X11 | Daemon &amp; Theme Bridge (preserves `wibox`), Lua `beautiful` `aether_theme.lua` + `awesome-client` |

See [`docs/window-multitasking.md`](./docs/window-multitasking.md) for the full 3-Tier · 11-Edition Philosophy Matrix and 1-line opt-in snippets.

<details>
<summary><strong>Explore the 5 Rust crates &amp; verified audit metrics</strong></summary>

<br>

| Crate / Area | Files | Lines | Responsibility |
| :--- | :---: | :---: | :--- |
| `crates/aether-protocol` | 37 | 10,704 | NDJSON IPC contracts, `manifest.json` v2 schema, settings, `aether-ipc` widget SDK |
| `crates/aether-core` | 91 | 46,776 | Pure domain: OKLCH/APCA color, BLAKE3 LRU cache, Ed25519, PCM audio, file ops |
| `crates/aether-compositor` | 11 | 6,559 | `CompositorBackend` trait for Hyprland, Niri, Sway/SwayFX, River, LabWC, MangoWC &amp; i3 |
| `crates/aetherd` | 89 | 33,652 | Async Tokio daemon, state manager, D-Bus (`zbus`), PTY, lockscreen supervisor |
| `crates/aetherctl` | 40 | 13,690 | CLI, theme validator/builder, offline benchmark suite, `doctor --fix`, TUI |
| `shell/` (QML + JS + GLSL) | 151 | 64,612 | Quickshell UI, 4 reactive sub-stores + `StateDiff.js`, 9 GLSL 440 shaders |

> [!NOTE]
> **Opt-in extras without bloat:** The loopback REST/WebSocket API (`/v1/status`, `/v1/theme`, `/v1/ws`) is wired in `aetherd` and **disabled by default** (`enabled: false`, strict `127.0.0.1`/`::1` bind, constant-time Bearer token, `0` sockets/tasks when off). The `wasmi` plugin sandbox (`crates/aether-core/src/wasm_sandbox.rs`) is behind optional `--features wasm-plugins` (**OFF** in default builds, zero `wasmtime`, fuel-metered &amp; memory-capped). To reproduce real `/proc` idle numbers on your own machine, run `./scripts/bench-idle.sh` (see [`docs/benchmarks.md`](./docs/benchmarks.md)).

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Installation

> [!TIP]
> **100% non-destructive &amp; reversible:** Never run `./install.sh` with `sudo`. Every existing config it touches is backed up atomically into `~/.local/state/aether/backups/` (with `manifest.json`) and can be reverted anytime via `./install.sh` (**Restore**) or `aetherctl restore`.

### Quick Start (Interactive TUI Installer)

```bash
git clone https://github.com/cesarsoriano-dev/Aether-engine.git
cd Aether-engine
./install.sh
```

The modular interactive wizard guides you through the whole setup with zero guesswork:

- **6-language TUI** (`es`, `en`, `ru`, `de`, `zh`, `ja`) with automatic monochrome/ASCII fallback on `TERM=linux`.
- **5-second prebuilt installs &amp; split packages** — use `--prebuilt` (HTTPS + strict `SHA256SUMS` check in a private `mktemp -d`) or Arch AUR split packages (`aether-engine-bin` + per-edition meta-package), plus Fedora/openSUSE split RPM specs and declarative NixOS (`programs.aether-engine.edition`).
- **Honest distro &amp; edition detection** — full Wayland shell support on **Arch / CachyOS / EndeavourOS**, **Fedora**, **openSUSE**, **NixOS**, **Ubuntu 24.10+**, and **Debian Testing (Trixie/Sid)**. On **Linux Mint**, **Debian Stable (Bookworm or older)**, and **Ubuntu &le; 24.04**, Tier 1/2 Wayland editions refuse cleanly while **Tier 3 Theme Bridge editions** (`i3`, `bspwm`, `openbox`, `qtile`, `awesome`) install via `--prebuilt` (no Quickshell required).
- **Selective editions &amp; reversible conflict quarantine** — pass `--edition <wm>` to install only your environment's isolated snippets; rival bars/daemons are detected and quarantined reversibly (`--quarantine-mode clean|coexist|abort`) with a generated `restore-previous.sh` manifest.
- **Full 53-theme asset pack (`themes-v1`)** — heavy wallpapers, **101** `.webm` loops, mascots, and cursors live in the SHA-256-verified [**`𝐓𝐡𝐞𝐦𝐞𝐬_𝟎𝟏` (`themes-v1`)**](https://github.com/cesarsoriano-dev/Aether-engine/releases/tag/themes-v1) Release; `./install.sh` offers to download and verify them automatically (or pass `--fetch-themes`). Browse all 53 palettes in the [**Interactive 53-Theme Web Gallery**](https://cesarsoriano-dev.github.io/Aether-engine/).
- **Safe upgrades &amp; atomic rollback** — preview everything in `--dry-run`, update all **53 native themes** while keeping your custom themes intact, and roll back any snapshot from `~/.local/state/aether/backups/`.

### Useful Installer Flags

```bash
./install.sh --dry-run                      # Preview the full plan without writing a single file
./install.sh --edition niri --prebuilt      # 5-second SHA-256 verified binary install for one edition
./install.sh --release-tag latest           # Target latest or pinned v* GitHub Release with --prebuilt
./install.sh --from-source                  # Compile locally instead of fetching release binaries
./install.sh --quarantine-mode coexist      # Non-interactive conflict handling (clean|coexist|abort)
./install.sh --fetch-themes                 # Download & SHA-256 verify all 53 themes (themes-v1)
./install.sh --lang es                      # Launch directly in es, en, ru, de, zh, or ja
./install.sh --no-color                     # Disable ANSI colors (also honors NO_COLOR=1)
./install.sh --help                         # Show all CLI flags and options
```

> [!NOTE]
> **NixOS users:** `./install.sh` detects NixOS automatically and switches to the declarative **`flake.nix`** workflow (zero imperative package commands). You can also install directly with `nix profile install .#aether-engine` or import `packaging/nixos/home-manager-module.nix`.

### Prerequisites

- **Rust** `1.85+` (Edition 2024) · **Qt 6** + **Quickshell** (`quickshell`, `qsb`)
- **Compositor:** Hyprland, Niri, Sway/SwayFX, River, LabWC, MangoWC, or i3 (X11 daemon &amp; theme mode)
- **Optional runtime tools:** `wpctl`, `brightnessctl`, `cava`, `grim`, `slurp`, `wl-copy`, `ddcutil`, `hyprcursor-util`

### Verify, Repair &amp; Test

```bash
# Run health checks or choose Option 2 (Repair / Diagnose) in ./install.sh
aetherctl doctor
aetherctl doctor --fix --dry-run

# Apply any of the 53 native themes and preview AetherFetch v2
aetherctl theme apply evergreen && aetherctl fetch

# Run the isolated installer E2E test suite (17/17 checks, zero host writes)
./scripts/installer/test_installer.sh

# Run the offline Zero-Idle & performance benchmark suite
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

<details>
<summary><strong>Manual build, Arch/Fedora/openSUSE packaging &amp; Safe Rollback</strong></summary>

<br>

- **Manual Cargo build:**
  ```bash
  cargo build --release --workspace
  install -Dm755 target/release/aetherd target/release/aetherctl ~/.local/bin/
  ```
- **Distro packaging templates:** `packaging/arch/PKGBUILD-bin` (8 split packages), `packaging/arch/PKGBUILD`, `packaging/arch/update-aur-checksums.sh`, `packaging/fedora/aether-engine.spec`, `packaging/opensuse/aether-engine.spec`, and `packaging/nixos/home-manager-module.nix` — see [docs/packaging.md](./docs/packaging.md).
- **Safe Rollback:**
  ```bash
  # Restore atomically from a saved snapshot (~/.local/state/aether/backups/)
  ./install.sh   # Option 4: Restore Backup / Uninstall
  aetherctl restore

  # Roll back a specific app integration (keeps original .aether.bak untouched)
  aetherctl apps rollback <target>
  ```

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Keyboard Shortcuts

Every default keybinding is conflict-free and customizable in [`systemd/hyprland-aether-binds.conf`](./systemd/hyprland-aether-binds.conf), [`systemd/niri-aether-binds.kdl`](./systemd/niri-aether-binds.kdl), and [`systemd/sway-aether-binds.conf`](./systemd/sway-aether-binds.conf).

### Overlays, Apps &amp; Quick Tools

| Shortcut | Action | Command |
| :--- | :--- | :--- |
| <kbd>Super</kbd> + <kbd>Space</kbd> | App Launcher (8 layouts) | `aetherctl launcher toggle` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>Enter</kbd> | Unified Settings Hub | `aetherctl settings toggle` |
| <kbd>Super</kbd> + <kbd>V</kbd> | Clipboard History (`cliphist`) | `aetherctl clipboard toggle` |
| <kbd>Super</kbd> + <kbd>Enter</kbd> | Dropdown Scratchpad Terminal | `special:magic` workspace |
| <kbd>Super</kbd> + <kbd>T</kbd> | Open Terminal | `ghostty` |
| <kbd>Super</kbd> + <kbd>W</kbd> | Next Wallpaper Variant (`< 15 ms`) | `aetherctl wallpaper next` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>W</kbd> | Cinematic Theme &amp; Wallpaper Fast Picker | `aetherctl toggle-picker` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> | Region Screenshot (to clipboard) | `aetherctl screenshot region` |
| <kbd>Print</kbd> | Fullscreen Screenshot (to clipboard) | `aetherctl screenshot full` |

> [!TIP]
> You can also bind `aetherctl palette toggle` (Universal Palette) and `aetherctl files open` (AetherFiles) to your favorite keys—such as <kbd>Super</kbd> + <kbd>K</kbd> and <kbd>Super</kbd> + <kbd>E</kbd>—or launch them directly from the top bar and launcher.

### Windows, Workspaces &amp; Session

| Shortcut | Action | Notes |
| :--- | :--- | :--- |
| <kbd>Super</kbd> + <kbd>Q</kbd> | Close active window | `killactive` |
| <kbd>Super</kbd> + <kbd>D</kbd> | Maximize / Restore window (keeps bar &amp; dock) | `fullscreen, 1` toggle |
| <kbd>Super</kbd> + <kbd>F</kbd> | True fullscreen (hides bar &amp; dock) | `fullscreen, 0` toggle |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>F</kbd> | Toggle floating window | `togglefloating` |
| <kbd>Super</kbd> + <kbd>J</kbd> / <kbd>Shift</kbd> + <kbd>J</kbd> | Toggle split / Swap split | Dwindle layout control |
| <kbd>Super</kbd> + <kbd>1</kbd>–<kbd>9</kbd> | Switch to workspace `1–9` | Clickable pills in the bar too |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>1</kbd>–<kbd>9</kbd> | Move active window to `1–9` | Follows window |
| <kbd>Super</kbd> + <kbd>KP_1</kbd>–<kbd>KP_0</kbd> | Switch to extended workspaces `11–20` | Numpad (`Num Lock` on) |
| <kbd>Super</kbd> + <kbd>Shift</kbd>/<kbd>Alt</kbd> + <kbd>KP_1</kbd>–<kbd>KP_0</kbd> | Move window to `11–20` (follow / silent) | HyDE-style numpad workflow |
| <kbd>Super</kbd> + <kbd>Scroll</kbd> · <kbd>LMB</kbd>/<kbd>RMB</kbd> | Cycle workspaces · Drag move / resize | Also scroll over bar pills |
| <kbd>Super</kbd> + <kbd>L</kbd> / <kbd>Super</kbd> + <kbd>S</kbd> | Lock screen / Session &amp; Power overlay | `aetherctl lock` / `session toggle` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> | Atomic Rollback Snapshot | `aetherctl restore` |

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Create Your Own Theme

Aether Engine only cares about the final assets inside your theme directory—use whatever creative workflow you prefer, with **no Rust required**.

```text
themes/my-theme/
├── manifest.json          # Required: kebab-case ID, palette seeds, bar shader & metadata (Schema v2)
├── preview.webp           # Required: 1600×900 cover thumbnail
├── wallpapers/            # Required: Static 2560×1440 / 4K wallpapers (.webp / .jpg)
├── animated/              # Optional: Live loops (1080p30 VP9 .webm)
├── cursor/                # Optional: Compiled Hyprcursor (.hlc) + XCursor fallback
├── fetch/                 # Optional: Terminal mascot (400×400 transparent .webp)
├── pets/                  # Optional: Animated desktop pet (≤ 384×512 transparent .webp)
└── icons/                 # Optional: Custom folder.svg.tpl (forges 64 SVG icons)
```

### The Only 4 Rules to Keep in Mind

1. **Quotas (Anti Zip-Bomb):** Keep your theme under **50 MiB uncompressed** and **50 files** with **zero symlinks**.
2. **Readable Colors:** Base text must pass **APCA `|Lc| ≥ 75`** (`≥ 60` for syntax tokens)—`aetherctl` validates this automatically.
3. **Clean Exports:** Export static wallpapers at `2560×1440` or `3840×2160`, and use nearest-neighbor scaling (`-filter Point` / `:flags=neighbor`) for pixel art.
4. **Optional Starter Templates:** Grab safe-zone SVGs, cursor grids, and `manifest.template.json` inside [`docs/creator-kit/`](./docs/creator-kit/README.md).

```bash
# Option A: Generate a theme directly from any wallpaper (OKLCH + APCA >= 75)
aetherctl theme from-wallpaper ~/Pictures/wallpaper.png --name "My Theme" --variant balanced

# Option B: Validate & audit a hand-crafted theme directory
aetherctl validate themes/my-theme/manifest.json
aetherctl theme audit themes/my-theme

# Package into an audited .aether.tar.zst bundle (+ SHA-256)
aetherctl theme pack themes/my-theme

# Test it live on your desktop (or use Theme Studio for a 15 s auto-revert preview)
aetherctl theme apply my-theme
```

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Documentation &amp; Contributing

- **Documentation (`mdBook`):** [`docs/book/src/SUMMARY.md`](./docs/book/src/SUMMARY.md)
- **Theme Creator Kit:** [English](./docs/creator-kit/README.md) · [Español](./docs/creator-kit/README.es.md)
- **Deep Dives:** [Bar Effects](./docs/bar-effects.md) · [Launcher Personalities](./docs/launcher-personalities.md) · [Window &amp; Multitasking](./docs/window-multitasking.md) · [Widget IPC SDK](./docs/aether-ipc-sdk.md) · [Benchmarks](./docs/benchmarks.md) · [Packaging](./docs/packaging.md)
- **Project Governance &amp; Citation:** [Contributing Guide](./CONTRIBUTING.md) · [Security Policy](./SECURITY.md) · [Citation (`CITATION.cff`)](./CITATION.cff) · [Release Checklist](./docs/release-checklist.md) · [MIT License](./LICENSE-MIT) · [Apache-2.0 License](./LICENSE-APACHE)
- **Web Gallery:** [53-Theme Interactive Gallery](https://cesarsoriano-dev.github.io/Aether-engine/)
- **Before opening a PR, please run:**
  ```bash
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo nextest run --workspace --no-fail-fast
  ```

<br>

<div align="center">
  <img src="docs/assets/icon.png" width="56" alt="Aether Engine Icon">
  <p><strong>Built with obsession for craft, silence, and speed.</strong></p>
  <p><sub>Dual-licensed under MIT OR Apache-2.0 · If Aether Engine upgraded your Linux desktop, leave a ⭐ on GitHub!</sub></p>
</div>

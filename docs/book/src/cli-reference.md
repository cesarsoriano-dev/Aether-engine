# Referencia Rápida de CLI (`aetherctl`)

`aetherctl` se comunica con `aetherd` por socket Unix (`$XDG_RUNTIME_DIR/aether/aether.sock`, configurable con `--socket <ruta>`) y ofrece además subcomandos locales offline para auditoría, empaquetado, benchmarks e instalación.

## Temas y distribución

```bash
aetherctl theme apply <theme_id>
aetherctl theme new <theme_id> [--output themes]
aetherctl theme audit <theme_dir>
aetherctl theme build <theme_dir> [--output <ruta>] [--sign-key <clave>]
aetherctl theme keygen --secret-out <priv> --public-out <pub>
aetherctl theme sign <archivo> [--key <clave>] [--output <ruta.sig>]
aetherctl theme verify <archivo> [--pubkey <hex> | --pubkey-file <pub>] [--sha256 <hex>]
aetherctl theme fetch <url> --out <ruta> [--blake3 <hex>] [--sha256 <hex>] [--concurrency 4] [--install-dir themes]
aetherctl theme select [--pack <id>] [--themes <a,b>] [--list-packs] [--dry-run] [--json]
aetherctl theme install <archivo|url> --sha256 <hex> [--pubkey-file <pub> | --allow-unsigned]
aetherctl validate <manifest.json>
```

## Fondos de pantalla y transiciones

```bash
aetherctl wallpaper set <monitor> <ruta_relativa>
aetherctl wallpaper next [--monitor <monitor>]
aetherctl wallpaper transition <auto|crossfade_organic|radial_mist|prismatic_wipe|glacial_fracture|pixel_dissolve|eclipse_iris>
```

## Barra, Dock, Widgets y Cursor

```bash
aetherctl bar style <islands|full|minimal>
aetherctl bar edge <top|left|right>
aetherctl bar effects
aetherctl bar --effect <id> [--intensity 0..100] [--scrim 50..95] [--glow 0..100] [--motion static|ambient]
aetherctl dock <always|intellihide|disabled>
aetherctl widgets status
aetherctl widgets toggle
aetherctl cursor theme <nombre|theme-default>
aetherctl cursor size <16..64>
```

## Sistema, Idioma, Audio y Overlays

```bash
aetherctl status
aetherctl doctor
aetherctl inspect
aetherctl showcase
aetherctl restore [--snapshot <dir>]
aetherctl language set <es-419|es-es|qu|en|de|pt|fr|it>
aetherctl keyboard set <layout>
aetherctl night-light <off|2500..6500>
aetherctl dnd <on|off>
aetherctl profile <eco|balanced|performance>
aetherctl sound mode <on|off>
aetherctl apps status
aetherctl welcome <open|close|complete|status>
aetherctl settings <open|close|toggle>
aetherctl launcher <open|close|toggle>
aetherctl clipboard <open|close|toggle>
aetherctl screenshot <full|region>
aetherctl osd volume <+5%|-5%|50%|toggle>
aetherctl osd brightness <+5%|-5%|50%>
aetherctl lock
```

## Benchmarks y auditoría Zero-Idle

```bash
# Modo completo contra daemon en vivo
aetherctl bench --report markdown

# Modo determinista offline (CI) con gate estricto de presupuestos
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

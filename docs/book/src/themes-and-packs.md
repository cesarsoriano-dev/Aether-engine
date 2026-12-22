# Temas, Packs y Descarga Resumible

Aether Engine incluye un catálogo oficial de **50 temas declarativos v2** (`themes/registry.json`), verificables criptográficamente con **Ed25519**, **BLAKE3** y **SHA-256**.

## 1. Instalador interactivo selectivo (`aetherctl theme select`)

Puedes instalar temas de forma selectiva por **packs curados** o uno a uno, con cálculo de espacio en disco en vivo (descontando automáticamente los temas ya instalados).

### Packs curados disponibles

| Pack ID | Contenido |
| :--- | :--- |
| `essentials` | 5 temas insignia (`evergreen`, `biolum-mycelium`, `glacial`, `sakura-cherry`, `synthwave-84`). |
| `dark-editorial` | Todos los temas oscuros calibrados con APCA (31 temas). |
| `light-paper` | Todos los temas claros, papel washi y pastel (19 temas). |
| `pixel-art` | Los 6 temas Pixel Art nativos (`cyber-bit`, `gameboy-sage`, `pixel-arcade`, `pixel-dungeon`, `pixel-lofi`, `pixel-valley`). |
| `cyber-synth` | 8 temas de alto croma, CRT, cósmicos y progresivos (`acid-mandala`, `chroma-flow`, `crt-phosphor`, `cyber-bit`, `deep-cosmos`, `event-horizon`, `prog-prism`, `synthwave-84`). |
| `all-50` | Catálogo completo de los 50 temas. |

### Uso desde CLI / TUI

```bash
# Abrir el selector TUI interactivo
aetherctl theme select

# Listar packs con estimación de descarga y disco descomprimido
aetherctl theme select --list-packs
aetherctl theme select --list-packs --json

# Previsualizar un pack o combinación de temas sin descargar
aetherctl theme select --pack essentials --dry-run --json
aetherctl theme select --pack pixel-art --themes evergreen,prog-prism --dry-run
```

### Uso desde GUI (Zero-Idle)

- En **Aether Settings Hub** (`Super + Enter`) → pestaña **Apariencia y Temas** → botón **Catálogo selectivo** (`HubThemeCatalogSection.qml`, cargado bajo `Loader { asynchronous: true }`).
- En **AetherWelcome** (paso de temas) → botón **Packs de temas**.

## 2. Descarga paralela resumible (`aetherctl theme fetch`)

El descargador en `crates/aether-core/src/downloader.rs` y `crates/aetherctl/src/downloader_http.rs` divide paquetes grandes en chunks paralelos usando **`HTTP Range`** (`206 Partial Content`), persiste el avance atómicamente en `<archivo>.part` y `<archivo>.part.meta.json`, revalida cada chunk con **BLAKE3** al reanudar y hace fallback automático a `200 OK` si el servidor no soporta rangos.

```bash
aetherctl theme fetch https://releases.example/evergreen.aether.tar.zst \
  --out /tmp/evergreen.aether.tar.zst \
  --blake3 <hex-blake3> \
  --sha256 <hex-sha256> \
  --pubkey-file /ruta/a/official.pub \
  --concurrency 4 \
  --chunk-size-kib 2048 \
  --install-dir themes
```

La verificación es **fail-closed**: si un chunk llega corrupto, la firma `.sig` falla o el tamaño excede la cuota permitida, el archivo temporal nunca se promueve ni toca `themes/`. Para pruebas locales sin firma se requiere el opt-in explícito `--allow-unsigned`.

## 3. Cuotas de Supply-Chain y Excepción `prog-prism`

Todos los temas oficiales y comunitarios se auditan contra:

- **Cuota estándar (49 temas):** `<= 50 MiB` descomprimidos y `<= 50` archivos por paquete.
- **Excepción acotada (`prog-prism`):** `<= 64 MiB` y `<= 64` archivos (necesaria para su colección completa de 30 wallpapers estáticos + 3 animados = 51 archivos) aplicada de forma centralizada en `theme_audit_limits("prog-prism")` (`crates/aether-core/src/supply_chain.rs`, `studio.rs`, `scripts/assemble-theme.sh` y `scripts/sync-drive-themes.sh`).
- **Cero symlinks**, rutas relativas saneadas (anti Zip-Slip) y contraste APCA validado (`|Lc| >= 75` texto base, `>= 60` sintaxis).

```bash
aetherctl validate themes/*/manifest.json
aetherctl theme audit themes/prog-prism
```

## 4. Firma Ed25519 y Pipeline `scripts/sync-drive-themes.sh`

Generación de claves locales efímeras (nunca commitear claves privadas en Git):

```bash
aetherctl theme keygen --secret-out ~/.config/aether/keys/release.key --public-out ~/.config/aether/keys/release.pub
```

Pipeline maestro de ingesta, empaquetado, firma y publicación (`scripts/sync-drive-themes.sh`):

```bash
# Modo seguro por defecto (audita los 50 temas y cuotas sin mutar archivos)
./scripts/sync-drive-themes.sh --dry-run

# Empaquetar, firmar con Ed25519, verificar y actualizar themes/registry.json atómicamente
./scripts/sync-drive-themes.sh --apply \
  --sign-key ~/.config/aether/keys/release.key \
  --pubkey-file ~/.config/aether/keys/release.pub \
  --release-base-url https://github.com/cesarsoriano-dev/aether-engine/releases/download/v1.0.0
```

También admite `--remote <rclone:ruta>` para sincronizar activos desde Google Drive y `--publish-gh-release <tag>` / `--publish-r2 <rclone:destino>` para publicación automatizada.

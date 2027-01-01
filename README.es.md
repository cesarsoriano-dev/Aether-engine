<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.jpg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/banner-light.png">
    <img alt="Aether Engine" src="docs/assets/banner-dark.jpg" width="880">
  </picture>

  <h3>Un demonio en Rust. 53 temas nativos. <code>0.0</code> wakeups/s en reposo.</h3>
  <p>
    <strong>Un motor de escritorio Linux cohesivo y Zero-Idle, construido con Rust 2024, Qt6/QML (Quickshell) y GLSL 440.</strong><br>
    Cambia mundos completos de escritorio —fondos, paletas OKLCH, shaders de barra, cursores, iconos, mascotas y sonidos— en milisegundos.
  </p>

  <p>
    <a href="README.md">English</a> ·
    <a href="README.es.md"><strong>Español</strong></a>
  </p>

  <p>
    <a href="https://github.com/cesarsoriano-dev/Aether-engine/actions/workflows/ci.yml"><img src="https://github.com/cesarsoriano-dev/Aether-engine/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <img src="https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust" alt="Rust 2024">
    <img src="https://img.shields.io/badge/UI-Qt6%2FQML%20(Quickshell)-41CD52?style=flat-square&logo=qt" alt="Qt6/QML">
    <img src="https://img.shields.io/badge/Idle-0.0%20wakeups%2Fs-00C853?style=flat-square" alt="Zero-Idle">
    <img src="https://img.shields.io/badge/unsafe__code-forbid-0284C7?style=flat-square" alt="Sin Unsafe">
    <img src="https://img.shields.io/badge/tests-1034%2F1034%20passing-10B981?style=flat-square" alt="Tests en verde">
    <img src="https://img.shields.io/badge/themes-53%20nativos-8B5CF6?style=flat-square" alt="53 Temas Nativos">
    <img src="https://img.shields.io/badge/editions-11%20modulares-06B6D4?style=flat-square" alt="11 Ediciones Modulares">
    <img src="https://img.shields.io/badge/i18n-15%20idiomas%20%2B%20RTL-EC4899?style=flat-square" alt="15 Idiomas + RTL">
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-3B82F6?style=flat-square" alt="Licencia"></a>
  </p>

  <p>
    <a href="https://cesarsoriano-dev.github.io/Aether-engine/">Galería Web (53 Temas)</a> ·
    <a href="#53-temas-nativos-incluidos">Temas</a> ·
    <a href="#sello-propio-mascotas-cursores-y-libertad-total">Sello propio</a> ·
    <a href="#vistas-previas-en-vivo">Vistas previas</a> ·
    <a href="#qué-lo-hace-diferente">Funciones</a> ·
    <a href="#arquitectura-y-soporte-de-compositores">Arquitectura</a> ·
    <a href="#instalación">Instalación</a> ·
    <a href="#atajos-de-teclado">Atajos</a>
  </p>
</div>

<br>

<div align="center">
  <img src="docs/assets/demos/demo-hero.webp" alt="Demostración en vivo de Aether Engine" width="880">
  <br>
  <sub><em>Caldero Pixel Art → Selector de Temas → FastPicker → tren lo-fi → balcón con lluvia, mascota animada y transiciones GLSL 440.</em></sub>
</div>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Por qué existe Aether Engine

Armar un escritorio Wayland moderno casi siempre significa pegar seis herramientas sueltas con cinta adhesiva: una barra aquí, un lanzador allá, un demonio de notificaciones, un script para fondos, ganchos frágiles para teñir la terminal y una pantalla de bloqueo que cruzas los dedos para que no se congele. Queda genial en una captura… hasta que el ventilador del portátil despega mientras lees un PDF, o una actualización rompe medio escritorio.

**Aether Engine** cambia ese parcheo por una **plataforma de escritorio unificada y guiada por eventos**:

- Un demonio ligero en Rust (**`aetherd`**) es dueño del estado, valida temas, deriva colores legibles y habla de forma nativa con tu compositor.
- Un shell reactivo en Qt6/QML (**`Quickshell`**) redibuja únicamente lo que cambia —y queda en silencio absoluto apenas dejas de interactuar.
- Un CLI (**`aetherctl`**) te da a ti, a tus atajos y a tus scripts control total sobre el mismo socket Unix endurecido.

<br>

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/benchmarks-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/benchmarks-light.svg">
    <img src="docs/assets/benchmarks-dark.svg" alt="Gráfico de benchmarks verificados de Aether Engine" width="900">
  </picture>
</div>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## 53 temas nativos incluidos

Olvídate de buscar fondos, cursores, paquetes de iconos y paletas por separado en cinco webs distintas. **Aether Engine incluye 53 temas nativos curados (`34 Oscuros` · `19 Claros`)** listos para elegir: cada uno sincroniza al instante tus **fondos estáticos y loops VP9, paleta perceptual OKLCH/APCA, shader GLSL 440 de barra, paquete dual Hyprcursor/XCursor, 64 iconos SVG forjados, mascota animada de escritorio, sprite de terminal y perfil acústico PCM** con un clic o un solo comando (`aetherctl theme apply <id>`).

<div align="center">
  <img src="docs/assets/themes-showcase.jpg" alt="Vitrina de los 53 temas nativos de Aether Engine" width="900">
</div>

<br>

| Colección | Temática | Cant. | Estética y atmósfera | Temas destacados |
| :--- | :---: | :---: | :--- | :--- |
| **Naturaleza, Botánica y Atmósfera** | ![Naturaleza](https://img.shields.io/badge/Naturaleza-10B981?style=flat-square) | **14** | Bosques profundos, cumbres andinas, auroras, praderas soleadas y océano | `evergreen`, `sunflower-haven`, `inti-andes`, `polar-aurora`, `glacial`, `aquascape`, `abyssal-dive`, `biolum-mycelium` |
| **Claros, Papel y Editorial Acogedor** | ![Claros](https://img.shields.io/badge/Claros%20%26%20Papel-F59E0B?style=flat-square) | **11** | Papel de alto contraste, té matcha, nubes pastel, Bauhaus y terracota cálida | `matcha-latte`, `e-ink-paper`, `bauhaus-swiss`, `sakura-cherry`, `terracotta-dune`, `cottage-berry`, `strawberry-milk`, `peach-cloud` |
| **Oscuro Editorial, Mito y Artesanía** | ![Artesanía](https://img.shields.io/badge/Arte%20%26%20Mito-8B5CF6?style=flat-square) | **10** | Laca *kintsugi* dorada, vitrales góticos, latón relojero, Art Déco y herencia clásica | `kintsugi-lacquer`, `stained-cathedral`, `dark-academia`, `clockwork-brass`, `noir-artdeco`, `sparta`, `hellas-polychroma`, `espresso-craft` |
| **Pixel Art y Gaming Retro** | ![Pixel](https://img.shields.io/badge/Pixel%20%26%20Retro-EC4899?style=flat-square) | **7** | Mundos pixel nítidos (*nearest-neighbor*), fósforo CRT, portátil DMG y lluvia lo-fi | `pixel-dungeon`, `pixel-lofi`, `pixel-valley`, `pixel-arcade`, `gameboy-sage`, `cyber-bit`, `crt-phosphor` |
| **Cósmico, Sci-Fi y Desarrollo** | ![Cósmico](https://img.shields.io/badge/Cósmico%20%26%20Dev-0284C7?style=flat-square) | **6** | Agujeros negros, planos CAD, minimalismo kernel y neón synthwave | `event-horizon`, `deep-cosmos`, `chrono-eclipse`, `synthwave-84`, `blueprint-cad`, `kernel-dev` |
| **Prismático, Pop y Surrealista** | ![Prisma](https://img.shields.io/badge/Arte%20Prismático-06B6D4?style=flat-square) | **5** | Cristales de bismuto, prismas ópticos, cómic *halftone* y mandalas hipnóticos | `bismuth-paradox`, `prog-prism`, `chroma-flow`, `acid-mandala`, `psychedelic-gears`, `pop-halftone` *(claro)* |

<details>
<summary><strong>Ver el catálogo completo de los 53 temas nativos (34 Oscuros · 19 Claros)</strong></summary>

<br>

| # | Tema | ID | Modo | Temática / Estilo |
| :---: | :--- | :--- | :---: | :--- |
| 1 | **Abyssal Dive** | `abyssal-dive` | Oscuro | Bioluminiscencia abisal y azul profundo |
| 2 | **Acid Mandala** | `acid-mandala` | Oscuro | Geometría neón psicodélica y camaleón |
| 3 | **Analog Dread** | `analog-dread` | Oscuro | Atmósfera VHS y suspenso analógico |
| 4 | **Aquascape** | `aquascape` | Oscuro | Flora subacuática serena y agua esmeralda |
| 5 | **Bauhaus Swiss** | `bauhaus-swiss` | Claro | Retícula modernista y acentos suizos |
| 6 | **Biolum Mycelium** | `biolum-mycelium` | Oscuro | Hongos bioluminiscentes y ajolote nocturno |
| 7 | **Bismuth Paradox** | `bismuth-paradox` | Oscuro | Cristales iridiscentes de bismuto (`prism_spectrum`) |
| 8 | **Blueprint CAD** | `blueprint-cad` | Oscuro | Plano técnico de ingeniería y cian CAD |
| 9 | **Chroma Flow** | `chroma-flow` | Oscuro | Degradados fluidos y luz espectral |
| 10 | **Chrono Eclipse** | `chrono-eclipse` | Oscuro | Corona de eclipse solar total y cielo obsidiana |
| 11 | **Clockwork Brass** | `clockwork-brass` | Oscuro | Engranajes steampunk, latón y brillo ámbar |
| 12 | **Cottage Berry** | `cottage-berry` | Claro | Frutos rojos campestres y crema cálido |
| 13 | **CRT Phosphor** | `crt-phosphor` | Oscuro | Terminal clásica de fósforo verde y *scanlines* |
| 14 | **Cyber Bit** | `cyber-bit` | Oscuro | Metrópoli ciberpunk pixel art y monorriel neón |
| 15 | **Dark Academia** | `dark-academia` | Oscuro | Biblioteca a la luz de velas, cuero y caoba |
| 16 | **Deep Cosmos** | `deep-cosmos` | Oscuro | Nebulosas estelares y exploración espacial |
| 17 | **E-Ink Paper** | `e-ink-paper` | Claro | Papel monocromo tipo lector electrónico sin fatiga |
| 18 | **Espresso Craft** | `espresso-craft` | Oscuro | Café tostado artesanal, nogal y crema cálida |
| 19 | **Event Horizon** | `event-horizon` | Oscuro | Agujero negro relativista y arco dorado |
| 20 | **Evergreen** | `evergreen` | Oscuro | Bosque nórdico brumoso y verde esmeralda |
| 21 | **Frutiger Aqua** | `frutiger-aqua` | Claro | Vidrio brillante 2000s, burbujas y cielo azul |
| 22 | **Gameboy Sage** | `gameboy-sage` | Claro | Estética retro portátil verde salvia |
| 23 | **Glacial** | `glacial` | Claro | Glaciares árticos nítidos y azul escarcha |
| 24 | **Hellas Polychroma** | `hellas-polychroma` | Oscuro | Mármol clásico policromado (`prism_spectrum`) |
| 25 | **Inti Andes** | `inti-andes` | Oscuro | Cumbres andinas, curvas doradas y cóndor |
| 26 | **Kernel Dev** | `kernel-dev` | Oscuro | Ingeniería de sistemas minimalista sin reflejos |
| 27 | **Kintsugi Lacquer** | `kintsugi-lacquer` | Oscuro | Laca negra japonesa con vetas de oro fundido |
| 28 | **Lavender Mist** | `lavender-mist` | Claro | Niebla matutina suave y lavanda botánica |
| 29 | **Lilac Dream** | `lilac-dream` | Claro | Lila pastel luminoso y atmósfera serena |
| 30 | **Matcha Latte** | `matcha-latte` | Claro | Lino cálido, té matcha japonés y Shiba Inu |
| 31 | **Moonlight Pearl** | `moonlight-pearl` | Claro | Blanco perla luminoso y plata suave |
| 32 | **Noir Art Deco** | `noir-artdeco` | Oscuro | Lujo geométrico dorado años 20 y carbón |
| 33 | **Obsidian Eden** | `obsidian-eden` | Oscuro | Piedra volcánica negra y follaje exuberante |
| 34 | **Paleo Amber** | `paleo-amber` | Oscuro | Resina fósil ámbar y atardecer cálido |
| 35 | **Peach Cloud** | `peach-cloud` | Claro | Durazno pastel y nubes suaves al atardecer |
| 36 | **Pixel Arcade** | `pixel-arcade` | Oscuro | Neón arcade 16-bit vibrante |
| 37 | **Pixel Dungeon** | `pixel-dungeon` | Oscuro | Caldero de alquimia retro y magia pixel |
| 38 | **Pixel Lo-Fi** | `pixel-lofi` | Oscuro | Tren nocturno bajo lluvia, vinilo y gato lo-fi |
| 39 | **Pixel Valley** | `pixel-valley` | Claro | Valle soleado pixel art con molino |
| 40 | **Polar Aurora** | `polar-aurora` | Oscuro | Auroras boreales y zorro ártico en la nieve |
| 41 | **Pop Halftone** | `pop-halftone` | Claro | Trama de puntos pop-art y contraste cómic |
| 42 | **Prog Prism** | `prog-prism` | Oscuro | Refracción óptica icónica y espectro de luz |
| 43 | **Psychedelic Gears** | `psychedelic-gears` | Oscuro | Relojería caleidoscópica surrealista (`prism_spectrum`) |
| 44 | **Sakura Cherry** | `sakura-cherry` | Claro | Cerezos en flor, santuario y kitsune |
| 45 | **Solarpunk Bloom** | `solarpunk-bloom` | Claro | Arquitectura ecológica soleada y oro botánico |
| 46 | **Sparta** | `sparta` | Oscuro | Bronce carmesí y acero espartano |
| 47 | **Stained Cathedral** | `stained-cathedral` | Oscuro | Rosetón de vitral gótico y luz violeta |
| 48 | **Strawberry Milk** | `strawberry-milk` | Claro | Crema de fresa pastel suave y acogedora |
| 49 | **Sunflower Haven** | `sunflower-haven` | Claro | Campo de girasoles dorados y colibrí |
| 50 | **Synthwave 84** | `synthwave-84` | Oscuro | Rejilla retrofuturista, sol magenta y cromo |
| 51 | **Terracotta Dune** | `terracotta-dune` | Claro | Arcilla mediterránea, lino y zorro fénec |
| 52 | **Ukiyo Ink** | `ukiyo-ink` | Claro | Grabado Gran Ola, Monte Fuji y papel washi |
| 53 | **Velvet Rose** | `velvet-rose` | Oscuro | Terciopelo burdeos profundo y brillo rosado |

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Sello propio: mascotas, cursores y libertad total

La mayoría de entornos se quedan en cambiar el fondo y el color de la barra. **Aether Engine le da a cada tema una personalidad viva —respetando siempre al 100 % tus preferencias y tus herramientas favoritas.**

<div align="center">
  <img src="docs/assets/demos/demo-terminal-files.webp" alt="Terminal de Aether Engine con mascota animada y AetherFiles nativo acoplado a Obsidian Eden" width="840">
  <br>
  <sub><em><strong>Obsidian Eden</strong> en acción: cursor de cristal propio, mascota zorro en el escritorio, mascota animada en la terminal (<strong>AetherFetch v2</strong>) y <strong>AetherFiles</strong> nativo fundido con el tema activo.</em></sub>
</div>

<br>

- **🐾 Mascotas animadas en tu escritorio *y* en tu terminal** — Cada tema trae su propia mascota que patrulla tu escritorio (con pausa automática a `0 FPS` en pantalla completa, Eco o GameMode) **y además** aparece animada dentro de tu terminal mediante **`AetherFetch v2`** (Kitty / Sixel / half-block Unicode) como una marca registrada propia de Aether Engine.
- **🖱️ Un cursor propio para cada tema** — Nada de flechas genéricas rompiendo tu estética. Cada tema cuenta con su propio paquete **Hyprcursor** calibrado (con fallback automático a **XCursor**) que cambia al instante junto con tu paleta, fondo y shader de barra.
- **🗂️ Respetamos al 100 % tu elección de gestor de archivos** — Aether Engine incluye **AetherFiles** integrado —nativo en Qt6/QML, doble panel, Undo/Redo de 50 pasos, papelera XDG y arrastrar/soltar seguro `Drag.Automatic`— con un **acoplamiento total al tema activo**. ¿Prefieres Thunar, Dolphin, Nautilus, Nemo o Yazi? Elígelo como predeterminado y Aether Engine respeta tu decisión sin imponerte nada.
- **🎨 Cohesión total sin esfuerzo** — Abre la terminal, explora tus carpetas, mueve el puntero, cambia de espacio o bloquea la sesión: cada borde, icono, cursor, mascota y sonido sutil se sincronizan como un solo mundo.

<br>

### Terminal animada (`AetherFetch v2`)

Tu terminal se adapta automáticamente a temas oscuros y claros con **mascotas WebP animadas con transparencia** renderizadas de forma nativa mediante Kitty Graphics, Sixel o *half-block* Unicode:

| Terminal oscura (`Ghostty` + mascota animada) | Terminal clara (`Kitty` + mascota animada) |
| :---: | :---: |
| <img src="docs/assets/demos/terminal-dark.jpg" width="430" alt="Terminal oscura con mascota animada AetherFetch v2"> | <img src="docs/assets/demos/terminal-light.jpg" width="430" alt="Terminal clara con mascota animada AetherFetch v2"> |

<div align="center">
  <h4>Conoce a 10 de las 53 mascotas animadas</h4>
  <sub><em>Cada tema trae su propia compañera viva en tu escritorio <strong>y</strong> dentro de tu terminal (<code>AetherFetch v2</code>) — animadas en vivo aquí abajo.</em></sub>
</div>

<br>

| <img src="docs/assets/demos/mascots/obsidian-eden.webp" width="124" alt="Obsidian Eden"> | <img src="docs/assets/demos/mascots/polar-aurora.webp" width="124" alt="Polar Aurora"> | <img src="docs/assets/demos/mascots/event-horizon.webp" width="124" alt="Event Horizon"> | <img src="docs/assets/demos/mascots/prog-prism.webp" width="124" alt="Prog Prism"> | <img src="docs/assets/demos/mascots/pixel-dungeon.webp" width="124" alt="Pixel Dungeon"> |
| :---: | :---: | :---: | :---: | :---: |
| **`obsidian-eden`**<br><sub>Zorro de cristal</sub> | **`polar-aurora`**<br><sub>Zorro ártico</sub> | **`event-horizon`**<br><sub>Ballena cósmica</sub> | **`prog-prism`**<br><sub>Búho prismático</sub> | **`pixel-dungeon`**<br><sub>Mago fantasma</sub> |
| <img src="docs/assets/demos/mascots/sakura-cherry.webp" width="124" alt="Sakura Cherry"> | <img src="docs/assets/demos/mascots/cottage-berry.webp" width="124" alt="Cottage Berry"> | <img src="docs/assets/demos/mascots/e-ink-paper.webp" width="124" alt="E-Ink Paper"> | <img src="docs/assets/demos/mascots/terracotta-dune.webp" width="124" alt="Terracotta Dune"> | <img src="docs/assets/demos/mascots/pixel-lofi.webp" width="124" alt="Pixel Lo-Fi"> |
| **`sakura-cherry`**<br><sub>Kitsune sakura</sub> | **`cottage-berry`**<br><sub>Erizo de frutos</sub> | **`e-ink-paper`**<br><sub>Gato origami</sub> | **`terracotta-dune`**<br><sub>Zorro fénec</sub> | **`pixel-lofi`**<br><sub>Gato lo-fi</sub> |

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Vistas previas en vivo

| Settings Hub y 8 estilos de Launcher | Cambio de temas y mascotas animadas |
| :---: | :---: |
| <img src="docs/assets/demos/demo-hub.webp" width="430" alt="Aether Settings Hub y personalidades del Launcher"> | <img src="docs/assets/demos/demo-themes.webp" width="430" alt="Cambio de temas en vivo y mascotas animadas"> |
| **Oscuro → Claro (*Matcha Latte* + Shiba)** | **Temas claros y FastPicker (*Ukiyo Ink*)** |
| <img src="docs/assets/demos/demo-dark-light.webp" width="430" alt="Transición oscuro a claro Matcha Latte"> | <img src="docs/assets/demos/demo-fastpicker.webp" width="430" alt="Temas claros y FastPicker"> |

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Qué lo hace diferente

- **Disciplina Zero-Idle real (`0.0 wakeups/s`)** — Auditado estáticamente en los `137` archivos QML: **0 bucles `FrameAnimation`** y **0 temporizadores incondicionales**. Los overlays pesados (*Settings Hub, Launcher, Palette, Files, Theme Studio*) se montan con `Loader` asíncrono y liberan memoria al cerrarse. Incluso la reactividad de audio solo despierta cuando hay reproducción MPRIS o sonido Zen Focus activo, y vuelve a `0 FPS` en silencio. La automatización solar claro/oscuro duerme hasta el amanecer o atardecer astronómico exacto mediante `tokio::time::sleep_until`.
- **Motor perceptual de color (`OKLCH` + `APCA`)** — Sin grises apagados de sRGB durante las transiciones. Las paletas se derivan en OKLCH y se validan con contraste APCA (`|Lc| ≥ 75` texto base, `≥ 60` sintaxis, `≥ 90` alto contraste), incluyendo perfiles de accesibilidad visual (*Deuteranopía, Protanopía, Tritanopía*).
- **Shaders GLSL 440, textura táctil y detalle camaleónico** — Shaders `.frag.qsb` precompilados dan vida a 27 materiales de barra y dock **más 4 transiciones de entrada de panel en un solo disparo** (*Pixel Dissolve, Ink Wipe, Origami Fold, Holo Scan*), degradándose solos en modo Eco o GameMode. Las tarjetas de cristal añaden grano estático `64×64` a cero CPU (*Bayer Dither, Paper Fiber, Film Subtle*) y un destello de borde de un solo disparo al recibir foco. El reloj incluye 4 siluetas paramétricas (*Prism, Seal, Scallop, Pixel Bubble*) con márgenes seguros dinámicos y texto centrado para que siempre encuadre bien dentro del borde, además de micro-saltos locales de la mascota.
- **Theme Studio visual de 3 columnas + generador CLI** — Arrastra un fondo (y opcionalmente un `.webm` en bucle y mascota `.webp` para escritorio/fetch), elige entre 3 variantes OKLCH extraídas en Rust (*Equilibrado, Vibrante, Suave*), corrige el contraste APCA con un clic, revisa la barra anti Zip-Bomb en vivo y pruébalo con una **vista previa segura de 15 segundos** que se revierte sola si no te convence. ¿Prefieres terminal? `aetherctl theme from-wallpaper` y `aetherctl theme pack` usan exactamente el mismo motor.
- **8 personalidades de Launcher (`Super + A`) y paleta universal (`Super + K`)** — Alterna al instante entre *Classic, Spotlight, Categories, Dock, SmartList, Carousel, Compact* y *Modular*. La paleta incluye calculadora recursiva segura (sin `eval()`), conversor HEX/RGB/HSL/OKLCH en vivo, diccionario técnico local `tr:` y salto rápido `@` a ventanas, escritorios y temas.
- **Suite diaria y ergonomía para devs** — Gestor de archivos nativo de doble panel (**AetherFiles**) con Undo/Redo de 50 pasos, papelera XDG, cuotas seguras en archivos comprimidos y arrastrar/soltar nativo `Drag.Automatic` (`text/uri-list`); tarjeta **Quick Dev &amp; Power** en el Centro de Control (perfil energético, toggle de VPN bajo demanda y puertos dev locales copiables) más inspector `/proc` de los 3 mayores consumidores de CPU/RAM sin polling; sincronización bidireccional de **listas Markdown** (`- [ ]` ↔ `- [x]`) en Notas Rápidas por `inotify`; sonidos **PCM 44.1 kHz** en Rust puro y Zen Focus; grabador GPU (`NVENC`/`VAAPI`); **AetherFetch v2** (Kitty / Sixel / half-block Unicode); brillo externo **DDC/CI**; perfiles de tabletas gráficas; exportaciones reversibles y aisladas para 8 apps (*Kitty, Ghostty, Alacritty, Neovim, btop, Starship, GTK3/4, Qt5/6 + Kvantum*); y **15 idiomas** (`1,115` claves cada uno) con espejado **RTL** completo para árabe.
- **Seguridad en profundidad** — `unsafe_code = "forbid"` en todo el workspace de Rust, `0` `unwrap()`/`expect()`/`panic!` en producción, socket Unix verificado por UID con `SO_PEERCRED` (límite `64 KiB` NDJSON), secretos en `Zeroizing` / `RedactedSecret`, cambio de contraseña en 2 pasos PAM + PTY (token de un solo uso de `120 s`), paquetes firmados con **Ed25519** y lockscreen aislado supervisado con fail-safe `< 500 ms` (`0.025 ms` simulado).

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Arquitectura y soporte de compositores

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

  SOCK(("Socket Unix\n0600 · SO_PEERCRED\nNDJSON ≤ 64 KiB")):::socket
  API(("API Loopback (opt-in)\n127.0.0.1 · Bearer\nREST / WS")):::optin

  DAEMON["aetherd (Tokio)\nestado · zbus · PTY\nSmartPauseEngine"]:::daemon
  CORE["aether-core (puro)\nOKLCH/APCA · BLAKE3\nEd25519 · audio PCM"]:::core
  COMP["aether-compositor\nCompositorBackend"]:::comp

  HYPR["Hyprland (Lua / IPC)"]:::target
  NIRI["Niri (KDL / socket)"]:::target
  SWAY["Sway / SwayFX (i3-ipc)"]:::target
  WLR["River · LabWC · MangoWC"]:::target
  I3["i3 X11 (demonio + tema)"]:::optin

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

| Compositor | Nivel | Servidor | Integración |
| :--- | :--- | :--- | :--- |
| **Hyprland (`Aether-HY`)** | Tier 1 | Wayland | Shell Wayland completo (`layer-shell`), islas flotantes, *Special Workspace* y resortes cinemáticos |
| **Niri (`Aether-Niri`)** | Tier 1 | Wayland | Shell Wayland completo, cinta de columnas desplazables + Overview, `niri_aether.kdl` aislado |
| **Sway / SwayFX (`Aether-Sway`)** | Tier 1 | Wayland | Shell Wayland completo, barra teclado-primero, modos/layouts/scratchpad y blur SwayFX automático |
| **River (`Aether-River`)** | Tier 2 | Wayland | Shell Wayland (`wlroots`), matriz multi-etiqueta `u32` y planificador `rivertile`/`riverctl` |
| **LabWC (`Aether-LabWC`)** | Tier 2 | Wayland | Shell Wayland (`wlroots`), barra de tareas stacking + `themerc-override` atómico |
| **MangoWC (`Aether-Mango`)** | Tier 2 | Wayland | Shell Wayland (`wlroots`), etiquetas estilo dwm (`1..9`) ultra-mínimas + glifo de layout |
| **i3 (`Aether-i3`)** | Tier 3 | X11 | Demonio y puente de temas (conserva `i3bar`/`polybar`), `aether-theme.conf`, `picom.conf` eco, `.Xresources`/`rofi` |
| **bspwm (`Aether-bspwm`)** | Tier 3 | X11 | Demonio y puente de temas (conserva `polybar`/`sxhkd`), parser `bspc` y `aether-theme.sh` |
| **Openbox (`Aether-Openbox`)** | Tier 3 | X11 | Demonio y puente de temas (conserva `tint2`/menú), `themerc` OKLCH compartido + `openbox --reconfigure` |
| **Qtile (`Aether-Qtile`)** | Tier 3 | Wayland y X11 | Demonio y puente de temas (conserva barra Qtile), `aether_palette.py` tipado + `qtile cmd-obj` |
| **AwesomeWM (`Aether-Awesome`)** | Tier 3 | X11 | Demonio y puente de temas (conserva `wibox`), tabla Lua `beautiful` `aether_theme.lua` + `awesome-client` |

Consulta [`docs/window-multitasking.md`](./docs/window-multitasking.md) para ver la matriz completa de 3 niveles · 11 ediciones y los snippets en 1 línea.

<details>
<summary><strong>Explorar los 5 crates de Rust y métricas verificadas de auditoría</strong></summary>

<br>

| Crate / Área | Archivos | Líneas | Responsabilidad |
| :--- | :---: | :---: | :--- |
| `crates/aether-protocol` | 37 | 10,704 | Contratos IPC NDJSON, esquema `manifest.json` v2, ajustes, SDK `aether-ipc` |
| `crates/aether-core` | 91 | 46,776 | Dominio puro: color OKLCH/APCA, caché BLAKE3 LRU, Ed25519, audio PCM, archivos |
| `crates/aether-compositor` | 11 | 6,559 | Trait `CompositorBackend` para Hyprland, Niri, Sway/SwayFX, River, LabWC, MangoWC e i3 |
| `crates/aetherd` | 89 | 33,652 | Demonio asíncrono Tokio, gestor de estado, D-Bus (`zbus`), PTY, supervisor de lockscreen |
| `crates/aetherctl` | 40 | 13,690 | CLI, validador/empaquetador de temas, suite de benchmarks offline, `doctor --fix`, TUI |
| `shell/` (QML + JS + GLSL) | 151 | 64,612 | UI Quickshell, 4 sub-stores reactivos + `StateDiff.js`, 9 shaders GLSL 440 |

> [!NOTE]
> **Extras opcionales sin peso innecesario:** la API loopback REST/WebSocket (`/v1/status`, `/v1/theme`, `/v1/ws`) ya está conectada en `aetherd` y **desactivada por defecto** (`enabled: false`, bind estricto a `127.0.0.1`/`::1`, token Bearer en tiempo constante, `0` sockets/tareas al estar apagada). El sandbox de plugins con `wasmi` (`crates/aether-core/src/wasm_sandbox.rs`) vive detrás de `--features wasm-plugins` (**APAGADO** por defecto, sin `wasmtime`, con límite de *fuel* y memoria). Para reproducir métricas reales de `/proc` en tu equipo ejecuta `./scripts/bench-idle.sh` (ver [`docs/benchmarks.md`](./docs/benchmarks.md)).

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Instalación

> [!TIP]
> **100 % no destructivo y reversible:** Nunca ejecutes `./install.sh` con `sudo`. Cada configuración existente que toca se respalda atómicamente en `~/.local/state/aether/backups/` (con `manifest.json`) y puedes revertir en cualquier momento con `./install.sh` (**Restaurar**) o `aetherctl restore`.

### Inicio rápido (Instalador interactivo TUI)

```bash
git clone https://github.com/cesarsoriano-dev/Aether-engine.git
cd Aether-engine
./install.sh
```

El asistente modular interactivo te guía paso a paso sin configuraciones manuales a ciegas:

- **TUI en 6 idiomas** (`es`, `en`, `ru`, `de`, `zh`, `ja`) con degradación automática a ASCII monocromo en `TERM=linux`.
- **Instalación precompilada en 5 segundos y paquetes divididos** — usa `--prebuilt` (HTTPS + verificación estricta `SHA256SUMS` en un `mktemp -d` privado) o paquetes divididos de AUR (`aether-engine-bin` + meta-paquete por edición), además de specs RPM divididos para Fedora/openSUSE y NixOS declarativo (`programs.aether-engine.edition`).
- **Detección honesta de distro y edición** — soporte Wayland completo en **Arch / CachyOS / EndeavourOS**, **Fedora**, **openSUSE**, **NixOS**, **Ubuntu 24.10+** y **Debian Testing (Trixie/Sid)**. En **Linux Mint**, **Debian Stable (Bookworm o anterior)** y **Ubuntu &le; 24.04**, las ediciones Wayland Tier 1/2 se rechazan limpiamente mientras que **Tier 3 Daemon &amp; Theme Bridge** (`i3`, `bspwm`, `openbox`, `qtile`, `awesome`) se instalan con `--prebuilt` (sin requerir Quickshell).
- **Ediciones selectivas y cuarentena reversible** — pasa `--edition <wm>` para instalar únicamente los snippets aislados de tu entorno; los conflictos previos se ponen en cuarentena reversible (`--quarantine-mode clean|coexist|abort`) con un `restore-previous.sh` generado.
- **Paquete completo de 53 temas (`themes-v1`)** — fondos, **101** loops `.webm`, mascotas y cursores viven en el Release verificado con SHA-256 [**`𝐓𝐡𝐞𝐦𝐞𝐬_𝟎𝟏` (`themes-v1`)**](https://github.com/cesarsoriano-dev/Aether-engine/releases/tag/themes-v1); `./install.sh` te ofrece descargarlos y verificarlos automáticamente (o usa `--fetch-themes`). Explora los 53 temas en la [**Galería Web Interactiva**](https://cesarsoriano-dev.github.io/Aether-engine/).
- **Actualización segura y rollback atómico** — simula todo sin escribir con `--dry-run`, actualiza los **53 temas nativos** conservando tus temas propios intactos y restaura cualquier snapshot desde `~/.local/state/aether/backups/`.

### Flags útiles del instalador

```bash
./install.sh --dry-run                      # Simula el plan completo sin escribir ningún archivo
./install.sh --edition niri --prebuilt      # Instalación en 5s verificada con SHA-256 para una edición
./install.sh --release-tag latest           # Selecciona el Release latest o tag v* con --prebuilt
./install.sh --from-source                  # Compila localmente en lugar de bajar binarios precompilados
./install.sh --quarantine-mode coexist      # Manejo no interactivo de conflictos (clean|coexist|abort)
./install.sh --fetch-themes                 # Descarga y verifica SHA-256 de los 53 temas (themes-v1)
./install.sh --lang es                      # Arranca directo en es, en, ru, de, zh o ja
./install.sh --no-color                     # Desactiva colores ANSI (también respeta NO_COLOR=1)
./install.sh --help                         # Muestra todas las opciones CLI disponibles
```

> [!NOTE]
> **Usuarios de NixOS:** `./install.sh` detecta NixOS automáticamente y usa el flujo declarativo con **`flake.nix`** (cero comandos imperativos de paquetes). También puedes instalar directo con `nix profile install .#aether-engine` o importar `packaging/nixos/home-manager-module.nix`.

### Requisitos previos

- **Rust** `1.85+` (Edición 2024) · **Qt 6** + **Quickshell** (`quickshell`, `qsb`)
- **Compositor:** Hyprland, Niri, Sway/SwayFX, River, LabWC, MangoWC o i3 (X11 modo demonio y temas)
- **Herramientas opcionales:** `wpctl`, `brightnessctl`, `cava`, `grim`, `slurp`, `wl-copy`, `ddcutil`, `hyprcursor-util`

### Verificar, reparar y probar

```bash
# Diagnóstico de salud o elige Opción 2 (Reparar / Diagnosticar) en ./install.sh
aetherctl doctor
aetherctl doctor --fix --dry-run

# Aplica cualquiera de los 53 temas nativos y prueba AetherFetch v2
aetherctl theme apply evergreen && aetherctl fetch

# Ejecuta la suite aislada de pruebas del instalador (17/17 checks, cero escrituras al host)
./scripts/installer/test_installer.sh

# Ejecuta la suite offline de benchmarks y disciplina Zero-Idle
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

<details>
<summary><strong>Compilación manual, empaquetado Arch/Fedora/openSUSE y rollback seguro</strong></summary>

<br>

- **Compilación manual con Cargo:**
  ```bash
  cargo build --release --workspace
  install -Dm755 target/release/aetherd target/release/aetherctl ~/.local/bin/
  ```
- **Plantillas por distribución:** `packaging/arch/PKGBUILD-bin` (8 paquetes divididos), `packaging/arch/PKGBUILD`, `packaging/arch/update-aur-checksums.sh`, `packaging/fedora/aether-engine.spec`, `packaging/opensuse/aether-engine.spec` y `packaging/nixos/home-manager-module.nix` — ver [docs/packaging.md](./docs/packaging.md).
- **Rollback seguro:**
  ```bash
  # Restaurar atómicamente desde un snapshot guardado (~/.local/state/aether/backups/)
  ./install.sh   # Opción 4: Restaurar Respaldo / Desinstalar
  aetherctl restore

  # Revertir una integración de app específica (conserva tu .aether.bak original)
  aetherctl apps rollback <target>
  ```

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Atajos de teclado

Todos los atajos vienen sin colisiones por defecto y son 100 % editables en [`systemd/hyprland-aether-binds.conf`](./systemd/hyprland-aether-binds.conf), [`systemd/niri-aether-binds.kdl`](./systemd/niri-aether-binds.kdl) y [`systemd/sway-aether-binds.conf`](./systemd/sway-aether-binds.conf).

### Overlays, apps y herramientas rápidas

| Atajo | Acción | Comando |
| :--- | :--- | :--- |
| <kbd>Super</kbd> + <kbd>Espacio</kbd> | Launcher de aplicaciones (8 estilos) | `aetherctl launcher toggle` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>Enter</kbd> | Settings Hub unificado | `aetherctl settings toggle` |
| <kbd>Super</kbd> + <kbd>V</kbd> | Historial del portapapeles (`cliphist`) | `aetherctl clipboard toggle` |
| <kbd>Super</kbd> + <kbd>Enter</kbd> | Terminal Scratchpad desplegable | Espacio `special:magic` |
| <kbd>Super</kbd> + <kbd>T</kbd> | Abrir terminal | `ghostty` |
| <kbd>Super</kbd> + <kbd>W</kbd> | Siguiente fondo del tema activo (`< 15 ms`) | `aetherctl wallpaper next` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>W</kbd> | Fast Picker cinematográfico de temas y fondos | `aetherctl toggle-picker` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> | Captura de región (al portapapeles) | `aetherctl screenshot region` |
| <kbd>Print</kbd> | Captura de pantalla completa (al portapapeles) | `aetherctl screenshot full` |

> [!TIP]
> También puedes asignar `aetherctl palette toggle` (Paleta universal) y `aetherctl files open` (AetherFiles) a tus teclas favoritas —por ejemplo <kbd>Super</kbd> + <kbd>K</kbd> y <kbd>Super</kbd> + <kbd>E</kbd>— o abrirlos directo desde la barra superior y el launcher.

### Ventanas, espacios de trabajo y sesión

| Atajo | Acción | Notas |
| :--- | :--- | :--- |
| <kbd>Super</kbd> + <kbd>Q</kbd> | Cerrar ventana activa | `killactive` |
| <kbd>Super</kbd> + <kbd>D</kbd> | Maximizar / Restaurar ventana (con barra y dock visibles) | Toggle `fullscreen, 1` |
| <kbd>Super</kbd> + <kbd>F</kbd> | Pantalla completa total (oculta barra y dock) | Toggle `fullscreen, 0` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>F</kbd> | Alternar ventana flotante | `togglefloating` |
| <kbd>Super</kbd> + <kbd>J</kbd> / <kbd>Shift</kbd> + <kbd>J</kbd> | Alternar / intercambiar división (*split*) | Control del layout *dwindle* |
| <kbd>Super</kbd> + <kbd>1</kbd>–<kbd>9</kbd> | Cambiar al espacio `1–9` | También haciendo clic en la barra |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>1</kbd>–<kbd>9</kbd> | Mover ventana activa al espacio `1–9` | Sigue a la ventana |
| <kbd>Super</kbd> + <kbd>KP_1</kbd>–<kbd>KP_0</kbd> | Espacios extendidos `11–20` | Teclado numérico (`Bloq Num` activo) |
| <kbd>Super</kbd> + <kbd>Shift</kbd>/<kbd>Alt</kbd> + <kbd>KP_1</kbd>–<kbd>KP_0</kbd> | Mover ventana a `11–20` (siguiendo / silencioso) | Flujo numérico estilo HyDE |
| <kbd>Super</kbd> + <kbd>Rueda</kbd> · <kbd>Clic izq</kbd>/<kbd>der</kbd> | Ciclar espacios · Mover / redimensionar ventana | También rueda sobre la barra |
| <kbd>Super</kbd> + <kbd>L</kbd> / <kbd>Super</kbd> + <kbd>S</kbd> | Bloquear pantalla / Menú de sesión y energía | `aetherctl lock` / `session toggle` |
| <kbd>Super</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> | Restaurar snapshot atómico | `aetherctl restore` |

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Crea tu propio tema

A Aether Engine solo le importan los archivos finales dentro de tu carpeta de tema: usa el flujo creativo que prefieras, **sin necesidad de saber Rust**.

```text
themes/mi-tema/
├── manifest.json          # Obligatorio: ID en kebab-case, semillas de paleta, shader y metadatos (Schema v2)
├── preview.webp           # Obligatorio: portada 1600×900
├── wallpapers/            # Obligatorio: fondos estáticos 2560×1440 / 4K (.webp / .jpg)
├── animated/              # Opcional: loops animados (1080p30 VP9 .webm)
├── cursor/                # Opcional: Hyprcursor (.hlc) + fallback XCursor
├── fetch/                 # Opcional: mascota de terminal (400×400 .webp transparente)
├── pets/                  # Opcional: mascota animada de escritorio (≤ 384×512 .webp transparente)
└── icons/                 # Opcional: plantilla folder.svg.tpl (genera 64 iconos SVG)
```

### Las únicas 4 reglas a tener en cuenta

1. **Cuotas (anti Zip-Bomb):** mantén tu tema bajo **50 MiB descomprimidos** y **50 archivos**, con **cero symlinks**.
2. **Colores legibles:** el texto base debe pasar **APCA `|Lc| ≥ 75`** (`≥ 60` en sintaxis); `aetherctl` lo valida automáticamente por ti.
3. **Exportación limpia:** exporta fondos estáticos en `2560×1440` o `3840×2160`, y usa escalado *nearest-neighbor* (`-filter Point` / `:flags=neighbor`) si tu tema es pixel art.
4. **Plantillas opcionales:** si quieres guías de zonas seguras para barra, dock, widgets o hotspots de cursor, toma los SVG y `manifest.template.json` en [`docs/creator-kit/`](./docs/creator-kit/README.es.md).

```bash
# Opción A: generar un tema directo desde cualquier fondo (OKLCH + APCA >= 75)
aetherctl theme from-wallpaper ~/Imagenes/fondo.png --name "Mi Tema" --variant balanced

# Opción B: validar y auditar una carpeta creada a mano
aetherctl validate themes/mi-tema/manifest.json
aetherctl theme audit themes/mi-tema

# Empaquetar en .aether.tar.zst auditado (+ SHA-256)
aetherctl theme pack themes/mi-tema

# Probarlo en vivo (o usa Theme Studio para vista previa segura de 15 s)
aetherctl theme apply mi-tema
```

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Documentación y contribución

- **Documentación (`mdBook`):** [`docs/book/src/SUMMARY.md`](./docs/book/src/SUMMARY.md)
- **Kit para creadores de temas:** [English](./docs/creator-kit/README.md) · [Español](./docs/creator-kit/README.es.md)
- **Guías técnicas:** [Efectos de barra](./docs/bar-effects.md) · [Personalidades del Launcher](./docs/launcher-personalities.md) · [Ventanas y multitarea](./docs/window-multitasking.md) · [SDK IPC (`aether-ipc`)](./docs/aether-ipc-sdk.md) · [Benchmarks](./docs/benchmarks.md) · [Empaquetado](./docs/packaging.md)
- **Gobernanza del proyecto y cita:** [Guía de contribución](./CONTRIBUTING.md) · [Política de seguridad](./SECURITY.md) · [Cita (`CITATION.cff`)](./CITATION.cff) · [Checklist de release](./docs/release-checklist.md) · [Licencia MIT](./LICENSE-MIT) · [Licencia Apache-2.0](./LICENSE-APACHE)
- **Galería Web:** [Galería Interactiva de 53 Temas](https://cesarsoriano-dev.github.io/Aether-engine/)
- **Antes de abrir un PR, ejecuta:**
  ```bash
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo nextest run --workspace --no-fail-fast
  ```

<br>

<div align="center">
  <img src="docs/assets/icon.png" width="56" alt="Icono de Aether Engine">
  <p><strong>Construido con obsesión por el detalle, el silencio y la velocidad.</strong></p>
  <p><sub>Licencia dual MIT OR Apache-2.0 · Si Aether Engine mejoró tu escritorio Linux, ¡deja una ⭐ en GitHub!</sub></p>
</div>

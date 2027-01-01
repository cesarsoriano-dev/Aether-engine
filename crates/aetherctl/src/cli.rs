use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

/// Control CLI and benchmark runner for Aether Engine v2.1.
#[derive(Debug, Parser)]
#[command(name = "aetherctl", version, about = "Aether Engine v2.1 CLI")]
pub struct Cli {
    /// Override Unix socket path (defaults to `$XDG_RUNTIME_DIR/aether/aether.sock`).
    #[arg(long, global = true)]
    pub socket: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Manage active themes.
    Theme {
        #[command(subcommand)]
        action: ThemeCommand,
    },
    /// Manage per-monitor wallpapers.
    Wallpaper {
        #[command(subcommand)]
        action: WallpaperCommand,
    },
    /// Query current daemon state snapshot.
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Benchmark hot-path IPC latency, cold/hot media + OKLCH/APCA, RSS, failover, and Zero-Idle audit.
    Bench {
        /// Number of IPC round-trip iterations for hot-path measurement.
        #[arg(long, default_value_t = 25)]
        iterations: u32,

        /// Optional image file path for cold-path decode/resize/OKLCH benchmark.
        #[arg(long)]
        image: Option<PathBuf>,

        /// Structured reproducible report format (`json` or `markdown`).
        #[arg(long, value_enum)]
        report: Option<BenchReportArg>,

        /// Optional output path written atomically instead of stdout.
        #[arg(long)]
        out: Option<PathBuf>,

        /// Exit with non-zero status if any hard performance budget fails.
        #[arg(long)]
        check_budgets: bool,

        /// Optional path to `shell/` directory for the Zero-Idle QML static audit.
        #[arg(long)]
        shell_dir: Option<PathBuf>,

        /// Deterministic offline mode for CI (skips live daemon IPC and RSS sampling).
        #[arg(long)]
        offline: bool,

        #[arg(long)]
        compare: bool,
    },
    #[command(args_conflicts_with_subcommands = true)]
    Fetch {
        #[command(subcommand)]
        action: Option<FetchSubcommand>,

        #[arg(
            help = "Path to the WebP, GIF, PNG, or JPG asset (defaults to active theme's fetch.asset)."
        )]
        asset: Option<PathBuf>,

        #[arg(
            long,
            default_value_t = 1,
            help = "Number of animation loops to play (0 = infinite)."
        )]
        loops: u32,

        #[arg(
            long,
            default_value_t = 26,
            help = "Target terminal columns for image placement."
        )]
        columns: u32,

        #[arg(
            long,
            default_value_t = 14,
            help = "Target terminal rows for image placement."
        )]
        rows: u32,

        #[arg(
            long = "static",
            default_value_t = false,
            help = "Force static Frame 0 rendering even on animated terminals."
        )]
        static_frame: bool,

        #[arg(long, value_enum, default_value_t = FetchProtocolArg::Auto, help = "Explicit graphics protocol override.")]
        protocol: FetchProtocolArg,

        #[arg(
            long,
            default_value_t = false,
            help = "Render graphic/art only without invoking Fastfetch."
        )]
        no_fastfetch: bool,
    },
    /// Run environment, daemon, and Qt6/Quickshell health diagnostics (optionally with guided `--fix`).
    Doctor {
        /// Run guided user-space self-repair with non-destructive `.aether.bak` backups.
        #[arg(long)]
        fix: bool,
        /// Preview planned repairs without modifying disk (requires `--fix`).
        #[arg(long)]
        dry_run: bool,
        /// Apply planned safe user-space repairs without interactive confirmation.
        #[arg(long)]
        yes: bool,
        #[arg(
            long,
            help = "Scan for rival dotfile suites and conflicting daemons (read-only)."
        )]
        scan_conflicts: bool,
        /// Emit structured JSON report.
        #[arg(long)]
        json: bool,
    },
    /// Strictly validate a theme manifest.json against schema v2.
    Validate {
        /// Path to the manifest.json file.
        manifest: PathBuf,
    },
    /// Watch a build command and report progress/exit code to aetherd.
    Watch {
        /// Command and arguments to execute (pass after `--`).
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Manage language-agnostic external bar widgets over NDJSON.
    Widget {
        #[command(subcommand)]
        action: WidgetCommand,
    },
    /// Inspect local listening TCP ports, container sockets, and daemon state on demand.
    Inspect {
        #[command(subcommand)]
        action: Option<InspectCommand>,
    },
    Vpn {
        #[command(subcommand)]
        action: VpnCommand,
    },
    Notes {
        #[command(subcommand)]
        action: NotesCommand,
    },
    /// Print a community showcase summary of the active theme and environment.
    Showcase,
    /// Restore `$XDG_STATE_HOME/aether/generated/` atomically from a rollback snapshot.
    Restore {
        /// Optional explicit snapshot directory (defaults to latest snapshot).
        #[arg(long)]
        snapshot: Option<PathBuf>,
    },
    /// Lock the active Wayland session via Aether's isolated `ext-session-lock-v1` lockscreen.
    Lock,
    /// Toggle the cinematic full-screen Wallpaper & Theme Fast Picker (`Super + Shift + W`).
    #[command(name = "toggle-picker")]
    TogglePicker,
    /// Adjust volume or brightness via `wpctl`/`brightnessctl` and trigger the ephemeral OSD.
    Osd {
        #[command(subcommand)]
        action: OsdCommand,
    },
    /// Control the ephemeral `AetherWelcome` first-boot onboarding wizard.
    Welcome {
        #[command(subcommand)]
        action: WelcomeCommand,
    },
    Gaming {
        #[command(subcommand)]
        action: GamingCommand,
    },
    Monitor {
        #[command(subcommand)]
        action: MonitorCommand,
    },
    Streamer {
        #[command(subcommand)]
        action: StreamerCommand,
    },
    Store {
        #[command(subcommand)]
        action: crate::store_cli::StoreCommand,
    },
    Scratchpad {
        #[command(subcommand)]
        action: crate::scratchpad_cli::ScratchpadCommand,
    },
    Pip {
        #[command(subcommand)]
        action: crate::scratchpad_cli::PipCommand,
    },
    Font {
        #[command(subcommand)]
        action: crate::font_cli::FontCommand,
    },
    #[command(about = "Manage themed Starship prompt and native multi-shell fallback hooks.")]
    Prompt {
        #[command(subcommand)]
        action: crate::prompt_cli::PromptCommand,
    },
    /// Control the unified Aether Settings Hub overlay (`Super + Enter`).
    Settings {
        #[command(subcommand)]
        action: SettingsCommand,
    },
    Studio,
    Api {
        #[command(subcommand)]
        action: ApiCommand,
    },
    Plugin {
        #[command(subcommand)]
        action: PluginCommand,
    },
    /// Configure XKB keyboard layout dynamically via the active compositor.
    Keyboard {
        #[command(subcommand)]
        action: KeyboardCommand,
    },
    /// Configure Wayland night light (`off` or Kelvin `2500..=6500`).
    #[command(name = "night-light")]
    NightLight {
        /// Pass `off` to disable or a Kelvin temperature (`2500..=6500`).
        target: String,
    },
    /// Toggle Do Not Disturb notification mode (`on` or `off`).
    Dnd {
        #[arg(value_enum)]
        mode: DndArg,
    },
    #[command(visible_alias = "vault")]
    Profile {
        #[command(subcommand)]
        action: crate::vault_cli::ProfileCommand,
    },
    /// Configure Aether Shell interface language (`es-419`, `es-es`, `qu`, `en`, `de`, `pt`, `fr`, `it`).
    Language {
        #[command(subcommand)]
        action: LanguageCommand,
    },
    /// Configure Aether Bar style (`islands`, `full`, `minimal`), edge (`top`, `left`, `right`), or GPU surface effects.
    Bar {
        #[command(subcommand)]
        action: Option<BarCommand>,
        #[command(flatten)]
        surface: BarSurfaceArgs,
    },
    /// Control the native Glassmorphism App Launcher (`Super + Space`).
    Launcher {
        #[command(subcommand)]
        action: LauncherCommand,
    },
    /// Control the Universal Command Palette (`Super + K`: apps, `>`, `@`, `=`, HEX ↔ OKLCH).
    Palette {
        #[command(subcommand)]
        action: PaletteCommand,
    },
    /// Control the Zero-Idle Clipboard History modal (`Super + V`).
    Clipboard {
        #[command(subcommand)]
        action: ClipboardCommand,
    },
    /// Control the Zero-Idle AetherFiles manager (`Super + E`).
    Files {
        #[command(subcommand)]
        action: FilesCommand,
    },
    /// Configure the bottom floating Mini Dock (`always`, `intellihide`, `disabled`).
    Dock {
        #[command(subcommand)]
        action: DockCommand,
    },
    /// Play synthesized Zero-Idle system sounds or configure sound effects mode.
    Sound {
        #[command(subcommand)]
        action: SoundCommand,
    },
    /// Inspect or synchronize universal and auto-detected app theme integrations.
    Apps {
        #[command(subcommand)]
        action: AppsCommand,
    },
    /// Configure Rust-managed wallpaper Desktop Widgets (Clock, CPU/GPU, Animated Pet).
    Widgets {
        #[command(subcommand)]
        action: DesktopWidgetsCommand,
    },
    /// Configure Hyprcursor / XCursor theme and pixel size (`16..=64`) live.
    Cursor {
        #[command(subcommand)]
        action: CursorCommand,
    },
    /// Control the full-screen Glassmorphism Session / Suspend overlay (`Super + S`).
    Session {
        #[command(subcommand)]
        action: SessionCommand,
    },
    /// Capture full-screen or themed region screenshots (`grim` + `slurp` + `wl-copy`).
    Screenshot {
        #[command(subcommand)]
        action: ScreenshotCommand,
    },
    Demo {
        #[arg(long)]
        themes: Option<String>,
        #[arg(long, default_value_t = 4)]
        count: usize,
        #[arg(long, default_value_t = 2500)]
        interval_ms: u64,
        #[arg(long)]
        overlay_preview: bool,
        #[arg(long)]
        safe: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    Migrate {
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        input: Option<PathBuf>,
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        json: bool,
    },
    Icons {
        #[command(subcommand)]
        action: crate::icons_cli::IconsCommand,
    },
    Sync {
        #[command(subcommand)]
        action: crate::sync_cli::SyncCommand,
    },
    Tablet {
        #[command(subcommand)]
        action: crate::tablet_cli::TabletCommand,
    },
    Recorder {
        #[command(subcommand)]
        action: crate::recorder_cli::RecorderCommand,
    },
    Edition {
        #[command(subcommand)]
        action: crate::edition_cli::EditionCommand,
    },
    Niri {
        #[command(subcommand)]
        action: crate::niri_cli::NiriCommand,
    },
    Sway {
        #[command(subcommand)]
        action: crate::sway_cli::SwayCommand,
    },
    River {
        #[command(subcommand)]
        action: crate::river_cli::RiverCommand,
    },
    Bundle {
        #[command(subcommand)]
        action: crate::bundle_cli::BundleCommand,
    },
    Share {
        #[command(subcommand)]
        action: crate::share_cli::ShareCommand,
    },
    Portal {
        #[command(subcommand)]
        action: crate::portal_cli::PortalCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Toggle the full-screen Session / Suspend overlay (`Super + S`).
    Toggle,
    /// Lock the Wayland session aesthetically first, then suspend the system.
    Suspend,
    /// Gracefully log out of the active Wayland/X11 desktop session.
    Logout,
    /// Switch the active desktop shell between `aether` and `hyde`.
    Switch {
        #[arg(value_enum)]
        target: SessionTargetArg,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SessionTargetArg {
    Aether,
    Hyde,
}

#[derive(Debug, Subcommand)]
pub enum ScreenshotCommand {
    /// Open the non-blocking floating capture bar over the live interactive desktop.
    Bar {
        /// Initial mode (`region`, `window`, `full`, or `last`).
        #[arg(long, default_value = "region")]
        mode: String,
        /// Initial countdown delay in seconds (`0..=60`).
        #[arg(long, default_value_t = 0)]
        delay: u8,
    },
    /// Cancel any open capture bar, active countdown, or frozen screenshot session.
    Cancel,
    /// Print detected optional screenshot/OCR/editor/portal tools in JSON format.
    Check,
    /// Capture the full Wayland display, save PNG, copy to clipboard, and notify.
    Full {
        /// Optional countdown delay in seconds (`0..=60`).
        #[arg(long, default_value_t = 0)]
        delay: u8,
    },
    /// Select a region with the interactive editor, annotate, pin, OCR, save, or copy.
    Region {
        /// Optional countdown delay in seconds (`0..=60`).
        #[arg(long, default_value_t = 0)]
        delay: u8,
    },
    /// Capture and pre-select the currently focused compositor window.
    Window {
        /// Optional countdown delay in seconds (`0..=60`).
        #[arg(long, default_value_t = 0)]
        delay: u8,
    },
    /// Capture and pre-select the last committed screenshot region.
    Last {
        /// Optional countdown delay in seconds (`0..=60`).
        #[arg(long, default_value_t = 0)]
        delay: u8,
    },
}

#[derive(Debug, Subcommand)]
pub enum CursorCommand {
    /// Set cursor size in pixels (`16..=64`) live via Hyprland and GTK.
    Size { size: u32 },
    /// Set cursor theme name or `theme-default` to follow the active Aether theme.
    Theme { name: String },
}

#[derive(Debug, Subcommand)]
pub enum DesktopWidgetsCommand {
    /// Print current desktop widgets configuration and Gaming/Eco auto-suspension state.
    Status,
    /// Enable or disable the entire wallpaper desktop widgets layer (`0 FPS` when disabled).
    Toggle,
    /// Configure the animated GIF/WebP desktop pet companion.
    Pet {
        #[command(subcommand)]
        action: PetCommand,
    },
    /// Open the native Widget Gallery modal (`WidgetGalleryModal.qml`).
    Gallery,
    /// Enter or exit interactive drag-and-drop desktop widget edit mode.
    Edit {
        /// Pass `off` to exit edit mode (defaults to `on`).
        #[arg(default_value = "on")]
        mode: String,
    },
    /// Apply one of the 4 curated layout presets (`aether_classic`, `minimal_focus`, `system_monitor`, `clean_canvas`).
    Preset { preset: String },
    /// Add a native widget to the desktop (`clock`, `calendar`, `focus_timer`, etc.).
    Add { kind: String },
    /// Hide a native widget from the desktop.
    Remove { kind: String },
}

#[derive(Debug, Subcommand)]
pub enum PetCommand {
    /// Set a custom `.gif` or `.webp` override path (or pass `clear` to restore theme default).
    Set { path: String },
    /// Restore automatic theme-provided desktop pet (`PetAssetSource::ThemeDefault`).
    #[command(name = "theme-default")]
    ThemeDefault,
    /// Switch desktop pet movement behavior (`static`, `patrol`, or `wallpaper`).
    Mode {
        #[arg(value_enum)]
        mode: PetModeArg,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PetModeArg {
    Static,
    Patrol,
    Wallpaper,
}

#[derive(Debug, Subcommand)]
pub enum SoundCommand {
    /// Play a one-shot synthesized system sound event.
    Play {
        #[arg(value_enum)]
        event: SoundEventArg,
    },
    /// Enable or mute Aether system sound effects (`on` or `off`).
    Mode {
        #[arg(value_enum)]
        mode: SoundModeArg,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SoundEventArg {
    Startup,
    Shutdown,
    Lock,
    Volume,
    Theme,
    Overlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SoundModeArg {
    On,
    Off,
}

#[derive(Debug, Subcommand)]
pub enum AppsCommand {
    /// Show current symlink integration status for all managed applications.
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Atomically link all managed applications (backing up pre-existing files as `.aether.bak`).
    Sync {
        target: Option<String>,
        #[arg(long)]
        json: bool,
    },
    Rollback {
        target: String,
        #[arg(long)]
        json: bool,
    },
    Sandbox {
        #[command(subcommand)]
        action: crate::sandbox_cli::SandboxCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum LauncherCommand {
    /// Toggle visibility of `AetherLauncher.qml` via `aetherd`.
    Toggle,
    /// Inspect or configure the launcher personality (`classic`, `spotlight`, `categories`, `dock`, `smart-list`, `carousel`, `compact`, `modular`).
    Style {
        #[command(subcommand)]
        action: LauncherStyleCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum LauncherStyleCommand {
    /// Print the effective launcher configuration (persisted style, preview and modular blocks).
    Get,
    /// List the eight available launcher styles.
    List,
    /// Persist the active launcher style.
    Set {
        /// Launcher style token (kebab-case).
        style: String,
    },
    /// Preview a style without persisting it; use `clear` to revert to the persisted style.
    Preview {
        /// Launcher style token or `clear`.
        style: String,
    },
    /// Restore the default modular block layout.
    Reset,
}

#[derive(Debug, Subcommand)]
pub enum PaletteCommand {
    /// Toggle visibility of `AetherPalette.qml` via `aetherd`.
    Toggle,
}

#[derive(Debug, Subcommand)]
pub enum FilesCommand {
    Toggle,
    Open,
    New { path: Option<String> },
}

#[derive(Debug, Subcommand)]
pub enum ClipboardCommand {
    /// Toggle visibility of `AetherClipboardModal.qml` via `aetherd`.
    Toggle,
    /// List persisted pinned clipboard items.
    Pins,
    /// Pin a text entry so it survives history wipes and restarts.
    Pin {
        text: String,
        #[arg(long)]
        label: Option<String>,
    },
    /// Remove a pinned clipboard item by ID.
    Unpin { id: u64 },
    /// Run local `tesseract` OCR on a `cliphist` image entry and copy extracted text.
    Ocr { cliphist_id: String },
    /// Schedule automatic clipboard expiration when `x-kde-passwordManagerHint` is present (for `wl-paste --watch`).
    GuardSecret {
        #[arg(long, default_value_t = 30)]
        seconds: u32,
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum DockCommand {
    /// Set floating bottom dock visibility mode.
    Mode {
        #[arg(value_enum)]
        mode: DockModeArg,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DockModeArg {
    Always,
    Intellihide,
    Disabled,
}

#[derive(Debug, Subcommand)]
pub enum LanguageCommand {
    /// Persist and switch UI language instantly without restarting Quickshell.
    Set {
        #[arg(value_enum)]
        language: LanguageArg,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LanguageArg {
    #[value(name = "es-419", alias = "es")]
    EsLatam,
    #[value(name = "es-es")]
    EsSpain,
    Qu,
    En,
    De,
    Pt,
    Fr,
    It,
    Ja,
    #[value(name = "zh-cn", alias = "zh-CN", alias = "zh")]
    ZhCn,
    Ko,
    Ru,
    Pl,
    Tr,
    Ar,
}

#[derive(Debug, Subcommand)]
pub enum BarCommand {
    /// Set visual style of `Bar.qml` (`islands`, `full`, or `minimal`).
    Style {
        #[arg(value_enum)]
        style: BarStyleArg,
    },
    /// Set edge attachment of `Bar.qml` (`top`, `left`, or `right`).
    Position {
        #[arg(value_enum)]
        position: BarPositionArg,
    },
    /// Set thematic surface material mode (`theme` or `clean`).
    Material {
        #[arg(value_enum)]
        mode: BarMaterialModeArg,
    },
    /// List all built-in parametric GPU surface effects and detected custom `.frag.qsb` user shaders.
    Effects,
}

#[derive(Debug, Default, clap::Args)]
pub struct BarSurfaceArgs {
    /// Surface mode (`clean`, `theme`, or `custom`).
    #[arg(long = "surface-mode")]
    pub surface_mode: Option<String>,
    /// Built-in surface effect id (e.g. `ember_fire`, `frost_ice`, `prism_spectrum`, `kintsugi_veins`).
    #[arg(long)]
    pub effect: Option<String>,
    /// Procedural effect intensity (`0..=100`).
    #[arg(long)]
    pub intensity: Option<u8>,
    /// APCA frosted scrim opacity (`50..=95`).
    #[arg(long)]
    pub scrim: Option<u8>,
    /// Signature border glow strength (`0..=100`).
    #[arg(long)]
    pub glow: Option<u8>,
    /// Palette source (`theme`, `native`, or `custom`).
    #[arg(long = "color-source")]
    pub color_source: Option<String>,
    /// Custom primary hex color (`#RRGGBB`) when `--color-source custom`.
    #[arg(long = "color-a")]
    pub color_a: Option<String>,
    /// Custom secondary hex color (`#RRGGBB`) when `--color-source custom`.
    #[arg(long = "color-b")]
    pub color_b: Option<String>,
    /// Animation mode (`static` Zero-Idle default, or `ambient` opt-in).
    #[arg(long)]
    pub motion: Option<String>,
    /// Deterministic procedural seed (`0..=65535`).
    #[arg(long)]
    pub seed: Option<u16>,
    /// Custom user shader id under `$XDG_CONFIG_HOME/aether/bar-effects/<id>.frag.qsb`.
    #[arg(long = "custom-shader")]
    pub custom_shader: Option<String>,
}

impl BarSurfaceArgs {
    #[must_use]
    pub fn has_any(&self) -> bool {
        self.surface_mode.is_some()
            || self.effect.is_some()
            || self.intensity.is_some()
            || self.scrim.is_some()
            || self.glow.is_some()
            || self.color_source.is_some()
            || self.color_a.is_some()
            || self.color_b.is_some()
            || self.motion.is_some()
            || self.seed.is_some()
            || self.custom_shader.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BarMaterialModeArg {
    Theme,
    Clean,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BarStyleArg {
    Islands,
    Full,
    Minimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BarPositionArg {
    Top,
    Left,
    Right,
}

#[derive(Debug, Subcommand)]
pub enum SettingsCommand {
    /// Toggle visibility of `AetherSettingsHub.qml` via `aetherd`.
    Toggle,
}

#[derive(Debug, Subcommand)]
pub enum KeyboardCommand {
    /// Apply a validated XKB keyboard layout (e.g. `latam`, `es`, `us`).
    Set { layout: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DndArg {
    On,
    Off,
}

#[derive(Debug, Subcommand)]
pub enum InspectCommand {
    TopProcs {
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=5))]
        limit: u8,
        #[arg(long)]
        json: bool,
    },
    DevPorts {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum VpnBackendArg {
    Nm,
    Tailscale,
}

#[derive(Debug, Subcommand)]
pub enum VpnCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    Up {
        target: String,
        #[arg(long, value_enum, default_value_t = VpnBackendArg::Nm)]
        backend: VpnBackendArg,
        #[arg(long)]
        json: bool,
    },
    Down {
        target: String,
        #[arg(long, value_enum, default_value_t = VpnBackendArg::Nm)]
        backend: VpnBackendArg,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ApiCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    GenerateToken {
        #[arg(long)]
        save: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum PluginCommand {
    List {
        #[arg(long)]
        json: bool,
    },
    Validate {
        dir: PathBuf,
        #[arg(long)]
        json: bool,
    },
    Inspect {
        id: String,
        #[arg(long)]
        json: bool,
    },
    Smoke {
        dir: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum NotesCommand {
    List {
        #[arg(long)]
        json: bool,
    },
    Toggle {
        line: usize,
        #[arg(long)]
        json: bool,
    },
    Add {
        text: String,
        #[arg(long)]
        json: bool,
    },
    Link {
        path: String,
        #[arg(long)]
        json: bool,
    },
    Unlink {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum WidgetCommand {
    /// Register or update an external widget rendered natively by Quickshell.
    Register {
        id: String,
        label: String,
        #[arg(long)]
        tooltip: Option<String>,
        #[arg(long)]
        accent: Option<String>,
    },
    /// Remove a registered external widget.
    Remove { id: String },
}

#[derive(Debug, Subcommand)]
pub enum ThemeCommand {
    /// Apply a theme by validated `ThemeId`.
    Apply { theme_id: String },
    Remove {
        theme_id: String,
        #[arg(long)]
        json: bool,
    },
    Prune {
        #[arg(long)]
        max_total_mib: Option<u64>,
        #[arg(long, default_value_t = 0)]
        keep_recent: u32,
        #[arg(long)]
        older_than_days: Option<u32>,
        #[arg(long)]
        no_keep_favorites: bool,
        #[arg(long)]
        include_cache: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        json: bool,
    },
    Quality {
        #[command(subcommand)]
        action: crate::store_cli::ThemeQualityCommand,
    },
    Glass {
        #[command(subcommand)]
        action: crate::store_cli::ThemeGlassCommand,
    },
    /// Scaffold a new declarative theme v2 directory.
    New {
        theme_id: String,
        #[arg(long, default_value = "themes")]
        output: PathBuf,
    },
    /// Compile shaders and dual cursors, enforce quotas, and export `.aether.tar.zst` + `.sha256` (+ optional `.sig`).
    Build {
        theme_dir: PathBuf,
        #[arg(long)]
        output: Option<PathBuf>,
        /// Optional path to an Ed25519 private key seed file for detached `.sig` signing.
        #[arg(long)]
        sign_key: Option<PathBuf>,
    },
    /// Verify Ed25519 signature (fail-closed), SHA-256, and anti Zip-Slip/Zip-Bomb quotas before installing a theme archive.
    Install {
        source: String,
        #[arg(long)]
        sha256: String,
        #[arg(long, default_value = "themes")]
        target_dir: PathBuf,
        #[arg(long)]
        confirm_install: bool,
        /// Optional path to detached `.sig` file (defaults to `<source>.sig`).
        #[arg(long)]
        signature: Option<PathBuf>,
        /// Optional trusted Ed25519 public key (hex or base64).
        #[arg(long)]
        pubkey: Option<String>,
        /// Optional path to trusted Ed25519 public key file.
        #[arg(long)]
        pubkey_file: Option<PathBuf>,
        /// Explicit opt-in for local development without Ed25519 signature verification.
        #[arg(long)]
        allow_unsigned: bool,
    },
    /// Generate an Ed25519 signing keypair (`0600` private seed + public key file).
    Keygen {
        /// Output path for the `0600` Ed25519 private seed (never commit to Git).
        #[arg(long)]
        secret_out: PathBuf,
        /// Output path for the Ed25519 public key (hex).
        #[arg(long)]
        public_out: PathBuf,
    },
    /// Sign a `registry.json` or `.aether.tar.zst` artifact with an Ed25519 private seed.
    Sign {
        /// File to sign (`registry.json` or `*.aether.tar.zst`).
        file: PathBuf,
        /// Path to the Ed25519 private key seed file (or set `AETHER_SIGNING_KEY`).
        #[arg(long)]
        key: Option<PathBuf>,
        /// Optional output path for the detached `.sig` file (defaults to `<file>.sig`).
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Verify an Ed25519 detached signature over `registry.json` or a `.aether.tar.zst` bundle.
    Verify {
        /// File to verify (`registry.json` or `*.aether.tar.zst`).
        file: PathBuf,
        /// Optional path to detached `.sig` file (defaults to `<file>.sig`).
        #[arg(long)]
        signature: Option<PathBuf>,
        /// Optional trusted Ed25519 public key (hex or base64).
        #[arg(long)]
        pubkey: Option<String>,
        /// Optional path to trusted Ed25519 public key file.
        #[arg(long)]
        pubkey_file: Option<PathBuf>,
        /// Optional expected SHA-256 hex digest when verifying `.aether.tar.zst` (defaults to `<file>.sha256`).
        #[arg(long)]
        sha256: Option<String>,
    },
    /// Audit a theme directory (Schema v2, <=50 MiB, <=50 files, 0 symlinks, APCA contrast, shaders).
    Audit { theme_dir: PathBuf },
    Dedup {
        theme_dir: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    Update {
        theme_dir: PathBuf,
        #[arg(long)]
        from: PathBuf,
        #[arg(long)]
        index: Option<PathBuf>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        json: bool,
    },
    /// Download and verify a remote `.aether.tar.zst` bundle using parallel resumable HTTP Range chunks, BLAKE3, and Ed25519.
    Fetch {
        /// Remote `http://` or `https://` URL to a `.aether.tar.zst` bundle.
        url: String,
        /// Destination file path for the verified archive.
        #[arg(long)]
        out: PathBuf,
        /// Optional theme ID for quota resolution (defaults to standard 50 MiB, or 64 MiB for `prog-prism`).
        #[arg(long)]
        theme_id: Option<String>,
        /// Optional expected BLAKE3 hex digest.
        #[arg(long)]
        blake3: Option<String>,
        /// Optional expected SHA-256 hex digest.
        #[arg(long)]
        sha256: Option<String>,
        /// Optional URL for detached `.sig` signature (defaults to `<url>.sig`).
        #[arg(long)]
        signature_url: Option<String>,
        /// Optional local path to detached `.sig` signature file.
        #[arg(long)]
        signature: Option<PathBuf>,
        /// Optional trusted Ed25519 public key (hex or base64).
        #[arg(long)]
        pubkey: Option<String>,
        /// Optional path to trusted Ed25519 public key file.
        #[arg(long)]
        pubkey_file: Option<PathBuf>,
        /// Explicit opt-in for local development without Ed25519 signature verification.
        #[arg(long)]
        allow_unsigned: bool,
        /// Parallel chunk concurrency (`1..=8`, default `4`).
        #[arg(long, default_value_t = 4)]
        concurrency: usize,
        /// Chunk size in KiB (`>= 4`, default `2048`).
        #[arg(long, default_value_t = 2048)]
        chunk_size_kib: u64,
        /// Optional target themes directory to install immediately after verification.
        #[arg(long)]
        install_dir: Option<PathBuf>,
    },
    /// Interactive TUI and scriptable selective installer for the 50-theme catalog with packs and live disk estimation.
    Select {
        /// Path to `registry.json` (defaults to `themes/registry.json`).
        #[arg(long, default_value = "themes/registry.json")]
        registry: PathBuf,
        /// Target themes directory (defaults to `themes`).
        #[arg(long, default_value = "themes")]
        target_dir: PathBuf,
        /// Curated pack ID (`essentials`, `dark-editorial`, `light-paper`, `pixel-art`, `cyber-synth`, `all-50`).
        #[arg(long)]
        pack: Option<String>,
        /// Comma-separated or repeatable theme IDs to select non-interactively.
        #[arg(long = "themes")]
        themes: Vec<String>,
        /// List available curated packs with theme counts and disk estimates.
        #[arg(long)]
        list_packs: bool,
        /// Output pack list or selection plan as JSON.
        #[arg(long)]
        json: bool,
        /// Preview selection and live disk footprint without downloading or installing.
        #[arg(long)]
        dry_run: bool,
        /// Optional trusted Ed25519 public key (hex or base64).
        #[arg(long)]
        pubkey: Option<String>,
        /// Optional path to trusted Ed25519 public key file.
        #[arg(long)]
        pubkey_file: Option<PathBuf>,
        /// Explicit opt-in for local development without Ed25519 signature verification.
        #[arg(long)]
        allow_unsigned: bool,
        /// Parallel chunk concurrency (`1..=8`, default `4`).
        #[arg(long, default_value_t = 4)]
        concurrency: usize,
        /// Chunk size in KiB (`>= 4`, default `2048`).
        #[arg(long, default_value_t = 2048)]
        chunk_size_kib: u64,
    },
    /// Generate a complete validated Schema v2 theme from any image (< 100 ms OKLCH/APCA + Material 3).
    Chameleon {
        /// Source image path (`PNG`, `JPEG`, `WebP`, or `GIF`).
        image: PathBuf,
        /// Optional explicit theme ID (defaults to `chameleon-<image-stem>`).
        #[arg(long)]
        id: Option<String>,
        /// Optional human-readable theme name.
        #[arg(long)]
        name: Option<String>,
        /// Target polarity (`auto`, `dark`, or `light`).
        #[arg(long, value_enum, default_value_t = ChameleonModeArg::Auto)]
        mode: ChameleonModeArg,
        /// OKLCH palette harmony rule.
        #[arg(long, value_enum, default_value_t = ChameleonHarmonyArg::Analogous)]
        harmony: ChameleonHarmonyArg,
        /// Output themes root directory (defaults to `themes`).
        #[arg(long, default_value = "themes")]
        output: PathBuf,
        /// Derive and display the palette without writing files.
        #[arg(long)]
        dry_run: bool,
        /// Immediately apply the generated theme through `aetherd`.
        #[arg(long)]
        apply: bool,
        /// Emit structured JSON output.
        #[arg(long)]
        json: bool,
    },
    FromWallpaper {
        image: PathBuf,
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_enum, default_value_t = ChameleonModeArg::Auto)]
        mode: ChameleonModeArg,
        #[arg(long, value_enum, default_value_t = ThemeVariantArg::Balanced)]
        variant: ThemeVariantArg,
        #[arg(long)]
        mascot: Option<String>,
        #[arg(long, value_enum)]
        panel_transition: Option<PanelTransitionArg>,
        #[arg(long, value_enum)]
        surface_grain: Option<SurfaceGrainArg>,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        json: bool,
    },
    Pack {
        theme_dir: PathBuf,
        #[arg(long, default_value = ".")]
        out: PathBuf,
        #[arg(long)]
        audit_only: bool,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ThemeVariantArg {
    Balanced,
    Vibrant,
    Soft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PanelTransitionArg {
    Auto,
    None,
    PixelDissolve,
    InkWipe,
    OrigamiFold,
    HoloScan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SurfaceGrainArg {
    Auto,
    None,
    BayerDither,
    PaperFiber,
    FilmSubtle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ChameleonModeArg {
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ChameleonHarmonyArg {
    Monochrome,
    Analogous,
    Complementary,
    Triadic,
}

#[derive(Debug, Subcommand)]
pub enum WallpaperCommand {
    /// Set a wallpaper relative path for a specific Wayland monitor.
    Set { monitor: String, path: String },
    /// Rotate instantly to the next wallpaper variant of the active theme.
    Next {
        /// Optional monitor name (defaults to the primary/active monitor).
        #[arg(long)]
        monitor: Option<String>,
    },
    /// Select wallpaper transition shader (`auto`, `crossfade_organic`, `radial_mist`, `prismatic_wipe`, `glacial_fracture`, `pixel_dissolve`, `eclipse_iris`).
    Transition { mode: String },
}

#[derive(Debug, Subcommand)]
pub enum OsdCommand {
    /// Adjust audio sink volume (`+5%`, `-5%`, `50%`, or `toggle`).
    Volume { value: String },
    /// Adjust display backlight brightness (`+5%`, `-5%`, or `50%`).
    Brightness { value: String },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum BenchReportArg {
    Json,
    Markdown,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum WelcomeModeArg {
    Full,
    Delta,
}

#[derive(Debug, Subcommand)]
pub enum WelcomeCommand {
    Open {
        #[arg(long, value_enum)]
        mode: Option<WelcomeModeArg>,
    },
    Close,
    Complete,
    Reset {
        #[arg(long, default_value_t = 0)]
        version: u32,
    },
    Status,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ToggleStateArg {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum GamingVrrArg {
    Off,
    On,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum GamingProfileArg {
    PowerSaver,
    Balanced,
    Performance,
}

#[derive(Debug, Subcommand)]
pub enum GamingCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long)]
        json: bool,
    },
    Set {
        app_id: String,
        #[arg(long, default_value = "")]
        label: String,
        #[arg(long, value_enum)]
        vrr: Option<GamingVrrArg>,
        #[arg(long)]
        tearing: bool,
        #[arg(long, value_enum)]
        profile: Option<GamingProfileArg>,
        #[arg(long)]
        kbd_lock: bool,
        #[arg(long)]
        json: bool,
    },
    Remove {
        app_id: String,
        #[arg(long)]
        json: bool,
    },
    KbdLock {
        #[arg(value_enum)]
        state: ToggleStateArg,
        #[arg(long)]
        json: bool,
    },
    HdrVrr {
        monitor: String,
        #[arg(long, value_enum)]
        hdr: Option<ToggleStateArg>,
        #[arg(long, value_enum)]
        vrr: Option<GamingVrrArg>,
        #[arg(long)]
        app_id: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum MonitorPresentModeArg {
    Extend,
    Mirror,
}

#[derive(Debug, Subcommand)]
pub enum MonitorProfilesCommand {
    List {
        #[arg(long)]
        json: bool,
    },
    Save {
        label: String,
        #[arg(long, value_enum)]
        mode: Option<MonitorPresentModeArg>,
        #[arg(long)]
        json: bool,
    },
    Remove {
        topology_key: String,
        #[arg(long)]
        json: bool,
    },
    Apply {
        topology_key: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum MonitorCommand {
    Profiles {
        #[command(subcommand)]
        action: MonitorProfilesCommand,
    },
    Present {
        #[arg(value_enum)]
        mode: MonitorPresentModeArg,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum StreamerCommand {
    On {
        #[arg(long)]
        json: bool,
    },
    Off {
        #[arg(long)]
        json: bool,
    },
    Toggle {
        #[arg(long)]
        json: bool,
    },
    Status {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum FetchProtocolArg {
    #[default]
    Auto,
    KittyAnim,
    KittyStatic,
    Sixel,
    Halfblock,
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum FetchShellArg {
    #[default]
    Auto,
    Zsh,
    Bash,
    Fish,
    All,
}

#[derive(Debug, Subcommand)]
pub enum FetchSubcommand {
    Hook {
        #[command(subcommand)]
        action: FetchHookCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum FetchHookCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    Install {
        #[arg(long, value_enum, default_value_t = FetchShellArg::Auto)]
        shell: FetchShellArg,
    },
    Uninstall {
        #[arg(long, value_enum, default_value_t = FetchShellArg::Auto)]
        shell: FetchShellArg,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn parses_inspect_and_top_procs_cli_args() -> Result<(), clap::Error> {
        let bare = Cli::try_parse_from(["aetherctl", "inspect"])?;
        assert!(matches!(bare.command, Command::Inspect { action: None }));

        let top = Cli::try_parse_from([
            "aetherctl",
            "inspect",
            "top-procs",
            "--limit",
            "5",
            "--json",
        ])?;
        assert!(matches!(
            top.command,
            Command::Inspect {
                action: Some(InspectCommand::TopProcs {
                    limit: 5,
                    json: true,
                }),
            }
        ));

        let out_of_range =
            Cli::try_parse_from(["aetherctl", "inspect", "top-procs", "--limit", "9"]);
        assert!(out_of_range.is_err());

        let dev_ports = Cli::try_parse_from(["aetherctl", "inspect", "dev-ports", "--json"])?;
        assert!(matches!(
            dev_ports.command,
            Command::Inspect {
                action: Some(InspectCommand::DevPorts { json: true }),
            }
        ));

        let vpn_status = Cli::try_parse_from(["aetherctl", "vpn", "status", "--json"])?;
        assert!(matches!(
            vpn_status.command,
            Command::Vpn {
                action: VpnCommand::Status { json: true },
            }
        ));

        let vpn_up = Cli::try_parse_from(["aetherctl", "vpn", "up", "wg0"])?;
        assert!(matches!(
            vpn_up.command,
            Command::Vpn {
                action: VpnCommand::Up { ref target, .. },
            } if target == "wg0"
        ));

        let vpn_down = Cli::try_parse_from([
            "aetherctl",
            "vpn",
            "down",
            "tailscale",
            "--backend",
            "tailscale",
        ])?;
        assert!(matches!(
            vpn_down.command,
            Command::Vpn {
                action: VpnCommand::Down {
                    backend: VpnBackendArg::Tailscale,
                    ..
                },
            }
        ));
        Ok(())
    }

    #[test]
    fn parses_notes_cli_args() -> Result<(), clap::Error> {
        let n_list = Cli::try_parse_from(["aetherctl", "notes", "list", "--json"])?;
        assert!(matches!(
            n_list.command,
            Command::Notes {
                action: NotesCommand::List { json: true },
            }
        ));
        let n_toggle = Cli::try_parse_from(["aetherctl", "notes", "toggle", "2"])?;
        assert!(matches!(
            n_toggle.command,
            Command::Notes {
                action: NotesCommand::Toggle {
                    line: 2,
                    json: false,
                },
            }
        ));
        let n_add = Cli::try_parse_from(["aetherctl", "notes", "add", "Buy milk"])?;
        assert!(matches!(
            n_add.command,
            Command::Notes {
                action: NotesCommand::Add { ref text, .. },
            } if text == "Buy milk"
        ));
        let n_link = Cli::try_parse_from(["aetherctl", "notes", "link", "notes.md"])?;
        assert!(matches!(
            n_link.command,
            Command::Notes {
                action: NotesCommand::Link { ref path, .. },
            } if path == "notes.md"
        ));
        let n_unlink = Cli::try_parse_from(["aetherctl", "notes", "unlink"])?;
        assert!(matches!(
            n_unlink.command,
            Command::Notes {
                action: NotesCommand::Unlink { json: false },
            }
        ));
        Ok(())
    }
}

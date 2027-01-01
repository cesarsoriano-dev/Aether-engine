#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use aether_core::{
    AudioGateDirective, AudioGateInput, AudioReactivityGate, AudioReactivityState,
    DEFAULT_SILENCE_GRACE_MS, compute_normalized_energy, load_theme_registry, resolve_atmosphere,
    resolve_panel_transition,
};
use aether_protocol::{ClockSilhouetteStyle, MotionLanguage, RenderingStyle, ThemeMode};

const GRAIN_TEXTURE_BUDGET_BYTES: u64 = 12 * 1024;

#[test]
fn all_53_official_themes_resolve_valid_zero_idle_aesthetics()
-> Result<(), Box<dyn std::error::Error>> {
    let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/registry.json");
    let registry = load_theme_registry(&registry_path)?;
    assert_eq!(registry.themes.len(), 53);

    for entry in &registry.themes {
        let mode = if entry.mode.eq_ignore_ascii_case("light") {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        let bundle = resolve_atmosphere(
            &entry.id,
            RenderingStyle::Standard,
            mode,
            MotionLanguage::CinematicSpring,
            false,
        );
        assert!(
            bundle.panel_transition.is_some(),
            "missing transition for {}",
            entry.id
        );
        assert!(
            (0.0..=0.06).contains(&bundle.surface_grain_opacity),
            "grain opacity out of bounds for {}",
            entry.id
        );
        assert_ne!(
            bundle.clock_silhouette,
            ClockSilhouetteStyle::Auto,
            "unresolved clock silhouette for {}",
            entry.id
        );
    }
    Ok(())
}

#[test]
fn eco_mode_and_crisp_instant_editions_bypass_panel_transitions()
-> Result<(), Box<dyn std::error::Error>> {
    let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/registry.json");
    let registry = load_theme_registry(&registry_path)?;

    for entry in &registry.themes {
        assert_eq!(
            resolve_panel_transition(
                None,
                &entry.id,
                RenderingStyle::Standard,
                MotionLanguage::CinematicSpring,
                true,
            ),
            None
        );
        assert_eq!(
            resolve_panel_transition(
                None,
                &entry.id,
                RenderingStyle::Standard,
                MotionLanguage::CrispInstant,
                false,
            ),
            None
        );
    }
    Ok(())
}

#[test]
fn panel_shaders_and_surface_grain_assets_stay_within_budget()
-> Result<(), Box<dyn std::error::Error>> {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shaders = [
        "shell/shaders/panel_pixel_dissolve.frag.qsb",
        "shell/shaders/panel_ink_wipe.frag.qsb",
        "shell/shaders/panel_origami_fold.frag.qsb",
        "shell/shaders/panel_holo_scan.frag.qsb",
    ];
    for rel in shaders {
        let meta = fs::metadata(repo_root.join(rel))?;
        assert!(meta.len() > 0, "empty shader binary: {rel}");
    }

    let textures = [
        "shell/assets/textures/grain_bayer_dither.png",
        "shell/assets/textures/grain_paper_fiber.png",
        "shell/assets/textures/grain_film_subtle.png",
    ];
    let mut total_bytes: u64 = 0;
    for rel in textures {
        let path = repo_root.join(rel);
        let bytes = fs::read(&path)?;
        assert!(bytes.len() >= 26, "truncated PNG texture: {rel}");
        assert_eq!(&bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        assert_eq!((width, height), (64, 64), "unexpected dimensions: {rel}");
        total_bytes = total_bytes.saturating_add(bytes.len() as u64);
    }
    assert!(
        total_bytes < GRAIN_TEXTURE_BUDGET_BYTES,
        "grain textures exceeded 12 KiB budget: {total_bytes} bytes"
    );
    Ok(())
}

#[test]
fn audio_gate_tears_down_with_zero_frame_and_suppresses_duplicates() {
    let mut gate = AudioReactivityGate::default();
    let playing = AudioGateInput {
        mpris_playing: true,
        ..AudioGateInput::default()
    };

    assert_eq!(gate.on_inputs(playing), AudioGateDirective::SpawnOrKeep);
    assert_eq!(
        gate.on_inputs(AudioGateInput::default()),
        AudioGateDirective::ScheduleGrace {
            delay_ms: DEFAULT_SILENCE_GRACE_MS
        }
    );
    assert_eq!(
        gate.on_grace_elapsed(),
        AudioGateDirective::TeardownImmediate {
            emit_zero_frame: true
        }
    );
    assert_eq!(gate.state(), AudioReactivityState::Silent);
    assert!(gate.should_emit_frame(true));
    assert!(!gate.should_emit_frame(true));

    assert_eq!(gate.on_inputs(playing), AudioGateDirective::SpawnOrKeep);
    assert_eq!(
        gate.on_inputs(AudioGateInput {
            mpris_playing: true,
            eco_mode: true,
            ..AudioGateInput::default()
        }),
        AudioGateDirective::TeardownImmediate {
            emit_zero_frame: true
        }
    );

    assert_eq!(
        gate.on_inputs(AudioGateInput {
            zen_focus_active: true,
            ..AudioGateInput::default()
        }),
        AudioGateDirective::SpawnOrKeep
    );
    assert_eq!(
        gate.on_inputs(AudioGateInput {
            zen_focus_active: true,
            game_mode: true,
            ..AudioGateInput::default()
        }),
        AudioGateDirective::TeardownImmediate {
            emit_zero_frame: true
        }
    );
    assert!(
        (compute_normalized_energy(&[-0.5, 0.4, 1.8, f32::NAN]) - (0.4 + 1.0) / 3.0).abs() < 0.001
    );
}

#[test]
fn qml_aesthetics_components_contain_no_idle_burn_primitives()
-> Result<(), Box<dyn std::error::Error>> {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = [
        "shell/components/AetherPanelTransition.qml",
        "shell/components/AetherGlassCard.qml",
        "shell/components/AetherClockSilhouette.qml",
        "shell/components/AetherSearchField.qml",
        "shell/components/FocusTimerDesktopWidget.qml",
        "shell/components/Bar.qml",
    ];
    for rel in files {
        let content = fs::read_to_string(repo_root.join(rel))?;
        assert!(
            !content.contains("FrameAnimation"),
            "FrameAnimation forbidden in {rel}"
        );
        assert!(
            !content.contains("Animation.Infinite"),
            "Animation.Infinite forbidden in {rel}"
        );
    }
    Ok(())
}

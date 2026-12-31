use aether_protocol::{CursorSize, ThemeId};
use serde::{Deserialize, Serialize};

pub const DEFAULT_FALLBACK_CURSOR_THEME: &str = "Adwaita";
pub const MAX_CURSOR_THEME_TOKEN_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BootDisplayBackend {
    Wayland,
    X11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BootCompositorKind {
    Hyprland,
    Sway,
    Niri,
    X11,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootHydrationInput {
    pub active_theme: ThemeId,
    pub cursor_theme: String,
    pub cursor_size: CursorSize,
    pub display_backend: BootDisplayBackend,
    pub compositor: BootCompositorKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootEnvAssignment {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BootCursorAction {
    HyprlandSetCursor { theme: String, size: u32 },
    SwaySeatCursor { theme: String, size: u32 },
    NiriCursorConfig { theme: String, size: u32 },
    X11SetRootCursor { theme: String, size: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootHydrationPlan {
    pub active_theme: ThemeId,
    pub cursor_theme: String,
    pub cursor_size: CursorSize,
    pub env_vars: Vec<BootEnvAssignment>,
    pub index_theme_content: String,
    pub cursor_actions: Vec<BootCursorAction>,
}

#[must_use]
pub fn is_valid_cursor_theme_token(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > MAX_CURSOR_THEME_TOKEN_LEN {
        return false;
    }
    if raw.starts_with('.') || raw.contains("..") {
        return false;
    }
    raw.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[must_use]
pub fn sanitize_cursor_theme_token(raw: &str) -> String {
    if is_valid_cursor_theme_token(raw) {
        raw.to_owned()
    } else {
        DEFAULT_FALLBACK_CURSOR_THEME.to_owned()
    }
}

#[must_use]
pub fn format_default_index_theme(cursor_theme: &str) -> String {
    let safe_theme = sanitize_cursor_theme_token(cursor_theme);
    format!("[Icon Theme]\nInherits={safe_theme}\n")
}

#[must_use]
pub fn build_boot_env_vars(cursor_theme: &str, cursor_size: CursorSize) -> Vec<BootEnvAssignment> {
    let safe_theme = sanitize_cursor_theme_token(cursor_theme);
    let size_text = cursor_size.value().to_string();
    vec![
        BootEnvAssignment {
            key: "HYPRCURSOR_THEME".to_owned(),
            value: safe_theme.clone(),
        },
        BootEnvAssignment {
            key: "HYPRCURSOR_SIZE".to_owned(),
            value: size_text.clone(),
        },
        BootEnvAssignment {
            key: "XCURSOR_THEME".to_owned(),
            value: safe_theme,
        },
        BootEnvAssignment {
            key: "XCURSOR_SIZE".to_owned(),
            value: size_text,
        },
    ]
}

#[must_use]
pub fn build_boot_cursor_actions(
    display_backend: BootDisplayBackend,
    compositor: BootCompositorKind,
    cursor_theme: &str,
    cursor_size: CursorSize,
) -> Vec<BootCursorAction> {
    let safe_theme = sanitize_cursor_theme_token(cursor_theme);
    let size = cursor_size.value();
    if matches!(display_backend, BootDisplayBackend::X11)
        || matches!(compositor, BootCompositorKind::X11)
    {
        return vec![BootCursorAction::X11SetRootCursor {
            theme: safe_theme,
            size,
        }];
    }
    match compositor {
        BootCompositorKind::Hyprland => vec![BootCursorAction::HyprlandSetCursor {
            theme: safe_theme,
            size,
        }],
        BootCompositorKind::Sway => vec![BootCursorAction::SwaySeatCursor {
            theme: safe_theme,
            size,
        }],
        BootCompositorKind::Niri => vec![BootCursorAction::NiriCursorConfig {
            theme: safe_theme,
            size,
        }],
        BootCompositorKind::X11 | BootCompositorKind::Other => Vec::new(),
    }
}

#[must_use]
pub fn plan_boot_hydration(input: &BootHydrationInput) -> BootHydrationPlan {
    let cursor_theme = sanitize_cursor_theme_token(&input.cursor_theme);
    let env_vars = build_boot_env_vars(&cursor_theme, input.cursor_size);
    let index_theme_content = format_default_index_theme(&cursor_theme);
    let cursor_actions = build_boot_cursor_actions(
        input.display_backend,
        input.compositor,
        &cursor_theme,
        input.cursor_size,
    );
    BootHydrationPlan {
        active_theme: input.active_theme.clone(),
        cursor_theme,
        cursor_size: input.cursor_size,
        env_vars,
        index_theme_content,
        cursor_actions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_theme_id() -> Result<ThemeId, Box<dyn std::error::Error>> {
        Ok(ThemeId::new("ukiyo-ink")?)
    }

    #[test]
    fn generates_hyprland_wayland_boot_hydration_plan() -> Result<(), Box<dyn std::error::Error>> {
        let size = CursorSize::new(32)?;
        let input = BootHydrationInput {
            active_theme: sample_theme_id()?,
            cursor_theme: "Aether_Ink-2.0".to_owned(),
            cursor_size: size,
            display_backend: BootDisplayBackend::Wayland,
            compositor: BootCompositorKind::Hyprland,
        };
        let plan = plan_boot_hydration(&input);
        assert_eq!(plan.active_theme.as_str(), "ukiyo-ink");
        assert_eq!(plan.cursor_theme, "Aether_Ink-2.0");
        assert_eq!(plan.cursor_size.value(), 32);
        assert_eq!(
            plan.env_vars,
            vec![
                BootEnvAssignment {
                    key: "HYPRCURSOR_THEME".to_owned(),
                    value: "Aether_Ink-2.0".to_owned(),
                },
                BootEnvAssignment {
                    key: "HYPRCURSOR_SIZE".to_owned(),
                    value: "32".to_owned(),
                },
                BootEnvAssignment {
                    key: "XCURSOR_THEME".to_owned(),
                    value: "Aether_Ink-2.0".to_owned(),
                },
                BootEnvAssignment {
                    key: "XCURSOR_SIZE".to_owned(),
                    value: "32".to_owned(),
                },
            ]
        );
        assert_eq!(
            plan.cursor_actions,
            vec![BootCursorAction::HyprlandSetCursor {
                theme: "Aether_Ink-2.0".to_owned(),
                size: 32,
            }]
        );
        Ok(())
    }

    #[test]
    fn generates_x11_boot_hydration_plan_and_overrides_wayland_compositor()
    -> Result<(), Box<dyn std::error::Error>> {
        let size = CursorSize::new(24)?;
        let input = BootHydrationInput {
            active_theme: sample_theme_id()?,
            cursor_theme: "Bibata-Modern-Ice".to_owned(),
            cursor_size: size,
            display_backend: BootDisplayBackend::X11,
            compositor: BootCompositorKind::X11,
        };
        let plan = plan_boot_hydration(&input);
        assert_eq!(
            plan.cursor_actions,
            vec![BootCursorAction::X11SetRootCursor {
                theme: "Bibata-Modern-Ice".to_owned(),
                size: 24,
            }]
        );

        let sway_plan = plan_boot_hydration(&BootHydrationInput {
            display_backend: BootDisplayBackend::Wayland,
            compositor: BootCompositorKind::Sway,
            ..input.clone()
        });
        assert_eq!(
            sway_plan.cursor_actions,
            vec![BootCursorAction::SwaySeatCursor {
                theme: "Bibata-Modern-Ice".to_owned(),
                size: 24,
            }]
        );

        let niri_plan = plan_boot_hydration(&BootHydrationInput {
            display_backend: BootDisplayBackend::Wayland,
            compositor: BootCompositorKind::Niri,
            ..input
        });
        assert_eq!(
            niri_plan.cursor_actions,
            vec![BootCursorAction::NiriCursorConfig {
                theme: "Bibata-Modern-Ice".to_owned(),
                size: 24,
            }]
        );
        Ok(())
    }

    #[test]
    fn formats_default_index_theme_deterministically() {
        assert_eq!(
            format_default_index_theme("Aether-Obsidian"),
            "[Icon Theme]\nInherits=Aether-Obsidian\n"
        );
        assert_eq!(
            format_default_index_theme("../bad;cursor"),
            "[Icon Theme]\nInherits=Adwaita\n"
        );
    }

    #[test]
    fn sanitizes_invalid_cursor_theme_tokens_to_adwaita() -> Result<(), Box<dyn std::error::Error>>
    {
        let oversized = "a".repeat(MAX_CURSOR_THEME_TOKEN_LEN + 1);
        let invalid_cases = [
            "",
            "   ",
            "My Cursor",
            "../evil",
            "foo/bar",
            "foo\\bar",
            "cursor;rm -rf /",
            "cursor$(id)",
            "cursor`whoami`",
            ".hidden",
            "bad..name",
            "cursor\nnewline",
            oversized.as_str(),
        ];
        for raw in invalid_cases {
            assert_eq!(sanitize_cursor_theme_token(raw), "Adwaita", "raw={raw:?}");
            let plan = plan_boot_hydration(&BootHydrationInput {
                active_theme: sample_theme_id()?,
                cursor_theme: raw.to_owned(),
                cursor_size: CursorSize::new(24)?,
                display_backend: BootDisplayBackend::Wayland,
                compositor: BootCompositorKind::Hyprland,
            });
            assert_eq!(plan.cursor_theme, "Adwaita");
            assert!(plan.env_vars.iter().all(|kv| {
                !kv.key.ends_with("THEME") || kv.value == DEFAULT_FALLBACK_CURSOR_THEME
            }));
        }
        Ok(())
    }
}

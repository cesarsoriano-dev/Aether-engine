use std::path::PathBuf;

use aether_protocol::ThemeMode;

use crate::color::{ApcaContrast, RgbColor};
use crate::error::CoreError;
use crate::shell_hook::ManagedShell;
use crate::storage::{XdgPaths, write_atomic};
use crate::templates::TemplateContext;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromptStyleFamily {
    RoundedPills,
    PowerlineSharp,
    SteppedBlocks,
    MinimalLine,
    ChromaBadge,
}

impl PromptStyleFamily {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RoundedPills => "rounded_pills",
            Self::PowerlineSharp => "powerline_sharp",
            Self::SteppedBlocks => "stepped_blocks",
            Self::MinimalLine => "minimal_line",
            Self::ChromaBadge => "chroma_badge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePromptProfile {
    pub theme_id: &'static str,
    pub icon: &'static str,
    pub short_name: &'static str,
    pub style: PromptStyleFamily,
}

const DEFAULT_PROMPT_ICON: &str = "\u{f0493}";

pub const CURATED_PROMPT_PROFILES: &[ThemePromptProfile] = &[
    ThemePromptProfile {
        theme_id: "abyssal-dive",
        icon: "\u{f13d}",
        short_name: "abyssal",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "acid-mandala",
        icon: "\u{f0493}",
        short_name: "mandala",
        style: PromptStyleFamily::ChromaBadge,
    },
    ThemePromptProfile {
        theme_id: "analog-dread",
        icon: "\u{f008}",
        short_name: "analog",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "aquascape",
        icon: "\u{f023a}",
        short_name: "aqua",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "bauhaus-swiss",
        icon: "\u{f1b2}",
        short_name: "bauhaus",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "biolum-mycelium",
        icon: "\u{f07df}",
        short_name: "mycelium",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "bismuth-paradox",
        icon: "\u{f1b3}",
        short_name: "bismuth",
        style: PromptStyleFamily::SteppedBlocks,
    },
    ThemePromptProfile {
        theme_id: "blueprint-cad",
        icon: "\u{f14e}",
        short_name: "blueprint",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "chroma-flow",
        icon: "\u{f03d8}",
        short_name: "chroma",
        style: PromptStyleFamily::ChromaBadge,
    },
    ThemePromptProfile {
        theme_id: "chrono-eclipse",
        icon: "\u{f254}",
        short_name: "eclipse",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "clockwork-brass",
        icon: "\u{f013}",
        short_name: "clockwork",
        style: PromptStyleFamily::SteppedBlocks,
    },
    ThemePromptProfile {
        theme_id: "cottage-berry",
        icon: "\u{f024a}",
        short_name: "berry",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "crt-phosphor",
        icon: "\u{f108}",
        short_name: "crt",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "cyber-bit",
        icon: "\u{f2db}",
        short_name: "cyberbit",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "dark-academia",
        icon: "\u{f02d}",
        short_name: "academia",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "deep-cosmos",
        icon: "\u{f135}",
        short_name: "cosmos",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "e-ink-paper",
        icon: "\u{f040}",
        short_name: "e-ink",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "espresso-craft",
        icon: "\u{f0f4}",
        short_name: "espresso",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "event-horizon",
        icon: "\u{f06e}",
        short_name: "horizon",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "evergreen",
        icon: "\u{f1bb}",
        short_name: "evergreen",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "frutiger-aqua",
        icon: "\u{f043}",
        short_name: "frutiger",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "gameboy-sage",
        icon: "\u{f11b}",
        short_name: "gameboy",
        style: PromptStyleFamily::SteppedBlocks,
    },
    ThemePromptProfile {
        theme_id: "glacial",
        icon: "\u{f2dc}",
        short_name: "glacial",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "hellas-polychroma",
        icon: "\u{f19c}",
        short_name: "hellas",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "inti-andes",
        icon: "\u{f040a}",
        short_name: "inti",
        style: PromptStyleFamily::ChromaBadge,
    },
    ThemePromptProfile {
        theme_id: "kernel-dev",
        icon: "\u{f17c}",
        short_name: "kernel",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "kintsugi-lacquer",
        icon: "\u{f0d0}",
        short_name: "kintsugi",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "lavender-mist",
        icon: "\u{f06c}",
        short_name: "lavender",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "lilac-dream",
        icon: "\u{f005}",
        short_name: "lilac",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "matcha-latte",
        icon: "\u{f0176}",
        short_name: "matcha",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "moonlight-pearl",
        icon: "\u{f186}",
        short_name: "pearl",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "noir-artdeco",
        icon: "\u{f219}",
        short_name: "artdeco",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "obsidian-eden",
        icon: "\u{f06c}",
        short_name: "eden",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "paleo-amber",
        icon: "\u{f06d}",
        short_name: "amber",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "peach-cloud",
        icon: "\u{f0c2}",
        short_name: "peach",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "pixel-arcade",
        icon: "\u{f11b}",
        short_name: "arcade",
        style: PromptStyleFamily::SteppedBlocks,
    },
    ThemePromptProfile {
        theme_id: "pixel-dungeon",
        icon: "\u{f132}",
        short_name: "dungeon",
        style: PromptStyleFamily::SteppedBlocks,
    },
    ThemePromptProfile {
        theme_id: "pixel-lofi",
        icon: "\u{f001}",
        short_name: "lofi",
        style: PromptStyleFamily::SteppedBlocks,
    },
    ThemePromptProfile {
        theme_id: "pixel-valley",
        icon: "\u{f0405}",
        short_name: "valley",
        style: PromptStyleFamily::SteppedBlocks,
    },
    ThemePromptProfile {
        theme_id: "polar-aurora",
        icon: "\u{f0493}",
        short_name: "aurora",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "pop-halftone",
        icon: "\u{f1fc}",
        short_name: "halftone",
        style: PromptStyleFamily::ChromaBadge,
    },
    ThemePromptProfile {
        theme_id: "prog-prism",
        icon: "\u{f219}",
        short_name: "prism",
        style: PromptStyleFamily::ChromaBadge,
    },
    ThemePromptProfile {
        theme_id: "psychedelic-gears",
        icon: "\u{f085}",
        short_name: "gears",
        style: PromptStyleFamily::ChromaBadge,
    },
    ThemePromptProfile {
        theme_id: "sakura-cherry",
        icon: "\u{f024a}",
        short_name: "sakura",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "solarpunk-bloom",
        icon: "\u{f185}",
        short_name: "solarpunk",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "sparta",
        icon: "\u{f132}",
        short_name: "sparta",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "stained-cathedral",
        icon: "\u{f0d35}",
        short_name: "cathedral",
        style: PromptStyleFamily::ChromaBadge,
    },
    ThemePromptProfile {
        theme_id: "strawberry-milk",
        icon: "\u{f1522}",
        short_name: "strawberry",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "sunflower-haven",
        icon: "\u{f0499}",
        short_name: "sunflower",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "synthwave-84",
        icon: "\u{f0e7}",
        short_name: "synth84",
        style: PromptStyleFamily::PowerlineSharp,
    },
    ThemePromptProfile {
        theme_id: "terracotta-dune",
        icon: "\u{f0db5}",
        short_name: "terracotta",
        style: PromptStyleFamily::RoundedPills,
    },
    ThemePromptProfile {
        theme_id: "ukiyo-ink",
        icon: "\u{f059c}",
        short_name: "ukiyo",
        style: PromptStyleFamily::MinimalLine,
    },
    ThemePromptProfile {
        theme_id: "velvet-rose",
        icon: "\u{f004}",
        short_name: "velvet",
        style: PromptStyleFamily::RoundedPills,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPromptProfile {
    pub theme_id: String,
    pub icon: String,
    pub short_name: String,
    pub style: PromptStyleFamily,
}

#[must_use]
pub fn resolve_prompt_profile(theme_id: &str) -> ResolvedPromptProfile {
    if let Some(entry) = CURATED_PROMPT_PROFILES
        .iter()
        .find(|p| p.theme_id == theme_id)
    {
        return ResolvedPromptProfile {
            theme_id: entry.theme_id.to_owned(),
            icon: entry.icon.to_owned(),
            short_name: entry.short_name.to_owned(),
            style: entry.style,
        };
    }
    let short_name = theme_id
        .split('-')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("aether")
        .to_owned();
    ResolvedPromptProfile {
        theme_id: theme_id.to_owned(),
        icon: DEFAULT_PROMPT_ICON.to_owned(),
        short_name,
        style: PromptStyleFamily::RoundedPills,
    }
}

#[must_use]
pub fn generated_starship_config_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().join("starship.toml")
}

#[must_use]
pub fn generated_prompt_fallback_path(xdg: &XdgPaths, shell: ManagedShell) -> PathBuf {
    xdg.state_generated_dir()
        .join(format!("prompt-fallback.{}", shell.as_str()))
}

#[must_use]
pub fn render_starship_prompt_toml(ctx: &TemplateContext) -> String {
    let profile = resolve_prompt_profile(&ctx.theme_id);
    let badge_bg = select_badge_background(ctx);
    let badge_fg = contrast_text_for_bg(&badge_bg);
    let accent_dir = select_readable_accent(&ctx.secondary, &ctx.term_bg, ctx.mode);
    let accent_git = select_readable_accent(&ctx.tertiary, &ctx.term_bg, ctx.mode);
    let accent_ok = select_readable_accent(&ctx.string, &ctx.term_bg, ctx.mode);
    let accent_err = select_readable_accent(&ctx.keyword, &ctx.term_bg, ctx.mode);
    let accent_env = select_readable_accent(&ctx.function, &ctx.term_bg, ctx.mode);
    let pill_bg = ctx.surface_container.as_str();
    let pill_fg = ctx.term_fg.as_str();
    let label = escape_starship_literal(&format!("{} {}", profile.icon, profile.short_name));
    let (format_line, dir_format) = build_starship_layout(profile.style, &label);

    format!(
        "palette = \"aether\"\n\
add_newline = false\n\
format = \"\"\"\n\
{format_line}\"\"\"\n\n\
[palettes.aether]\n\
background = \"{}\"\n\
foreground = \"{pill_fg}\"\n\
pill_bg = \"{pill_bg}\"\n\
badge_bg = \"{badge_bg}\"\n\
badge_fg = \"{badge_fg}\"\n\
dir_accent = \"{accent_dir}\"\n\
git_accent = \"{accent_git}\"\n\
ok_accent = \"{accent_ok}\"\n\
err_accent = \"{accent_err}\"\n\
env_accent = \"{accent_env}\"\n\
comment = \"{}\"\n\n\
[username]\n\
show_always = false\n\
style_user = \"bold comment\"\n\
format = \"[$user]($style)\"\n\n\
[hostname]\n\
ssh_only = true\n\
style = \"bold comment\"\n\
format = \"[@$hostname]($style) \"\n\n\
[directory]\n\
truncation_length = 3\n\
truncation_symbol = \"…/\"\n\
read_only = \" 󰌾\"\n\
format = \"{dir_format}\"\n\n\
[git_branch]\n\
symbol = \"\u{e0a0} \"\n\
style = \"bold git_accent\"\n\
format = \" [$symbol$branch]($style)\"\n\n\
[git_status]\n\
style = \"bold err_accent\"\n\
format = \"([$all_status$ahead_behind]($style)) \"\n\n\
[rust]\n\
symbol = \"󱘗 \"\n\
style = \"bold env_accent\"\n\
format = \"[$symbol$version]($style) \"\n\n\
[python]\n\
symbol = \" \"\n\
style = \"bold env_accent\"\n\
format = \"[$symbol$version]($style) \"\n\n\
[nodejs]\n\
symbol = \" \"\n\
style = \"bold env_accent\"\n\
format = \"[$symbol$version]($style) \"\n\n\
[nix_shell]\n\
symbol = \" \"\n\
style = \"bold env_accent\"\n\
format = \"[$symbol$state]($style) \"\n\n\
[cmd_duration]\n\
min_time = 2000\n\
style = \"bold comment\"\n\
format = \"[⏱ $duration]($style) \"\n\n\
[character]\n\
success_symbol = \"[❯](bold ok_accent)\"\n\
error_symbol = \"[❯](bold err_accent)\"\n",
        ctx.term_bg, ctx.comment
    )
}

fn build_starship_layout(style: PromptStyleFamily, label: &str) -> (String, &'static str) {
    let format_line = match style {
        PromptStyleFamily::RoundedPills => format!(
            "[\u{e0b6}](badge_bg)[ {label} ](bg:badge_bg fg:badge_fg bold)[\u{e0b4}](badge_bg) \
$username$hostname[\u{e0b6}](pill_bg)$directory[\u{e0b4}](pill_bg)$git_branch$git_status$rust$python$nodejs$nix_shell$cmd_duration\n$character"
        ),
        PromptStyleFamily::PowerlineSharp => format!(
            "[ {label} ](bg:badge_bg fg:badge_fg bold)[\u{e0b0}](fg:badge_bg bg:pill_bg)$directory[\u{e0b0}](pill_bg) \
$username$hostname$git_branch$git_status$rust$python$nodejs$nix_shell$cmd_duration\n$character"
        ),
        PromptStyleFamily::SteppedBlocks => format!(
            "[\u{258c}](badge_bg)[ {label} ](bg:badge_bg fg:badge_fg bold)[\u{2590}](badge_bg) \
$username$hostname[ ](bg:pill_bg)$directory[ ](bg:pill_bg)$git_branch$git_status$rust$python$nodejs$nix_shell$cmd_duration\n$character"
        ),
        PromptStyleFamily::MinimalLine => format!(
            "[{label}](bold badge_bg) [·](comment) $username$hostname$directory$git_branch$git_status$rust$python$nodejs$nix_shell$cmd_duration\n$character"
        ),
        PromptStyleFamily::ChromaBadge => format!(
            "[\u{e0b6}](badge_bg)[ {label} ](bg:badge_bg fg:badge_fg bold)[\u{e0b4}](badge_bg) \
[▸](bold dir_accent) $username$hostname$directory$git_branch$git_status$rust$python$nodejs$nix_shell$cmd_duration\n$character"
        ),
    };

    let dir_format = match style {
        PromptStyleFamily::RoundedPills | PromptStyleFamily::PowerlineSharp => {
            "[ $path ](bg:pill_bg fg:dir_accent bold)[$read_only](bg:pill_bg fg:err_accent)"
        }
        PromptStyleFamily::SteppedBlocks => {
            "[$path](bg:pill_bg fg:dir_accent bold)[$read_only](bg:pill_bg fg:err_accent)"
        }
        PromptStyleFamily::MinimalLine | PromptStyleFamily::ChromaBadge => {
            "[$path](bold dir_accent)[$read_only](bold err_accent) "
        }
    };

    (format_line, dir_format)
}

#[must_use]
pub fn render_fallback_prompt_script(shell: ManagedShell, ctx: &TemplateContext) -> String {
    let profile = resolve_prompt_profile(&ctx.theme_id);
    let badge_hex = select_badge_background(ctx);
    let dir_hex = select_readable_accent(&ctx.secondary, &ctx.term_bg, ctx.mode);
    let ok_hex = select_readable_accent(&ctx.string, &ctx.term_bg, ctx.mode);
    let err_hex = select_readable_accent(&ctx.keyword, &ctx.term_bg, ctx.mode);
    let (br, bg, bb) = hex_to_rgb_tuple(&badge_hex);
    let (dr, dg, db) = hex_to_rgb_tuple(&dir_hex);
    let (or, og, ob) = hex_to_rgb_tuple(&ok_hex);
    let (er, eg, eb) = hex_to_rgb_tuple(&err_hex);
    let icon = &profile.icon;
    let short_name = &profile.short_name;

    match shell {
        ManagedShell::Zsh => format!(
            "setopt PROMPT_SUBST\n\
PROMPT='%{{$\\x1b[1;38;2;{br};{bg};{bb}m%}}{icon} {short_name}%{{$\\x1b[0m%}} \
%{{$\\x1b[1;38;2;{dr};{dg};{db}m%}}%3~%{{$\\x1b[0m%}} \
%(?.%{{$\\x1b[1;38;2;{or};{og};{ob}m%}}❯.%{{$\\x1b[1;38;2;{er};{eg};{eb}m%}}❯)%{{$\\x1b[0m%}} '\n"
        )
        .replace("$\\x1b", "\x1b"),
        ManagedShell::Bash => format!(
            "__aether_prompt_cmd() {{\n\
  local code=$?\n\
  local arrow='\\[\\033[1;38;2;{or};{og};{ob}m\\]❯\\[\\033[0m\\]'\n\
  if [[ $code -ne 0 ]]; then\n\
    arrow='\\[\\033[1;38;2;{er};{eg};{eb}m\\]❯\\[\\033[0m\\]'\n\
  fi\n\
  PS1='\\[\\033[1;38;2;{br};{bg};{bb}m\\]{icon} {short_name}\\[\\033[0m\\] \\[\\033[1;38;2;{dr};{dg};{db}m\\]\\w\\[\\033[0m\\] '\"$arrow\"' '\n\
}}\n\
PROMPT_COMMAND=__aether_prompt_cmd\n"
        ),
        ManagedShell::Fish => format!(
            "function fish_prompt\n\
  set -l code $status\n\
  set_color --bold {badge_clean}\n\
  printf '%s %s ' '{icon}' '{short_name}'\n\
  set_color --bold {dir_clean}\n\
  printf '%s ' (prompt_pwd)\n\
  if test $code -eq 0\n\
    set_color --bold {ok_clean}\n\
  else\n\
    set_color --bold {err_clean}\n\
  end\n\
  printf '❯ '\n\
  set_color normal\n\
end\n",
            badge_clean = badge_hex.trim_start_matches('#'),
            dir_clean = dir_hex.trim_start_matches('#'),
            ok_clean = ok_hex.trim_start_matches('#'),
            err_clean = err_hex.trim_start_matches('#'),
        ),
    }
}

pub fn write_prompt_artifacts(xdg: &XdgPaths, ctx: &TemplateContext) -> Result<(), CoreError> {
    let starship_toml = render_starship_prompt_toml(ctx);
    write_atomic(
        &generated_starship_config_path(xdg),
        starship_toml.as_bytes(),
    )?;
    for shell in ManagedShell::ALL {
        let script = render_fallback_prompt_script(shell, ctx);
        write_atomic(
            &generated_prompt_fallback_path(xdg, shell),
            script.as_bytes(),
        )?;
    }
    Ok(())
}

fn select_badge_background(ctx: &TemplateContext) -> String {
    let primary_rgb = parse_hex_rgb(&ctx.primary);
    let chosen = if primary_rgb.to_oklch().chroma >= 0.045 {
        ctx.primary.as_str()
    } else {
        ctx.secondary.as_str()
    };
    select_readable_accent(chosen, &ctx.term_bg, ctx.mode)
}

fn rgb_to_hex_string(rgb: RgbColor) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb.red, rgb.green, rgb.blue)
}

fn select_readable_accent(hex: &str, bg_hex: &str, mode: &str) -> String {
    let bg = parse_hex_rgb(bg_hex);
    let mut oklch = parse_hex_rgb(hex).to_oklch();
    let is_light = mode == "light";
    for _ in 0..24 {
        let rgb = RgbColor::from_oklch(oklch);
        if ApcaContrast::calculate(rgb, bg).abs_lc() >= 60.0 {
            return rgb_to_hex_string(rgb);
        }
        if is_light {
            oklch.lightness = (oklch.lightness - 0.03).max(0.14);
        } else {
            oklch.lightness = (oklch.lightness + 0.03).min(0.92);
        }
    }
    rgb_to_hex_string(RgbColor::from_oklch(oklch))
}

fn contrast_text_for_bg(bg_hex: &str) -> String {
    let bg = parse_hex_rgb(bg_hex);
    let dark_ink = RgbColor::new(18, 16, 15);
    let light_ink = RgbColor::new(248, 246, 242);
    let dark_lc = ApcaContrast::calculate(dark_ink, bg).abs_lc();
    let light_lc = ApcaContrast::calculate(light_ink, bg).abs_lc();
    if dark_lc >= light_lc {
        rgb_to_hex_string(dark_ink)
    } else {
        rgb_to_hex_string(light_ink)
    }
}

fn parse_hex_rgb(hex: &str) -> RgbColor {
    let (r, g, b) = hex_to_rgb_tuple(hex);
    RgbColor::new(r, g, b)
}

fn hex_to_rgb_tuple(hex: &str) -> (u8, u8, u8) {
    let digits = hex.trim().trim_start_matches('#');
    if digits.len() >= 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&digits[0..2], 16),
            u8::from_str_radix(&digits[2..4], 16),
            u8::from_str_radix(&digits[4..6], 16),
        )
    {
        return (r, g, b);
    }
    (128, 128, 128)
}

fn escape_starship_literal(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

#[must_use]
pub fn prompt_mode_label(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;

    use aether_protocol::{ThemeId, ThemeMode};

    use super::*;
    use crate::color::{OklchColor, derive_palette_from_seed};
    use crate::theme_catalog::load_theme_registry;

    #[test]
    fn curated_prompt_table_covers_all_53_registry_themes_with_non_empty_icons()
    -> Result<(), Box<dyn std::error::Error>> {
        let reg_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("registry.json");
        let registry = load_theme_registry(&reg_path)?;
        assert!(registry.themes.len() >= 53);

        for entry in &registry.themes {
            let curated = CURATED_PROMPT_PROFILES
                .iter()
                .find(|p| p.theme_id == entry.id);
            assert!(
                curated.is_some(),
                "missing curated prompt profile for theme '{}'",
                entry.id
            );
            let profile = resolve_prompt_profile(&entry.id);
            assert!(!profile.icon.trim().is_empty());
            assert!(!profile.short_name.trim().is_empty());
        }

        let future = resolve_prompt_profile("aurora-future-54");
        assert_eq!(future.icon, DEFAULT_PROMPT_ICON);
        assert_eq!(future.short_name, "aurora");
        Ok(())
    }

    #[test]
    fn renders_apca_safe_starship_toml_for_light_and_dark_themes()
    -> Result<(), Box<dyn std::error::Error>> {
        for (id, mode, seed) in [
            (
                "cottage-berry",
                ThemeMode::Light,
                OklchColor::new(0.98, 0.01, 80.0),
            ),
            (
                "bismuth-paradox",
                ThemeMode::Dark,
                OklchColor::new(0.75, 0.17, 92.0),
            ),
            (
                "psychedelic-gears",
                ThemeMode::Dark,
                OklchColor::new(0.62, 0.22, 18.0),
            ),
            (
                "hellas-polychroma",
                ThemeMode::Dark,
                OklchColor::new(0.74, 0.16, 70.0),
            ),
        ] {
            let tid = ThemeId::new(id)?;
            let palette = derive_palette_from_seed(seed, mode)?;
            let ctx = TemplateContext::from_palette(&tid, mode, &palette);
            let toml_text = render_starship_prompt_toml(&ctx);
            assert!(toml_text.contains("palette = \"aether\""));
            assert!(toml_text.contains("[palettes.aether]"));
            assert!(toml_text.contains("[character]"));
            assert!(toml_text.contains("❯"));
            assert!(!toml_text.contains("LESORI"));

            let bg_rgb = parse_hex_rgb(&ctx.term_bg);
            let fg_rgb = parse_hex_rgb(&ctx.term_fg);
            assert!(ApcaContrast::calculate(fg_rgb, bg_rgb).abs_lc() >= 75.0);
        }
        Ok(())
    }

    #[test]
    fn generated_fallback_scripts_pass_native_shell_syntax_checks()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let tid = ThemeId::new("cottage-berry")?;
        let palette =
            derive_palette_from_seed(OklchColor::new(0.95, 0.03, 75.0), ThemeMode::Light)?;
        let ctx = TemplateContext::from_palette(&tid, ThemeMode::Light, &palette);

        for (shell, bin) in [
            (ManagedShell::Zsh, "zsh"),
            (ManagedShell::Bash, "bash"),
            (ManagedShell::Fish, "fish"),
        ] {
            let script = render_fallback_prompt_script(shell, &ctx);
            assert!(script.contains("❯"));
            assert!(script.contains("berry"));
            let file = dir.path().join(format!("fallback.{}", shell.as_str()));
            std::fs::write(&file, &script)?;
            if let Ok(output) = Command::new(bin).arg("-n").arg(&file).output() {
                assert!(
                    output.status.success(),
                    "{bin} -n failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
            }
        }
        Ok(())
    }
}

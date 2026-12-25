use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FetchRendererMode {
    #[default]
    Auto,
    Kitty,
    Sixel,
    HalfBlock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FetchUserConfig {
    #[serde(default = "default_fetch_modules")]
    pub modules: Vec<String>,
    #[serde(default)]
    pub pixel_art_mode: bool,
    #[serde(default)]
    pub renderer: FetchRendererMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    #[serde(default = "default_fetch_accent_symbol")]
    pub accent_symbol: String,
}

fn default_fetch_modules() -> Vec<String> {
    vec![
        "os".to_owned(),
        "kernel".to_owned(),
        "wm".to_owned(),
        "theme".to_owned(),
        "shell".to_owned(),
    ]
}

fn default_fetch_accent_symbol() -> String {
    "◆".to_owned()
}

impl Default for FetchUserConfig {
    fn default() -> Self {
        Self {
            modules: default_fetch_modules(),
            pixel_art_mode: false,
            renderer: FetchRendererMode::Auto,
            columns: None,
            rows: None,
            accent_symbol: default_fetch_accent_symbol(),
        }
    }
}

#[must_use]
pub fn parse_fetch_user_toml(raw: &str) -> FetchUserConfig {
    let mut cfg = FetchUserConfig::default();
    for line in raw.lines() {
        let stripped = strip_toml_comment(line).trim();
        if stripped.is_empty() || stripped.starts_with('[') {
            continue;
        }
        let Some((key, value)) = stripped.split_once('=') else {
            continue;
        };
        apply_toml_kv(&mut cfg, key.trim(), value.trim());
    }
    cfg
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' if !in_single => in_double = !in_double,
            '\'' if !in_double => in_single = !in_single,
            '#' if !in_double && !in_single => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn apply_toml_kv(cfg: &mut FetchUserConfig, key: &str, val: &str) {
    match key {
        "pixel_art_mode" => {
            if val.eq_ignore_ascii_case("true") {
                cfg.pixel_art_mode = true;
            } else if val.eq_ignore_ascii_case("false") {
                cfg.pixel_art_mode = false;
            }
        }
        "renderer" => {
            let unquoted = unquote_toml_str(val).to_ascii_lowercase();
            cfg.renderer = match unquoted.as_str() {
                "kitty" => FetchRendererMode::Kitty,
                "sixel" => FetchRendererMode::Sixel,
                "half_block" | "half-block" | "unicode" => FetchRendererMode::HalfBlock,
                _ => FetchRendererMode::Auto,
            };
        }
        "columns" => {
            if let Ok(cols) = val.parse::<u32>()
                && (4..=200).contains(&cols)
            {
                cfg.columns = Some(cols);
            }
        }
        "rows" => {
            if let Ok(rows) = val.parse::<u32>()
                && (4..=100).contains(&rows)
            {
                cfg.rows = Some(rows);
            }
        }
        "accent_symbol" => {
            let sym = unquote_toml_str(val);
            if !sym.is_empty() && sym.chars().count() <= 4 {
                cfg.accent_symbol = sym;
            }
        }
        "modules" => {
            let parsed = parse_toml_string_array(val);
            if !parsed.is_empty() {
                cfg.modules = parsed;
            }
        }
        _ => {}
    }
}

#[must_use]
pub fn unquote_toml_str(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        return trimmed[1..trimmed.len() - 1].to_owned();
    }
    trimmed.to_owned()
}

fn parse_toml_string_array(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Vec::new();
    };
    inner
        .split(',')
        .map(unquote_toml_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_partial_json_and_toml_with_backwards_compatible_defaults()
    -> Result<(), Box<dyn std::error::Error>> {
        let partial: FetchUserConfig = serde_json::from_str("{}")?;
        assert_eq!(partial, FetchUserConfig::default());

        let parsed = parse_fetch_user_toml(
            "[fetch]\nmodules = [\"os\", \"theme\"]\npixel_art_mode = true\nrenderer = \"sixel\"\n",
        );
        assert_eq!(parsed.modules, vec!["os", "theme"]);
        assert!(parsed.pixel_art_mode);
        assert_eq!(parsed.renderer, FetchRendererMode::Sixel);
        Ok(())
    }
}

use minijinja::Environment;

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};
use crate::templates::TemplateContext;

pub const FIREFOX_USERCHROME_TEMPLATE: &str = r#":root {
  --aether-bg: {{ bg }};
  --aether-surface: {{ surface }};
  --aether-surface-container: {{ surface_container }};
  --aether-on-surface: {{ on_surface }};
  --aether-primary: {{ primary }};
  --aether-on-primary: {{ on_primary }};
  --aether-secondary: {{ secondary }};
  --aether-tertiary: {{ tertiary }};
  --aether-outline: {{ outline }};
  --toolbar-bgcolor: {{ surface }} !important;
  --toolbar-color: {{ on_surface }} !important;
  --lwt-accent-color: {{ bg }} !important;
  --lwt-text-color: {{ fg }} !important;
  --arrowpanel-background: {{ surface_container }} !important;
  --arrowpanel-color: {{ on_surface }} !important;
  --arrowpanel-border-color: {{ outline }} !important;
  --toolbar-field-background-color: {{ surface_container }} !important;
  --toolbar-field-color: {{ on_surface }} !important;
  --toolbar-field-focus-background-color: {{ surface }} !important;
  --toolbar-field-border-color: {{ outline }} !important;
  --focus-outline-color: {{ primary }} !important;
  --tab-selected-bgcolor: {{ surface_container }} !important;
}

#navigator-toolbox {
  background-color: {{ bg }} !important;
  color: {{ fg }} !important;
  border-bottom: 1px solid {{ outline }} !important;
}

.tabbrowser-tab[selected] .tab-background {
  background-color: {{ surface_container }} !important;
  outline: 1px solid {{ primary }} !important;
}

#urlbar[focused="true"] > #urlbar-background {
  border-color: {{ primary }} !important;
}
"#;

pub const SPICETIFY_COLOR_INI_TEMPLATE: &str = r#"[Aether]
text               = {{ fg | replace('#', '') }}
subtext            = {{ comment | replace('#', '') }}
main               = {{ bg | replace('#', '') }}
sidebar            = {{ surface | replace('#', '') }}
player             = {{ surface_container | replace('#', '') }}
card               = {{ surface_container | replace('#', '') }}
shadow             = {{ bg | replace('#', '') }}
selected-row       = {{ surface_container | replace('#', '') }}
button             = {{ primary | replace('#', '') }}
button-active      = {{ primary | replace('#', '') }}
button-disabled    = {{ outline | replace('#', '') }}
tab-active         = {{ secondary | replace('#', '') }}
notification       = {{ tertiary | replace('#', '') }}
notification-error = {{ keyword | replace('#', '') }}
misc               = {{ outline | replace('#', '') }}
"#;

pub const VESKTOP_THEME_CSS_TEMPLATE: &str = r#"/**
 * @name Aether ({{ theme_id }})
 * @description Adaptive Aether Engine theme ({{ mode }})
 * @author Aether Engine
 */

:root {
  --background-primary: {{ bg }};
  --background-secondary: {{ surface }};
  --background-secondary-alt: {{ surface_container }};
  --background-tertiary: {{ bg }};
  --background-floating: {{ surface_container }};
  --channeltextarea-background: {{ surface_container }};
  --text-normal: {{ fg }};
  --text-muted: {{ comment }};
  --header-primary: {{ on_surface }};
  --header-secondary: {{ comment }};
  --brand-experiment: {{ primary }};
  --button-positive-background: {{ primary }};
  --button-secondary-background: {{ surface_container }};
  --interactive-active: {{ primary }};
  --interactive-hover: {{ on_surface }};
  --scrollbar-auto-thumb: {{ outline }};
  --scrollbar-auto-track: {{ surface }};
  --text-link: {{ secondary }};
}
"#;

pub const OBSIDIAN_SNIPPET_CSS_TEMPLATE: &str = r#".theme-{{ mode }} {
  --background-primary: {{ bg }};
  --background-primary-alt: {{ surface }};
  --background-secondary: {{ surface }};
  --background-secondary-alt: {{ surface_container }};
  --background-modifier-border: {{ outline }};
  --text-normal: {{ fg }};
  --text-muted: {{ comment }};
  --text-accent: {{ primary }};
  --text-accent-hover: {{ secondary }};
  --interactive-accent: {{ primary }};
  --interactive-accent-hover: {{ secondary }};
  --text-on-accent: {{ on_primary }};
  --code-background: {{ surface_container }};
  --code-keyword: {{ keyword }};
  --code-function: {{ function }};
  --code-string: {{ string }};
  --code-value: {{ constant }};
  --code-comment: {{ comment }};
}
"#;

pub const ZELLIJ_THEME_KDL_TEMPLATE: &str = r#"themes {
    aether {
        fg "{{ fg }}"
        bg "{{ bg }}"
        black "{{ bg }}"
        red "{{ keyword }}"
        green "{{ string }}"
        yellow "{{ constant }}"
        blue "{{ function }}"
        magenta "{{ type_name }}"
        cyan "{{ secondary }}"
        white "{{ fg }}"
        orange "{{ tertiary }}"
    }
}
"#;

pub const TMUX_THEME_CONF_TEMPLATE: &str = r##"set -g status-style "bg={{ surface }},fg={{ on_surface }}"
set -g status-left "#[bg={{ primary }},fg={{ on_primary }},bold] #S #[bg={{ surface }},fg={{ primary }}] "
set -g status-right "#[fg={{ comment }}]{{ theme_id }} #[bg={{ secondary }},fg={{ on_primary }},bold] %H:%M "
set -g window-status-style "bg={{ surface }},fg={{ comment }}"
set -g window-status-current-style "bg={{ surface_container }},fg={{ primary }},bold"
set -g pane-border-style "fg={{ outline }}"
set -g pane-active-border-style "fg={{ primary }}"
set -g message-style "bg={{ surface_container }},fg={{ on_surface }}"
set -g mode-style "bg={{ primary }},fg={{ on_primary }}"
"##;

pub const STARSHIP_TOML_TEMPLATE: &str = r#"palette = "aether"
add_newline = false

[palettes.aether]
background = "{{ bg }}"
surface = "{{ surface }}"
surface_container = "{{ surface_container }}"
foreground = "{{ fg }}"
primary = "{{ primary }}"
on_primary = "{{ on_primary }}"
secondary = "{{ secondary }}"
tertiary = "{{ tertiary }}"
outline = "{{ outline }}"
keyword = "{{ keyword }}"
function = "{{ function }}"
string = "{{ string }}"
constant = "{{ constant }}"
comment = "{{ comment }}"
type_name = "{{ type_name }}"

[character]
success_symbol = "[>](bold primary)"
error_symbol = "[x](bold keyword)"

[directory]
style = "bold secondary"

[git_branch]
style = "bold tertiary"

[git_status]
style = "bold keyword"
"#;

pub(crate) fn register_layer3_templates(env: &mut Environment<'static>) -> Result<(), CoreError> {
    let definitions = [
        ("firefox-userChrome.css", FIREFOX_USERCHROME_TEMPLATE),
        ("spicetify-color.ini", SPICETIFY_COLOR_INI_TEMPLATE),
        ("vesktop-aether.theme.css", VESKTOP_THEME_CSS_TEMPLATE),
        ("obsidian-aether.css", OBSIDIAN_SNIPPET_CSS_TEMPLATE),
        ("zellij-aether.kdl", ZELLIJ_THEME_KDL_TEMPLATE),
        ("tmux-aether.conf", TMUX_THEME_CONF_TEMPLATE),
        ("starship-aether.toml", STARSHIP_TOML_TEMPLATE),
    ];

    for (name, source) in definitions {
        env.add_template(name, source)
            .map_err(|err| CoreError::TemplateRender {
                target: name,
                detail: err.to_string(),
            })?;
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer3RenderedTemplates {
    pub firefox_userchrome_css: String,
    pub spicetify_color_ini: String,
    pub vesktop_theme_css: String,
    pub obsidian_snippet_css: String,
    pub zellij_theme_kdl: String,
    pub tmux_theme_conf: String,
    pub starship_toml: String,
}

pub(crate) fn render_layer3_templates(
    env: &Environment<'static>,
    context: &TemplateContext,
) -> Result<Layer3RenderedTemplates, CoreError> {
    let render = |name: &'static str| -> Result<String, CoreError> {
        env.get_template(name)
            .map_err(|err| CoreError::TemplateRender {
                target: name,
                detail: err.to_string(),
            })?
            .render(context)
            .map_err(|err| CoreError::TemplateRender {
                target: name,
                detail: err.to_string(),
            })
    };
    Ok(Layer3RenderedTemplates {
        firefox_userchrome_css: render("firefox-userChrome.css")?,
        spicetify_color_ini: render("spicetify-color.ini")?,
        vesktop_theme_css: render("vesktop-aether.theme.css")?,
        obsidian_snippet_css: render("obsidian-aether.css")?,
        zellij_theme_kdl: render("zellij-aether.kdl")?,
        tmux_theme_conf: render("tmux-aether.conf")?,
        starship_toml: render("starship-aether.toml")?,
    })
}

pub(crate) fn write_layer3_templates(
    xdg: &XdgPaths,
    layer3: &Layer3RenderedTemplates,
) -> Result<(), CoreError> {
    let dir = xdg.state_generated_dir().join("layer3");
    write_atomic(
        &dir.join("firefox-userChrome.css"),
        layer3.firefox_userchrome_css.as_bytes(),
    )?;
    write_atomic(
        &dir.join("spicetify-color.ini"),
        layer3.spicetify_color_ini.as_bytes(),
    )?;
    write_atomic(
        &dir.join("vesktop-aether.theme.css"),
        layer3.vesktop_theme_css.as_bytes(),
    )?;
    write_atomic(
        &dir.join("obsidian-aether.css"),
        layer3.obsidian_snippet_css.as_bytes(),
    )?;
    write_atomic(
        &dir.join("zellij-aether.kdl"),
        layer3.zellij_theme_kdl.as_bytes(),
    )?;
    write_atomic(
        &dir.join("tmux-aether.conf"),
        layer3.tmux_theme_conf.as_bytes(),
    )?;
    write_atomic(
        &dir.join("starship-aether.toml"),
        layer3.starship_toml.as_bytes(),
    )?;
    Ok(())
}

use std::env;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalKind {
    Kitty,
    Ghostty,
    WezTerm,
    Foot,
    Konsole,
    Alacritty,
    Vte,
    Contour,
    Unknown,
}

impl TerminalKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kitty => "kitty",
            Self::Ghostty => "ghostty",
            Self::WezTerm => "wezterm",
            Self::Foot => "foot",
            Self::Konsole => "konsole",
            Self::Alacritty => "alacritty",
            Self::Vte => "vte",
            Self::Contour => "contour",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FetchProtocol {
    KittyAnimated,
    KittyStatic,
    Sixel,
    HalfBlock,
    None,
}

impl FetchProtocol {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::KittyAnimated => "kitty-anim",
            Self::KittyStatic => "kitty-static",
            Self::Sixel => "sixel",
            Self::HalfBlock => "halfblock",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum FetchProtocolOverride {
    #[default]
    Auto,
    KittyAnim,
    KittyStatic,
    Sixel,
    HalfBlock,
    None,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalEnv {
    pub term: Option<String>,
    pub term_program: Option<String>,
    pub kitty_window_id: Option<String>,
    pub ghostty_resources_dir: Option<String>,
    pub wezterm_executable: Option<String>,
    pub konsole_version: Option<String>,
    pub alacritty_socket: Option<String>,
    pub alacritty_window_id: Option<String>,
    pub vte_version: Option<String>,
    pub tmux: Option<String>,
    pub sty: Option<String>,
    pub ssh_connection: Option<String>,
    pub ssh_tty: Option<String>,
    pub nvim: Option<String>,
    pub vscode_injection: Option<String>,
    pub jetbrains_ide: Option<String>,
    pub inside_emacs: Option<String>,
    pub zed_term: Option<String>,
    pub aether_no_fetch: Option<String>,
    pub aether_fetch_sixel: Option<String>,
}

impl TerminalEnv {
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            term: non_empty_env("TERM"),
            term_program: non_empty_env("TERM_PROGRAM"),
            kitty_window_id: non_empty_env("KITTY_WINDOW_ID"),
            ghostty_resources_dir: non_empty_env("GHOSTTY_RESOURCES_DIR"),
            wezterm_executable: non_empty_env("WEZTERM_EXECUTABLE"),
            konsole_version: non_empty_env("KONSOLE_VERSION"),
            alacritty_socket: non_empty_env("ALACRITTY_SOCKET"),
            alacritty_window_id: non_empty_env("ALACRITTY_WINDOW_ID"),
            vte_version: non_empty_env("VTE_VERSION"),
            tmux: non_empty_env("TMUX"),
            sty: non_empty_env("STY"),
            ssh_connection: non_empty_env("SSH_CONNECTION"),
            ssh_tty: non_empty_env("SSH_TTY"),
            nvim: non_empty_env("NVIM"),
            vscode_injection: non_empty_env("VSCODE_INJECTION"),
            jetbrains_ide: non_empty_env("JETBRAINS_IDE"),
            inside_emacs: non_empty_env("INSIDE_EMACS"),
            zed_term: non_empty_env("ZED_TERM"),
            aether_no_fetch: non_empty_env("AETHER_NO_FETCH"),
            aether_fetch_sixel: non_empty_env("AETHER_FETCH_SIXEL"),
        }
    }

    #[must_use]
    pub fn in_tmux(&self) -> bool {
        self.tmux.is_some()
            || self
                .term
                .as_deref()
                .is_some_and(|t| t.to_ascii_lowercase().starts_with("tmux"))
    }

    #[must_use]
    pub fn in_screen(&self) -> bool {
        self.sty.is_some()
            || self
                .term
                .as_deref()
                .is_some_and(|t| t.to_ascii_lowercase().starts_with("screen"))
    }

    #[must_use]
    pub fn in_multiplexer(&self) -> bool {
        self.in_tmux() || self.in_screen()
    }

    #[must_use]
    pub fn in_ssh(&self) -> bool {
        self.ssh_connection.is_some() || self.ssh_tty.is_some()
    }

    #[must_use]
    pub fn in_embedded_ide(&self) -> bool {
        self.nvim.is_some()
            || self.vscode_injection.is_some()
            || self.jetbrains_ide.is_some()
            || self.inside_emacs.is_some()
            || self.zed_term.is_some()
            || self
                .term_program
                .as_deref()
                .is_some_and(|p| p.eq_ignore_ascii_case("vscode"))
    }

    #[must_use]
    pub fn fetch_suppressed(&self) -> bool {
        self.aether_no_fetch
            .as_deref()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    }

    #[must_use]
    pub fn detect_terminal(&self) -> TerminalKind {
        let term = self
            .term
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let prog = self
            .term_program
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();

        if self.kitty_window_id.is_some() || term == "xterm-kitty" || prog == "kitty" {
            return TerminalKind::Kitty;
        }
        if self.ghostty_resources_dir.is_some() || term == "xterm-ghostty" || prog == "ghostty" {
            return TerminalKind::Ghostty;
        }
        if self.wezterm_executable.is_some() || prog == "wezterm" || term == "wezterm" {
            return TerminalKind::WezTerm;
        }
        if term == "foot" || term.starts_with("foot-") || prog == "foot" {
            return TerminalKind::Foot;
        }
        if self.konsole_version.is_some() || prog == "konsole" {
            return TerminalKind::Konsole;
        }
        if term == "contour" || prog == "contour" {
            return TerminalKind::Contour;
        }
        if self.alacritty_socket.is_some()
            || self.alacritty_window_id.is_some()
            || term == "alacritty"
            || prog == "alacritty"
        {
            return TerminalKind::Alacritty;
        }
        if self.vte_version.is_some()
            || matches!(prog.as_str(), "gnome-terminal" | "ptyxis" | "tilix" | "vte")
        {
            return TerminalKind::Vte;
        }
        TerminalKind::Unknown
    }
}

#[must_use]
pub fn resolve_fetch_protocol(
    env: &TerminalEnv,
    override_flag: FetchProtocolOverride,
) -> FetchProtocol {
    match override_flag {
        FetchProtocolOverride::KittyAnim => return FetchProtocol::KittyAnimated,
        FetchProtocolOverride::KittyStatic => return FetchProtocol::KittyStatic,
        FetchProtocolOverride::Sixel => return FetchProtocol::Sixel,
        FetchProtocolOverride::HalfBlock => return FetchProtocol::HalfBlock,
        FetchProtocolOverride::None => return FetchProtocol::None,
        FetchProtocolOverride::Auto => {}
    }

    if env.in_multiplexer() {
        return FetchProtocol::HalfBlock;
    }

    if env
        .aether_fetch_sixel
        .as_deref()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    {
        return FetchProtocol::Sixel;
    }

    match env.detect_terminal() {
        TerminalKind::Kitty => FetchProtocol::KittyAnimated,
        TerminalKind::Ghostty | TerminalKind::WezTerm => FetchProtocol::KittyStatic,
        TerminalKind::Foot | TerminalKind::Konsole | TerminalKind::Contour => FetchProtocol::Sixel,
        TerminalKind::Alacritty | TerminalKind::Vte | TerminalKind::Unknown => {
            FetchProtocol::HalfBlock
        }
    }
}

fn non_empty_env(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_all_supported_terminals_to_expected_protocols() {
        let kitty = TerminalEnv {
            term: Some("xterm-kitty".to_owned()),
            kitty_window_id: Some("1".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(kitty.detect_terminal(), TerminalKind::Kitty);
        assert_eq!(
            resolve_fetch_protocol(&kitty, FetchProtocolOverride::Auto),
            FetchProtocol::KittyAnimated
        );

        let ghostty = TerminalEnv {
            term: Some("xterm-ghostty".to_owned()),
            term_program: Some("ghostty".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(ghostty.detect_terminal(), TerminalKind::Ghostty);
        assert_eq!(
            resolve_fetch_protocol(&ghostty, FetchProtocolOverride::Auto),
            FetchProtocol::KittyStatic
        );

        let wezterm = TerminalEnv {
            term_program: Some("WezTerm".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(wezterm.detect_terminal(), TerminalKind::WezTerm);
        assert_eq!(
            resolve_fetch_protocol(&wezterm, FetchProtocolOverride::Auto),
            FetchProtocol::KittyStatic
        );

        let foot = TerminalEnv {
            term: Some("foot-extra".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(foot.detect_terminal(), TerminalKind::Foot);
        assert_eq!(
            resolve_fetch_protocol(&foot, FetchProtocolOverride::Auto),
            FetchProtocol::Sixel
        );

        let konsole = TerminalEnv {
            konsole_version: Some("241200".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(konsole.detect_terminal(), TerminalKind::Konsole);
        assert_eq!(
            resolve_fetch_protocol(&konsole, FetchProtocolOverride::Auto),
            FetchProtocol::Sixel
        );

        let alacritty = TerminalEnv {
            term: Some("alacritty".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(alacritty.detect_terminal(), TerminalKind::Alacritty);
        assert_eq!(
            resolve_fetch_protocol(&alacritty, FetchProtocolOverride::Auto),
            FetchProtocol::HalfBlock
        );

        let vte = TerminalEnv {
            vte_version: Some("7800".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(vte.detect_terminal(), TerminalKind::Vte);
        assert_eq!(
            resolve_fetch_protocol(&vte, FetchProtocolOverride::Auto),
            FetchProtocol::HalfBlock
        );
    }

    #[test]
    fn multiplexers_downgrade_to_halfblock_and_explicit_override_wins() {
        let kitty_in_tmux = TerminalEnv {
            term: Some("tmux-256color".to_owned()),
            kitty_window_id: Some("4".to_owned()),
            tmux: Some("/tmp/tmux-1000/default,123,0".to_owned()),
            ..TerminalEnv::default()
        };
        assert!(kitty_in_tmux.in_tmux());
        assert_eq!(
            resolve_fetch_protocol(&kitty_in_tmux, FetchProtocolOverride::Auto),
            FetchProtocol::HalfBlock
        );
        assert_eq!(
            resolve_fetch_protocol(&kitty_in_tmux, FetchProtocolOverride::KittyAnim),
            FetchProtocol::KittyAnimated
        );

        let ghostty_forced = TerminalEnv {
            term_program: Some("ghostty".to_owned()),
            ..TerminalEnv::default()
        };
        assert_eq!(
            resolve_fetch_protocol(&ghostty_forced, FetchProtocolOverride::KittyAnim),
            FetchProtocol::KittyAnimated
        );
        assert_eq!(
            resolve_fetch_protocol(&ghostty_forced, FetchProtocolOverride::None),
            FetchProtocol::None
        );

        let screen = TerminalEnv {
            sty: Some("1234.pts-0.host".to_owned()),
            term: Some("screen-256color".to_owned()),
            ..TerminalEnv::default()
        };
        assert!(screen.in_screen());
        assert_eq!(
            resolve_fetch_protocol(&screen, FetchProtocolOverride::Auto),
            FetchProtocol::HalfBlock
        );
    }

    #[test]
    fn detects_ssh_embedded_ides_and_suppression_flag() {
        let ssh_env = TerminalEnv {
            ssh_connection: Some("10.0.0.1 5555 10.0.0.2 22".to_owned()),
            ..TerminalEnv::default()
        };
        assert!(ssh_env.in_ssh());

        let vscode = TerminalEnv {
            term_program: Some("vscode".to_owned()),
            ..TerminalEnv::default()
        };
        assert!(vscode.in_embedded_ide());

        let nvim = TerminalEnv {
            nvim: Some("/run/user/1000/nvim.123.0".to_owned()),
            ..TerminalEnv::default()
        };
        assert!(nvim.in_embedded_ide());

        let zed = TerminalEnv {
            zed_term: Some("true".to_owned()),
            ..TerminalEnv::default()
        };
        assert!(zed.in_embedded_ide());

        let suppressed = TerminalEnv {
            aether_no_fetch: Some("1".to_owned()),
            ..TerminalEnv::default()
        };
        assert!(suppressed.fetch_suppressed());
    }
}

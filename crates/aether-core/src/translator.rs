use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TechTermEntry {
    pub en: &'static str,
    pub es: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationMatch {
    pub source: String,
    pub target: String,
    pub direction: String,
    pub category: String,
    pub summary: String,
    pub score: i32,
}

pub const TECH_DICTIONARY: &[TechTermEntry] = &[
    TechTermEntry {
        en: "borrow checker",
        es: "verificador de préstamos",
        category: "Rust",
        summary: "Static analyzer enforcing ownership and aliasing rules at compile time.",
    },
    TechTermEntry {
        en: "ownership",
        es: "propiedad de memoria",
        category: "Rust",
        summary: "Rule ensuring every value has a single owner responsible for dropping it.",
    },
    TechTermEntry {
        en: "lifetime",
        es: "tiempo de vida",
        category: "Rust",
        summary: "Compile-time scope guarantee ensuring references never outlive data.",
    },
    TechTermEntry {
        en: "trait",
        es: "rasgo / interfaz",
        category: "Rust",
        summary: "Shared behavior interface implemented across Rust types.",
    },
    TechTermEntry {
        en: "closure",
        es: "clausura / función anónima",
        category: "Rust",
        summary: "Anonymous function capable of capturing variables from its environment.",
    },
    TechTermEntry {
        en: "zero-copy",
        es: "cero copias",
        category: "Rust",
        summary: "Data transfer or parsing avoiding redundant memory buffer duplication.",
    },
    TechTermEntry {
        en: "deadlock",
        es: "interbloqueo",
        category: "Concurrency",
        summary: "State where tasks wait indefinitely on locks held by each other.",
    },
    TechTermEntry {
        en: "race condition",
        es: "condición de carrera",
        category: "Concurrency",
        summary: "Bug where behavior depends on non-deterministic timing of concurrent access.",
    },
    TechTermEntry {
        en: "backpressure",
        es: "contrapresión",
        category: "Concurrency",
        summary: "Flow-control signal slowing producers when consumers are saturated.",
    },
    TechTermEntry {
        en: "mutex",
        es: "exclusión mutua",
        category: "Concurrency",
        summary: "Synchronization primitive granting exclusive access to shared state.",
    },
    TechTermEntry {
        en: "daemon",
        es: "demonio / servicio en segundo plano",
        category: "Linux",
        summary: "Long-running background service managed by systemd or session init.",
    },
    TechTermEntry {
        en: "socket",
        es: "conector IPC / socket",
        category: "Linux",
        summary: "Endpoint for local Unix domain or network bidirectional communication.",
    },
    TechTermEntry {
        en: "symlink",
        es: "enlace simbólico",
        category: "Linux",
        summary: "Filesystem reference pointing by path to another file or directory.",
    },
    TechTermEntry {
        en: "kernel",
        es: "núcleo del sistema",
        category: "Linux",
        summary: "Core operating system layer managing hardware, memory and scheduling.",
    },
    TechTermEntry {
        en: "cgroup",
        es: "grupo de control",
        category: "Linux",
        summary: "Linux mechanism accounting and limiting CPU, memory and I/O of processes.",
    },
    TechTermEntry {
        en: "namespace",
        es: "espacio de nombres",
        category: "Linux",
        summary: "Kernel isolation boundary for PIDs, mounts, network or user IDs.",
    },
    TechTermEntry {
        en: "sysfs",
        es: "sistema de archivos del núcleo (/sys)",
        category: "Linux",
        summary: "Virtual filesystem exposing kernel devices, power and hardware knobs.",
    },
    TechTermEntry {
        en: "pipe",
        es: "tubería",
        category: "Linux",
        summary: "Unidirectional byte stream connecting stdout of one process to stdin.",
    },
    TechTermEntry {
        en: "signal",
        es: "señal del sistema",
        category: "Linux",
        summary: "Asynchronous OS notification sent to a process (e.g. SIGTERM, SIGHUP).",
    },
    TechTermEntry {
        en: "mount point",
        es: "punto de montaje",
        category: "Linux",
        summary: "Directory where a filesystem or block device is attached.",
    },
    TechTermEntry {
        en: "compositor",
        es: "compositor gráfico",
        category: "Wayland",
        summary: "Display server combining application surfaces onto outputs (Hyprland, Sway).",
    },
    TechTermEntry {
        en: "surface",
        es: "superficie gráfica",
        category: "Wayland",
        summary: "Client pixel buffer presented and positioned by the Wayland compositor.",
    },
    TechTermEntry {
        en: "layer shell",
        es: "capa de shell (wlr-layer-shell)",
        category: "Wayland",
        summary: "Protocol placing panels, docks, wallpapers and overlays on compositor layers.",
    },
    TechTermEntry {
        en: "frame pacing",
        es: "ritmo de fotogramas",
        category: "Wayland",
        summary: "Consistent timing between rendered frames to prevent visual stutter.",
    },
    TechTermEntry {
        en: "tearing",
        es: "desgarro de pantalla",
        category: "Wayland",
        summary: "Visual artifact when buffer swaps occur mid-scanout without VSync.",
    },
    TechTermEntry {
        en: "shader",
        es: "sombreador GPU",
        category: "Wayland",
        summary: "Small GPU program computing vertex transforms or per-pixel effects.",
    },
    TechTermEntry {
        en: "fractional scaling",
        es: "escalado fraccional",
        category: "Wayland",
        summary: "Non-integer HiDPI display scaling such as 125% or 150%.",
    },
    TechTermEntry {
        en: "clipboard",
        es: "portapapeles",
        category: "Wayland",
        summary: "Selection buffer transferring text, URIs or images between applications.",
    },
    TechTermEntry {
        en: "rebase",
        es: "rebasar historial",
        category: "Git",
        summary: "Replaying commits linearly onto a new base commit.",
    },
    TechTermEntry {
        en: "cherry-pick",
        es: "seleccionar commit puntual",
        category: "Git",
        summary: "Applying changes introduced by a single commit onto the current branch.",
    },
    TechTermEntry {
        en: "stash",
        es: "guardado temporal",
        category: "Git",
        summary: "Temporarily shelving uncommitted working tree edits for later recovery.",
    },
    TechTermEntry {
        en: "bisect",
        es: "búsqueda binaria de regresión",
        category: "Git",
        summary: "Binary search over commit history to isolate the commit introducing a bug.",
    },
    TechTermEntry {
        en: "worktree",
        es: "árbol de trabajo adicional",
        category: "Git",
        summary: "Additional checked-out directory sharing the same Git object database.",
    },
    TechTermEntry {
        en: "fast-forward",
        es: "avance rápido",
        category: "Git",
        summary: "Branch merge moving the pointer forward cleanly without a merge commit.",
    },
    TechTermEntry {
        en: "merge conflict",
        es: "conflicto de fusión",
        category: "Git",
        summary: "Overlapping edits across branches requiring manual resolution.",
    },
    TechTermEntry {
        en: "latency",
        es: "latencia",
        category: "Networking",
        summary: "Time elapsed between initiating a request and receiving its response.",
    },
    TechTermEntry {
        en: "throughput",
        es: "caudal / rendimiento",
        category: "Networking",
        summary: "Volume of data successfully transferred per unit of time.",
    },
    TechTermEntry {
        en: "handshake",
        es: "negociación inicial",
        category: "Networking",
        summary: "Initial protocol exchange establishing session parameters or TLS keys.",
    },
    TechTermEntry {
        en: "subnet",
        es: "subred",
        category: "Networking",
        summary: "Logical subdivision of an IP address range defined by a prefix mask.",
    },
    TechTermEntry {
        en: "proxy",
        es: "servidor intermediario / proxy",
        category: "Networking",
        summary: "Intermediary forwarding or filtering network requests between client and host.",
    },
    TechTermEntry {
        en: "firewall",
        es: "cortafuegos",
        category: "Networking",
        summary: "Rule engine filtering inbound and outbound network traffic.",
    },
    TechTermEntry {
        en: "packet loss",
        es: "pérdida de paquetes",
        category: "Networking",
        summary: "Percentage of transmitted datagrams that fail to reach their destination.",
    },
    TechTermEntry {
        en: "contrast",
        es: "contraste visual",
        category: "UX",
        summary: "Perceptual luminance difference between foreground text and background.",
    },
    TechTermEntry {
        en: "luminance",
        es: "luminancia",
        category: "UX",
        summary: "Perceived light intensity used in OKLCH and APCA readability checks.",
    },
    TechTermEntry {
        en: "gamut",
        es: "gama de colores",
        category: "UX",
        summary: "Complete subset of colors reproducible by a color space or display.",
    },
    TechTermEntry {
        en: "accessibility",
        es: "accesibilidad",
        category: "UX",
        summary: "Design ensuring usability across visual, motor and keyboard needs.",
    },
    TechTermEntry {
        en: "layout mirroring",
        es: "espejado de diseño (RTL)",
        category: "UX",
        summary: "Horizontal interface reversal supporting right-to-left scripts like Arabic.",
    },
    TechTermEntry {
        en: "debounce",
        es: "antirrebote temporal",
        category: "UX",
        summary: "Delaying handler execution until rapid bursts of events settle.",
    },
    TechTermEntry {
        en: "throttle",
        es: "limitación de frecuencia",
        category: "UX",
        summary: "Capping how often an action executes within a time interval.",
    },
    TechTermEntry {
        en: "zero-idle",
        es: "cero consumo en reposo",
        category: "UX",
        summary: "Event-driven runtime executing zero wakeups or frames while idle.",
    },
];

#[must_use]
pub fn parse_translate_query(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.len() >= 3 && trimmed[..3].eq_ignore_ascii_case("tr:") {
        Some(trimmed[3..].trim())
    } else {
        None
    }
}

#[must_use]
pub fn lookup_technical_translations(query: &str, limit: usize) -> Vec<TranslationMatch> {
    let cap = limit.clamp(1, 32);
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return TECH_DICTIONARY
            .iter()
            .take(cap)
            .map(|entry| TranslationMatch {
                source: entry.en.to_owned(),
                target: entry.es.to_owned(),
                direction: "EN→ES".to_owned(),
                category: entry.category.to_owned(),
                summary: entry.summary.to_owned(),
                score: 100,
            })
            .collect();
    }

    let mut matches: Vec<TranslationMatch> = Vec::new();
    for entry in TECH_DICTIONARY {
        let en_score = score_term(entry.en, &q);
        let es_score = score_term(entry.es, &q);
        let cat_score = score_term(entry.category, &q) / 2;
        let sum_score = score_term(entry.summary, &q) / 4;

        let best_en = en_score.max(cat_score).max(sum_score);
        if best_en == 0 && es_score == 0 {
            continue;
        }
        if es_score > en_score {
            matches.push(TranslationMatch {
                source: entry.es.to_owned(),
                target: entry.en.to_owned(),
                direction: "ES→EN".to_owned(),
                category: entry.category.to_owned(),
                summary: entry.summary.to_owned(),
                score: es_score,
            });
        } else {
            matches.push(TranslationMatch {
                source: entry.en.to_owned(),
                target: entry.es.to_owned(),
                direction: "EN→ES".to_owned(),
                category: entry.category.to_owned(),
                summary: entry.summary.to_owned(),
                score: best_en,
            });
        }
    }

    matches.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.source.cmp(&b.source)));
    matches.truncate(cap);
    matches
}

fn score_term(field: &str, query_lower: &str) -> i32 {
    let lower = field.to_ascii_lowercase();
    if lower == query_lower {
        return 1000;
    }
    if lower.starts_with(query_lower) {
        return 750 - i32::try_from(lower.len()).unwrap_or(0);
    }
    if let Some(pos) = lower.find(query_lower) {
        return 500 - i32::try_from(pos * 4 + lower.len()).unwrap_or(0);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tr_prefix_case_insensitively() {
        assert_eq!(parse_translate_query("tr: borrow"), Some("borrow"));
        assert_eq!(parse_translate_query("  TR:deadlock  "), Some("deadlock"));
        assert_eq!(parse_translate_query("tr:"), Some(""));
        assert_eq!(parse_translate_query("translate borrow"), None);
    }

    #[test]
    fn resolves_bidirectional_en_es_and_category_lookups() {
        let en_hits = lookup_technical_translations("borrow checker", 5);
        assert_eq!(en_hits[0].target, "verificador de préstamos");
        assert_eq!(en_hits[0].direction, "EN→ES");

        let es_hits = lookup_technical_translations("interbloqueo", 5);
        assert_eq!(es_hits[0].target, "deadlock");
        assert_eq!(es_hits[0].direction, "ES→EN");

        let cat_hits = lookup_technical_translations("wayland", 10);
        assert!(cat_hits.len() >= 5);

        let browse = lookup_technical_translations("", 6);
        assert_eq!(browse.len(), 6);
    }
}

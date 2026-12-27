.pragma library

const SECTIONS = [
    { id: "dashboard", tag: "HUB", icon: "\uf0e4", titleKey: "nav_dashboard", source: "hub/HubDashboardTab.qml" },
    { id: "appearance", tag: "UI", icon: "\uf53f", titleKey: "nav_appearance", source: "hub/HubAppearanceTab.qml" },
    { id: "widgets", tag: "WGT", icon: "\uf2d2", titleKey: "nav_widgets", source: "hub/HubWidgetsTab.qml" },
    { id: "display", tag: "DISP", icon: "\uf185", titleKey: "nav_display", source: "hub/HubDisplayTab.qml" },
    { id: "gaming", tag: "PERF", icon: "\uf11b", titleKey: "nav_gaming", source: "hub/HubGamingTab.qml" },
    { id: "input_dev", tag: "DEV", icon: "\uf11c", titleKey: "nav_input_dev", source: "hub/HubInputDevTab.qml" },
    { id: "account", tag: "ACC", icon: "\uf007", titleKey: "nav_account", source: "hub/HubAccountTab.qml" },
    { id: "power", tag: "PWR", icon: "\uf011", titleKey: "nav_power", source: "hub/HubPowerTab.qml" }
]

const SEARCH_CATALOG = [
        {
            titleKey: "night_light",
            section: "display",
            keywords: "luz nocturna night light lumiere noturna kelvin hyprsunset wlsunset 3400 4200 6500"
        },
        {
            titleKey: "dnd",
            section: "dashboard",
            keywords: "no molestar dnd do not disturb notificaciones notifications mute silence"
        },
        {
            titleKey: "caffeine",
            section: "dashboard",
            keywords: "cafeina caffeine sleep suspend awake screen inhibitor"
        },
        {
            titleKey: "eco_mode",
            section: "gaming",
            keywords: "eco ahorro power saver battery bateria energia"
        },
        {
            titleKey: "power_profile",
            section: "gaming",
            keywords: "rendimiento performance balanced equilibrado power profile cpu"
        },
        {
            titleKey: "pointer_accel",
            section: "gaming",
            keywords: "raton mouse flat adaptive fps accel pointer gaming"
        },
        {
            titleKey: "keyboard_layout",
            section: "input_dev",
            keywords: "teclado keyboard clavier layout latam es us br xkb"
        },
        {
            titleKey: "ui_language",
            section: "input_dev",
            keywords: "idioma language langue espanol english portugues francais i18n"
        },
        {
            titleKey: "hub_default_apps_title",
            section: "input_dev",
            keywords: "welcome onboarding asistente archivos files dolphin thunar nautilus terminal kitty alacritty ghostty default apps"
        },
        {
            titleKey: "installed_themes",
            section: "appearance",
            keywords: "temas themes wallpaper fondos galeria theme studio"
        },
        {
            titleKey: "bar_layout_title",
            section: "appearance",
            keywords: "barra bar panel top left right superior izquierda derecha islas full glass minimal pill dock"
        },
        {
            titleKey: "apps_integration_title",
            section: "appearance",
            keywords: "apps aplicaciones gtk qt btop neovim zed helix kitty alacritty ghostty vscode sync"
        },
        {
            titleKey: "sound_title",
            section: "dashboard",
            keywords: "sonido sound audio efectos pipewire pw-play mute chime"
        },
        {
            titleKey: "widgets_title",
            section: "widgets",
            keywords: "widgets escritorio desktop reloj clock pet mascota gif webp patrol patrulla cpu gpu"
        },
        {
            titleKey: "widget_style_title",
            section: "widgets",
            keywords: "estilo style superficie surface medidores gauge radial linear halo glow tema theme"
        },
        {
            titleKey: "weather_widget_title",
            section: "widgets",
            keywords: "clima weather tiempo pronostico ciudad temperatura"
        },
        {
            titleKey: "notes_widget_title",
            section: "widgets",
            keywords: "notas notes checklist tareas todo recordatorio"
        },
        {
            titleKey: "brightness",
            section: "display",
            keywords: "brillo brightness luminosite monitor resolucion display"
        },
        {
            titleKey: "session_actions",
            section: "power",
            keywords: "energia power bloquear lock suspender reiniciar apagar reboot poweroff atajos shortcuts"
        },
        {
            titleKey: "nav_account",
            section: "account",
            keywords: "cuenta account perfil profile avatar foto gif webp contrasena password pam seguridad security huella fido2 face"
        },
        {
            titleKey: "terminal_fetch.title",
            section: "input_dev",
            keywords: "terminal fetch fastfetch aetherfetch zsh bash fish kitty ghostty wezterm foot alacritty konsole hook startup"
        },
        {
            titleKey: "launcher_gallery_title",
            section: "appearance",
            keywords: "launcher lanzador clasico classic spotlight categorias categories dock smart-list lista inteligente carrusel carousel compact compacta modular diseno layout"
        }
]

function sourceForSection(sectionId) {
    const target = String(sectionId || "dashboard")
    for (let i = 0; i < SECTIONS.length; i++) {
        if (SECTIONS[i].id === target) {
            return SECTIONS[i].source
        }
    }
    return SECTIONS[0].source
}

function filterCatalog(query, translateFn) {
    const q = String(query || "").trim().toLowerCase()
    if (q.length === 0) {
        return []
    }
    const results = []
    for (let i = 0; i < SEARCH_CATALOG.length; i++) {
        const entry = SEARCH_CATALOG[i]
        const translated = translateFn(entry.titleKey)
        if (translated.toLowerCase().indexOf(q) !== -1 || entry.keywords.indexOf(q) !== -1) {
            results.push({ title: translated, section: entry.section })
        }
    }
    return results
}

pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import "LockscreenI18n.js" as LockscreenI18n

Item {
    id: lockState

    signal authFailureRecorded(int count, int backoffMs)
    signal authSuccessAcknowledged()

    property string themeId: "evergreen"
    property string themeMode: "dark"
    property color primary: "#34d399"
    property color secondary: "#38bdf8"
    property color tertiary: "#a78bfa"
    property int geometryRounding: 16
    property var wallpapers: ({})
    property string fallbackWallpaper: ""
    property string resolvedPetAsset: ""
    property string resolvedClockQuote: ""
    property string clockFormat: "hour24"
    property var weather: null
    property int unreadNotifications: 0
    property string keyboardLayout: "latam"
    property var availableLayouts: ["latam", "es", "us", "de", "br", "fr"]
    property string uiLanguage: "es-419"
    readonly property string i18nLangDir: {
        const fromEnv = Quickshell.env("AETHER_I18N_LANG_DIR") || ""
        if (fromEnv.length > 0) {
            return fromEnv
        }
        return LockscreenI18n.fallbackLangDir(String(Quickshell.shellDir || ""))
    }
    property var localeDict: ({})
    property var localeDate: null
    property int localeRevision: 0
    property int effectiveMotionMs: 350
    property string username: Quickshell.env("USER") || "linux"
    property string displayName: ""
    property string avatarPath: ""
    property string avatarStaticPath: ""
    property bool avatarIsAnimated: false
    property string avatarRingStyle: "accent_ring"
    property bool showAvatarOnLockscreen: true
    property int failedAttempts: 0
    property double lastFailedUnix: 0
    property int backoffRemainingMs: 0
    property int backoffTotalMs: 0
    property bool fingerprintAvailable: false
    property bool fido2Available: false
    property string activeAuthProvider: "password"
    property string lastAuthHint: ""
    property bool capsLockOn: false
    property bool numLockOn: false
    property bool readySent: false

    readonly property bool isLight: lockState.themeMode === "light"
    readonly property bool isPixelArtTheme: {
        const id = String(lockState.themeId || "").toLowerCase()
        return id.startsWith("pixel-") || id === "gameboy-sage" || id === "cyber-bit"
    }
    readonly property color surfaceBase: lockState.isLight ? "#f4f6fa" : "#0b0f14"
    readonly property color glassTop: lockState.isLight
        ? Qt.rgba(0.99, 0.99, 1.0, 0.78)
        : Qt.rgba(0.08, 0.11, 0.16, 0.70)
    readonly property color glassBottom: lockState.isLight
        ? Qt.rgba(0.93, 0.95, 0.98, 0.86)
        : Qt.rgba(0.05, 0.07, 0.11, 0.82)
    readonly property color pillBg: lockState.isLight
        ? Qt.rgba(0.98, 0.99, 1.0, 0.72)
        : Qt.rgba(0.07, 0.10, 0.15, 0.62)
    readonly property color glassBorder: lockState.isLight
        ? Qt.rgba(0.10, 0.14, 0.20, 0.16)
        : Qt.rgba(1.0, 1.0, 1.0, 0.16)
    readonly property color specularTop: lockState.isLight
        ? Qt.rgba(1.0, 1.0, 1.0, 0.82)
        : Qt.rgba(1.0, 1.0, 1.0, 0.22)
    readonly property color surfaceText: lockState.isLight ? "#0f172a" : "#f8fafc"
    readonly property color mutedText: lockState.isLight ? "#475569" : "#94a3b8"
    readonly property color scrimCenter: lockState.isLight
        ? Qt.rgba(0.96, 0.97, 0.99, 0.22)
        : Qt.rgba(0.02, 0.04, 0.08, 0.28)
    readonly property color scrimOuter: lockState.isLight
        ? Qt.rgba(0.86, 0.90, 0.95, 0.62)
        : Qt.rgba(0.01, 0.02, 0.05, 0.72)
    readonly property color dangerColor: lockState.isLight ? "#dc2626" : "#f87171"
    readonly property color warningColor: lockState.isLight ? "#d97706" : "#fbbf24"
    readonly property color inputFill: lockState.isLight
        ? Qt.rgba(0.06, 0.09, 0.14, 0.06)
        : Qt.rgba(1.0, 1.0, 1.0, 0.07)
    readonly property bool inBackoff: lockState.backoffRemainingMs > 0
    readonly property real backoffProgress: lockState.backoffTotalMs > 0
        ? Math.max(0.0, Math.min(1.0, lockState.backoffRemainingMs / lockState.backoffTotalMs))
        : 0.0

    readonly property string runtimeDir: Quickshell.env("XDG_RUNTIME_DIR") || ""
    readonly property string socketPath: {
        const override = Quickshell.env("AETHER_SOCKET") || ""
        if (override.length > 0) {
            return override
        }
        return lockState.runtimeDir.length > 0 ? (lockState.runtimeDir + "/aether/aether.sock") : ""
    }
    readonly property string stateFilePath: {
        const override = Quickshell.env("AETHER_LOCKSCREEN_STATE") || ""
        if (override.length > 0) {
            return override
        }
        return lockState.runtimeDir.length > 0 ? (lockState.runtimeDir + "/aether/lockscreen_state.json") : ""
    }

    function toFileUrl(rawPath) {
        const s = String(rawPath || "").trim()
        if (s.length === 0) {
            return ""
        }
        if (s.startsWith("file://") || s.startsWith("qrc:/")) {
            return s
        }
        return "file://" + s
    }

    function wallpaperUrlForMonitor(monitorName) {
        const map = lockState.wallpapers
        if (map && monitorName && monitorName.length > 0 && map[monitorName]) {
            return lockState.toFileUrl(map[monitorName])
        }
        return lockState.toFileUrl(lockState.fallbackWallpaper)
    }

    function applyLocaleJson(rawText) {
        if (!rawText || rawText.length === 0) {
            return false
        }
        try {
            const parsed = JSON.parse(rawText)
            if (!parsed || typeof parsed !== "object" || !parsed.strings || !parsed.date) {
                return false
            }
            lockState.localeDict = parsed.strings
            lockState.localeDate = parsed.date
            lockState.localeRevision = lockState.localeRevision + 1
            return true
        } catch (_err) {
            return false
        }
    }

    function t(key) {
        const rev = lockState.localeRevision
        if (rev < 0) {
            return String(key)
        }
        return LockscreenI18n.translateFromDict(lockState.localeDict, key)
    }

    function formatDateLong(dateObj) {
        const rev = lockState.localeRevision
        if (rev < 0) {
            return ""
        }
        return LockscreenI18n.formatDateLong(lockState.localeDate, dateObj)
    }

    function greetingForHour(hour) {
        const lang = lockState.uiLanguage
        const isMorning = hour >= 5 && hour < 12
        const isAfternoon = hour >= 12 && hour < 19
        if (lang === "en") return isMorning ? "Good morning" : (isAfternoon ? "Good afternoon" : "Good evening")
        if (lang === "de") return isMorning ? "Guten Morgen" : (isAfternoon ? "Guten Tag" : "Guten Abend")
        if (lang === "pt") return isMorning ? "Bom dia" : (isAfternoon ? "Boa tarde" : "Boa noite")
        if (lang === "fr") return isMorning ? "Bonjour" : (isAfternoon ? "Bon après-midi" : "Bonsoir")
        if (lang === "it") return isMorning ? "Buongiorno" : (isAfternoon ? "Buon pomeriggio" : "Buonasera")
        if (lang === "qu") return isMorning ? "Allin p'unchay" : (isAfternoon ? "Allin ch'isi" : "Allin tuta")
        return isMorning ? "Buenos días" : (isAfternoon ? "Buenas tardes" : "Buenas noches")
    }

    function unreadNotificationsLabel(count) {
        const n = Math.max(0, Number(count || 0))
        const lang = lockState.uiLanguage
        if (lang === "en") return n === 1 ? "1 new notification" : (n + " new notifications")
        if (lang === "de") return n === 1 ? "1 neue Benachrichtigung" : (n + " neue Benachrichtigungen")
        if (lang === "pt") return n === 1 ? "1 nova notificação" : (n + " novas notificações")
        if (lang === "fr") return n === 1 ? "1 nouvelle notification" : (n + " nouvelles notifications")
        if (lang === "it") return n === 1 ? "1 nuova notifica" : (n + " nuove notifiche")
        if (lang === "qu") return n + " musuq willakuykuna"
        return n === 1 ? "1 notificación nueva" : (n + " notificaciones nuevas")
    }

    function failedAttemptsLabel(count) {
        const n = Math.max(0, Number(count || 0))
        const lang = lockState.uiLanguage
        if (lang === "en") return n === 1 ? "1 failed attempt" : (n + " failed attempts")
        if (lang === "de") return n === 1 ? "1 Fehlversuch" : (n + " Fehlversuche")
        if (lang === "pt") return n === 1 ? "1 tentativa falha" : (n + " tentativas falhas")
        if (lang === "fr") return n === 1 ? "1 échec" : (n + " échecs")
        if (lang === "it") return n === 1 ? "1 tentativo fallito" : (n + " tentativi falliti")
        if (lang === "qu") return n + " pantasqa yaykuy"
        return n === 1 ? "1 intento fallido" : (n + " intentos fallidos")
    }

    function passwordPlaceholder() {
        const lang = lockState.uiLanguage
        if (lang === "en") return "Enter password"
        if (lang === "de") return "Passwort eingeben"
        if (lang === "pt") return "Digite a senha"
        if (lang === "fr") return "Mot de passe"
        if (lang === "it") return "Inserisci password"
        if (lang === "qu") return "Yaykuna simi"
        return "Contraseña"
    }

    function authFailedMessage() {
        const lang = lockState.uiLanguage
        if (lang === "en") return "Incorrect password"
        if (lang === "de") return "Falsches Passwort"
        if (lang === "pt") return "Senha incorreta"
        if (lang === "fr") return "Mot de passe incorrect"
        if (lang === "it") return "Password errata"
        if (lang === "qu") return "Mana allin yaykuna simi"
        return "Contraseña incorrecta"
    }

    function backoffMessage(secs) {
        const lang = lockState.uiLanguage
        if (lang === "en") return "Try again in " + secs + "s"
        if (lang === "de") return "Warten: " + secs + "s"
        if (lang === "pt") return "Aguarde " + secs + "s"
        if (lang === "fr") return "Patientez " + secs + "s"
        if (lang === "it") return "Attendi " + secs + "s"
        if (lang === "qu") return "Suyay " + secs + "s"
        return "Reintenta en " + secs + "s"
    }

    function powerLabel(verb) {
        const lang = lockState.uiLanguage
        if (verb === "suspend") {
            if (lang === "en") return "Sleep"
            if (lang === "de") return "Ruhe"
            if (lang === "fr") return "Veille"
            if (lang === "it") return "Sospendi"
            if (lang === "qu") return "Puñuy"
            return "Suspender"
        }
        if (verb === "reboot") {
            if (lang === "en") return "Reboot"
            if (lang === "de") return "Neustart"
            if (lang === "fr") return "Redémarrer"
            if (lang === "it") return "Riavvia"
            if (lang === "qu") return "Qallarichiy"
            return "Reiniciar"
        }
        if (lang === "en") return "Power"
        if (lang === "de") return "Aus"
        if (lang === "pt") return "Desligar"
        if (lang === "fr") return "Éteindre"
        if (lang === "it") return "Spegni"
        if (lang === "qu") return "Wañuchiy"
        return "Apagar"
    }

    function mediaStatusLabel(isPlaying) {
        const lang = lockState.uiLanguage
        if (isPlaying) {
            if (lang === "en") return "Playing"
            if (lang === "de") return "Wiedergabe"
            if (lang === "pt") return "Reproduzindo"
            if (lang === "fr") return "Lecture"
            if (lang === "it") return "In riproduzione"
            if (lang === "qu") return "Takichkan"
            return "Reproduciendo"
        }
        if (lang === "en") return "Paused"
        if (lang === "de") return "Pausiert"
        if (lang === "pt") return "Pausado"
        if (lang === "fr") return "En pause"
        if (lang === "it") return "In pausa"
        if (lang === "qu") return "Samarisqa"
        return "En pausa"
    }

    function capsLockWarningLabel() {
        const lang = lockState.uiLanguage
        if (lang === "en") return "Caps Lock is on"
        if (lang === "de") return "Feststelltaste aktiv"
        if (lang === "pt") return "Caps Lock ativado"
        if (lang === "fr") return "Verr. Maj activé"
        if (lang === "it") return "Bloc Maiusc attivo"
        if (lang === "qu") return "Hatun qillqa kichasqa"
        return "Bloq Mayús activado"
    }

    function applyPublicPayload(p) {
        if (!p || typeof p !== "object") {
            return
        }
        if (p.theme_id) lockState.themeId = String(p.theme_id)
        if (p.mode) lockState.themeMode = String(p.mode)
        if (p.primary) lockState.primary = String(p.primary)
        if (p.secondary) lockState.secondary = String(p.secondary)
        if (p.tertiary) lockState.tertiary = String(p.tertiary)
        if (p.geometry_rounding !== undefined) lockState.geometryRounding = Number(p.geometry_rounding)
        if (p.wallpapers && typeof p.wallpapers === "object") lockState.wallpapers = p.wallpapers
        if (p.fallback_wallpaper !== undefined) lockState.fallbackWallpaper = String(p.fallback_wallpaper || "")
        if (p.resolved_pet_asset !== undefined) lockState.resolvedPetAsset = String(p.resolved_pet_asset || "")
        if (p.resolved_clock_quote !== undefined) lockState.resolvedClockQuote = String(p.resolved_clock_quote || "")
        if (p.clock_format) lockState.clockFormat = String(p.clock_format)
        if (p.weather !== undefined) lockState.weather = p.weather
        if (p.unread_notifications !== undefined) lockState.unreadNotifications = Math.max(0, Number(p.unread_notifications || 0))
        if (p.keyboard_layout) lockState.keyboardLayout = String(p.keyboard_layout)
        if (Array.isArray(p.available_layouts) && p.available_layouts.length > 0) {
            lockState.availableLayouts = p.available_layouts
        }
        if (p.ui_language) lockState.uiLanguage = String(p.ui_language)
        if (p.effective_motion_ms !== undefined) lockState.effectiveMotionMs = Math.max(0, Number(p.effective_motion_ms || 0))
        if (p.username && String(p.username).length > 0) lockState.username = String(p.username)
        if (p.auth_failures && typeof p.auth_failures === "object") {
            lockState.failedAttempts = Math.max(0, Number(p.auth_failures.count || 0))
            lockState.lastFailedUnix = Number(p.auth_failures.last_failed_unix || 0)
        }
        if (p.backoff_remaining_ms !== undefined) {
            const ms = Math.max(0, Number(p.backoff_remaining_ms || 0))
            lockState.backoffRemainingMs = ms
            lockState.backoffTotalMs = ms > 0 ? Math.max(lockState.backoffTotalMs, ms) : 0
        }
        if (p.auth_factors && typeof p.auth_factors === "object") {
            lockState.fingerprintAvailable = Boolean(p.auth_factors.fingerprint_available)
            lockState.fido2Available = Boolean(p.auth_factors.fido2_available)
            lockState.activeAuthProvider = String(p.auth_factors.active_auth_provider || "password")
            lockState.lastAuthHint = String(p.auth_factors.last_auth_hint || "")
        }
        if (p.display_name !== undefined) lockState.displayName = String(p.display_name || "")
        if (p.avatar_path !== undefined) lockState.avatarPath = String(p.avatar_path || "")
        if (p.avatar_static_path !== undefined) lockState.avatarStaticPath = String(p.avatar_static_path || "")
        if (p.avatar_is_animated !== undefined) lockState.avatarIsAnimated = Boolean(p.avatar_is_animated)
        if (p.avatar_ring_style) lockState.avatarRingStyle = String(p.avatar_ring_style)
        if (p.show_avatar_on_lockscreen !== undefined) lockState.showAvatarOnLockscreen = Boolean(p.show_avatar_on_lockscreen)
    }

    function authFactorLabel(kind) {
        const key = kind === "fido2" ? "lock_auth_fido2" : "lock_auth_fingerprint"
        if (lockState.localeDict && lockState.localeDict[key] !== undefined) {
            return String(lockState.localeDict[key])
        }
        return kind === "fido2" ? "FIDO2" : "Touch"
    }

    function sendCommand(cmd) {
        if (!ipcSocket.connected) {
            return false
        }
        const frame = JSON.stringify({ protocol_version: 1, command: cmd }) + "\n"
        ipcSocket.write(frame)
        ipcSocket.flush()
        return true
    }

    function notifyReady() {
        if (!lockState.readySent && lockState.sendCommand({ type: "lockscreen_ready" })) {
            lockState.readySent = true
        }
    }

    function recordAuthFailure() {
        if (!lockState.sendCommand({ type: "record_lock_auth_failure" })) {
            lockState.failedAttempts += 1
            const schedule = [0, 0, 2000, 5000, 10000, 30000]
            const idx = Math.min(schedule.length - 1, Math.max(0, lockState.failedAttempts - 1))
            const ms = schedule[idx]
            lockState.backoffRemainingMs = ms
            lockState.backoffTotalMs = ms
            lockState.authFailureRecorded(lockState.failedAttempts, ms)
        }
    }

    function recordAuthSuccess() {
        lockState.backoffRemainingMs = 0
        lockState.backoffTotalMs = 0
        lockState.sendCommand({ type: "record_lock_auth_success" })
    }

    function cycleKeyboardLayout() {
        const list = lockState.availableLayouts
        if (!Array.isArray(list) || list.length < 2) {
            return
        }
        let idx = 0
        for (let i = 0; i < list.length; i++) {
            if (String(list[i]) === lockState.keyboardLayout) {
                idx = i
                break
            }
        }
        const nextLayout = String(list[(idx + 1) % list.length])
        lockState.keyboardLayout = nextLayout
        lockState.sendCommand({ type: "set_keyboard_layout", layout: nextLayout })
    }

    function refreshLockIndicators() {
        if (!ledProbeProc.running) {
            ledProbeProc.running = true
        }
    }

    function handleIncomingFrame(line) {
        const trimmed = String(line || "").trim()
        if (trimmed.length === 0) {
            return
        }
        try {
            const msg = JSON.parse(trimmed)
            const payload = msg && msg.payload ? msg.payload : null
            if (!payload) {
                return
            }
            if (payload.type === "lockscreen_snapshot" && payload.payload) {
                lockState.applyPublicPayload(payload.payload)
            } else if (payload.type === "lock_auth_status") {
                const count = payload.auth_failures ? Number(payload.auth_failures.count || 0) : lockState.failedAttempts
                const ms = Math.max(0, Number(payload.backoff_remaining_ms || 0))
                lockState.failedAttempts = count
                lockState.lastFailedUnix = payload.auth_failures ? Number(payload.auth_failures.last_failed_unix || 0) : 0
                lockState.backoffRemainingMs = ms
                lockState.backoffTotalMs = ms
                lockState.authFailureRecorded(count, ms)
            } else if (payload.type === "keyboard_layout_changed" && payload.layout) {
                lockState.keyboardLayout = String(payload.layout)
            } else if (payload.type === "weather_updated" && payload.weather) {
                lockState.weather = payload.weather
            } else if (payload.type === "notification_history_updated") {
                lockState.unreadNotifications = Math.max(0, Number(payload.unread_count || 0))
            } else if (payload.type === "session_unlocked") {
                lockState.authSuccessAcknowledged()
            }
        } catch (err) {
        }
    }

    FileView {
        id: localeFileView
        path: LockscreenI18n.localeFilePath(lockState.i18nLangDir, lockState.uiLanguage)
        blockLoading: true
        onLoaded: {
            lockState.applyLocaleJson(localeFileView.text())
        }
    }

    FileView {
        id: stateFileView
        path: lockState.stateFilePath
        blockLoading: true
        onLoaded: {
            try {
                const parsed = JSON.parse(stateFileView.text())
                lockState.applyPublicPayload(parsed)
            } catch (err) {
            }
        }
    }

    Socket {
        id: ipcSocket
        path: lockState.socketPath
        connected: lockState.socketPath.length > 0

        onConnectedChanged: {
            if (ipcSocket.connected) {
                lockState.notifyReady()
                lockState.sendCommand({ type: "get_lockscreen_snapshot" })
            }
        }

        parser: SplitParser {
            onRead: function (data) {
                lockState.handleIncomingFrame(data)
            }
        }
    }

    Process {
        id: ledProbeProc
        running: false
        command: [
            "sh",
            "-c",
            "c=0; n=0; for f in /sys/class/leds/*::capslock/brightness; do [ -r \"$f\" ] && [ \"$(cat \"$f\")\" = \"1\" ] && c=1; done; for f in /sys/class/leds/*::numlock/brightness; do [ -r \"$f\" ] && [ \"$(cat \"$f\")\" = \"1\" ] && n=1; done; printf '%s %s\\n' \"$c\" \"$n\""
        ]
        stdout: StdioCollector {
            onStreamFinished: {
                const parts = text.trim().split(/\s+/)
                if (parts.length >= 2) {
                    lockState.capsLockOn = parts[0] === "1"
                    lockState.numLockOn = parts[1] === "1"
                }
            }
        }
    }

    Timer {
        id: backoffTicker
        interval: 100
        repeat: true
        running: lockState.backoffRemainingMs > 0
        onTriggered: {
            const next = Math.max(0, lockState.backoffRemainingMs - 100)
            lockState.backoffRemainingMs = next
            if (next === 0) {
                lockState.backoffTotalMs = 0
            }
        }
    }

    Component.onCompleted: {
        if (lockState.localeRevision === 0) {
            lockState.applyLocaleJson(localeFileView.text())
        }
        lockState.refreshLockIndicators()
    }
}

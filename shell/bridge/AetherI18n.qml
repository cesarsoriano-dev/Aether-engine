pragma Singleton

import QtQuick
import Quickshell
import "i18n/locales.js" as Locales

// Scalable 8-language reactive localization singleton (es-419 / es-ES / qu / en / de / pt / fr / it).
// Switches the entire shell instantaneously when AetherBridge.uiLanguage changes (zero restart).
Singleton {
    id: i18n

    readonly property string lang: AetherBridge.uiLanguage || "es-419"

    function t(key) {
        return Locales.translate(i18n.lang, key)
    }

    function formatDateLong(dateObj) {
        return Locales.formatDateLong(i18n.lang, dateObj)
    }

    function formatBarDateTime(dateObj) {
        return Locales.formatBarDateTime(i18n.lang, dateObj)
    }
}

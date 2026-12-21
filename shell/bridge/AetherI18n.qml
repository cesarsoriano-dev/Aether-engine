pragma Singleton

import QtQuick
import Quickshell
import "i18n/locales.js" as Locales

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

pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "i18n/I18nRuntime.js" as I18nRuntime

Singleton {
    id: i18n

    readonly property string lang: AetherBridge.uiLanguage || I18nRuntime.DEFAULT_LANG
    readonly property string activeCode: I18nRuntime.normalizeLangCode(i18n.lang)
    readonly property bool isRtl: I18nRuntime.isRtlLanguage(i18n.activeCode)
    readonly property int textDirection: i18n.isRtl ? Qt.RightToLeft : Qt.LeftToRight
    readonly property string i18nBaseUrl: String(Qt.resolvedUrl("i18n/"))
    readonly property var availableLanguages: {
        const codes = I18nRuntime.FALLBACK_LANG_CODES
        const list = []
        for (let i = 0; i < codes.length; i++) {
            const code = String(codes[i])
            list.push({
                code: code,
                label: I18nRuntime.languageDisplayName(code)
            })
        }
        return list
    }

    function languageDisplayName(code) {
        return I18nRuntime.languageDisplayName(code)
    }

    property var activeDict: ({})
    property var activeDate: null
    property var fallbackDict: null
    property var fallbackDate: null
    property bool fallbackNeeded: false
    property int revision: 0

    function applyPrimaryJson(rawText) {
        if (!rawText || rawText.length === 0) {
            return false
        }
        try {
            const parsed = JSON.parse(rawText)
            if (!parsed || typeof parsed !== "object" || !parsed.strings || !parsed.date) {
                return false
            }
            i18n.activeDict = parsed.strings
            i18n.activeDate = parsed.date
            i18n.fallbackDict = null
            i18n.fallbackDate = null
            i18n.fallbackNeeded = false
            i18n.revision = i18n.revision + 1
            return true
        } catch (_err) {
            return false
        }
    }

    function applyFallbackJson(rawText) {
        if (!rawText || rawText.length === 0) {
            return
        }
        try {
            const parsed = JSON.parse(rawText)
            if (!parsed || typeof parsed !== "object" || !parsed.strings || !parsed.date) {
                return
            }
            i18n.fallbackDict = parsed.strings
            i18n.fallbackDate = parsed.date
            i18n.revision = i18n.revision + 1
        } catch (_err) {
        }
    }

    function activateFallback() {
        if (i18n.activeCode === I18nRuntime.DEFAULT_LANG) {
            return
        }
        i18n.fallbackNeeded = true
    }

    function t(key) {
        const rev = i18n.revision
        if (rev < 0) {
            return String(key)
        }
        return I18nRuntime.translateFromDict(i18n.activeDict, i18n.fallbackDict, key)
    }

    function formatDateLong(dateObj) {
        const rev = i18n.revision
        if (rev < 0) {
            return ""
        }
        const table = i18n.activeDate || i18n.fallbackDate
        return I18nRuntime.formatDateLong(table, dateObj)
    }

    function formatBarDateTime(dateObj) {
        const rev = i18n.revision
        if (rev < 0) {
            return ""
        }
        const table = i18n.activeDate || i18n.fallbackDate
        return I18nRuntime.formatBarDateTime(table, dateObj, AetherBridge.effectiveTimeFormat === "hour12")
    }

    function monthNameFull(monthIndex0) {
        const rev = i18n.revision
        if (rev < 0) {
            return ""
        }
        const table = i18n.activeDate || i18n.fallbackDate
        return I18nRuntime.monthNameFull(table, monthIndex0)
    }

    function monthNameShort(monthIndex0) {
        const rev = i18n.revision
        if (rev < 0) {
            return ""
        }
        const table = i18n.activeDate || i18n.fallbackDate
        return I18nRuntime.monthNameShort(table, monthIndex0)
    }

    function formatCompactDate(year, month1, day) {
        const rev = i18n.revision
        if (rev < 0) {
            return ""
        }
        const table = i18n.activeDate || i18n.fallbackDate
        return I18nRuntime.formatCompactDate(table, year, month1, day)
    }

    FileView {
        id: localeFileView
        path: I18nRuntime.localeFilePath(i18n.i18nBaseUrl, i18n.activeCode)
        blockLoading: true
        onLoaded: {
            if (!i18n.applyPrimaryJson(localeFileView.text())) {
                i18n.activeDict = ({})
                i18n.activeDate = null
                i18n.activateFallback()
                i18n.revision = i18n.revision + 1
            }
        }
        onLoadFailed: {
            i18n.activeDict = ({})
            i18n.activeDate = null
            i18n.activateFallback()
            i18n.revision = i18n.revision + 1
        }
    }

    FileView {
        id: fallbackFileView
        path: i18n.fallbackNeeded
            ? I18nRuntime.localeFilePath(i18n.i18nBaseUrl, I18nRuntime.DEFAULT_LANG)
            : ""
        blockLoading: true
        onLoaded: {
            i18n.applyFallbackJson(fallbackFileView.text())
        }
    }

    Component.onCompleted: {
        if (i18n.revision === 0) {
            i18n.applyPrimaryJson(localeFileView.text())
        }
    }
}

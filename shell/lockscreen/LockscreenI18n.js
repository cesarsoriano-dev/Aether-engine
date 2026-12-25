.pragma library

var DEFAULT_LANG = "es-419"

function normalizeLangCode(rawCode) {
    var raw = String(rawCode || "").trim()
    if (raw.length === 0) {
        return DEFAULT_LANG
    }
    var lower = raw.toLowerCase()
    if (lower === "es" || lower === "es-419" || lower === "es_latam" || lower === "es-latam") {
        return "es-419"
    }
    if (lower === "es-es" || lower === "es_es" || lower === "es_spain") {
        return "es-ES"
    }
    if (lower === "zh" || lower === "zh-cn" || lower === "zh_cn" || lower === "zh-hans") {
        return "zh-CN"
    }
    return raw
}

function stripTrailingSlashes(path) {
    var s = String(path || "").trim()
    while (s.length > 1 && s.charAt(s.length - 1) === "/") {
        s = s.slice(0, -1)
    }
    return s
}

function fallbackLangDir(shellDir) {
    var clean = stripTrailingSlashes(shellDir)
    if (clean.length === 0) {
        return ""
    }
    var suffix = "/lockscreen"
    if (clean.length > suffix.length && clean.slice(-suffix.length) === suffix) {
        return clean.slice(0, -suffix.length) + "/bridge/i18n/lang"
    }
    return clean + "/bridge/i18n/lang"
}

function localeFilePath(langDir, langCode) {
    var clean = stripTrailingSlashes(langDir)
    if (clean.length === 0) {
        return ""
    }
    return clean + "/" + normalizeLangCode(langCode) + ".json"
}

function formatDateLong(dateTable, dateObj) {
    if (!dateObj) {
        return ""
    }
    if (dateTable && dateTable.daysFull && dateTable.monthsFull) {
        var dayName = dateTable.daysFull[dateObj.getDay()] || ""
        var dayNum = dateObj.getDate()
        var monthName = dateTable.monthsFull[dateObj.getMonth()] || ""
        var prep = dateTable.prep !== undefined ? String(dateTable.prep) : " "
        return dayName + ", " + dayNum + prep + monthName
    }
    return Qt.formatDate(dateObj, "dddd, d MMMM")
}

function translateFromDict(activeDict, key) {
    if (activeDict && activeDict[key] !== undefined) {
        return String(activeDict[key])
    }
    return String(key)
}

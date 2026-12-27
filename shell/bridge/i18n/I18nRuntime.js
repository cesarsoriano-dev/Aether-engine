.pragma library

var DEFAULT_LANG = "es-419"
var FALLBACK_LANG_CODES = [
    "es-419", "es-ES", "qu", "en", "de", "pt", "fr", "it",
    "ja", "zh-CN", "ko", "ru", "pl", "tr", "ar"
]

var LANGUAGE_LABELS = {
    "es-419": "Español (LATAM)",
    "es-ES": "Español (España)",
    "qu": "Runasimi (Quechua)",
    "en": "English",
    "de": "Deutsch",
    "pt": "Português",
    "fr": "Français",
    "it": "Italiano",
    "ja": "日本語",
    "zh-CN": "简体中文",
    "ko": "한국어",
    "ru": "Русский",
    "pl": "Polski",
    "tr": "Türkçe",
    "ar": "العربية"
}

function languageDisplayName(code) {
    var normalized = normalizeLangCode(code)
    return LANGUAGE_LABELS[normalized] || normalized
}

function langDirectoryPath(baseUrl) {
    var base = urlToPath(baseUrl)
    if (base.length === 0) {
        return ""
    }
    if (base.charAt(base.length - 1) !== "/") {
        base += "/"
    }
    return base + "lang"
}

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
    if (lower === "zh" || lower === "zh-cn" || lower === "zh_cn" || lower === "zh-hans" || lower === "zh_hans" || lower === "zh-sg" || lower === "zh_sg") {
        return "zh-CN"
    }
    if (lower === "ja" || lower === "ja-jp" || lower === "ja_jp") {
        return "ja"
    }
    if (lower === "ko" || lower === "ko-kr" || lower === "ko_kr") {
        return "ko"
    }
    if (lower === "ru" || lower === "ru-ru" || lower === "ru_ru") {
        return "ru"
    }
    if (lower === "pl" || lower === "pl-pl" || lower === "pl_pl") {
        return "pl"
    }
    if (lower === "tr" || lower === "tr-tr" || lower === "tr_tr") {
        return "tr"
    }
    if (lower === "ar" || lower.indexOf("ar-") === 0 || lower.indexOf("ar_") === 0) {
        return "ar"
    }
    return raw
}

function isRtlLanguage(rawCode) {
    return normalizeLangCode(rawCode) === "ar"
}

function urlToPath(rawUrl) {
    var text = String(rawUrl || "")
    if (text.indexOf("file://") === 0) {
        return decodeURIComponent(text.slice(7))
    }
    return text
}

function localeFilePath(baseUrl, langCode) {
    var base = urlToPath(baseUrl)
    if (base.length === 0) {
        return ""
    }
    if (base.charAt(base.length - 1) !== "/") {
        base += "/"
    }
    return base + "lang/" + normalizeLangCode(langCode) + ".json"
}

function pad2(n) {
    return n < 10 ? ("0" + n) : String(n)
}

function formatDateLong(dateTable, dateObj) {
    if (!dateObj || !dateTable || !dateTable.daysFull || !dateTable.monthsFull) {
        return ""
    }
    var dayName = dateTable.daysFull[dateObj.getDay()] || ""
    var dayNum = dateObj.getDate()
    var monthName = dateTable.monthsFull[dateObj.getMonth()] || ""
    var prep = dateTable.prep !== undefined ? String(dateTable.prep) : " "
    return dayName + ", " + dayNum + prep + monthName
}

function formatClockTime(dateObj, use12h) {
    if (!dateObj) {
        return "\u2066--:--\u2069"
    }
    var h = dateObj.getHours()
    var mm = pad2(dateObj.getMinutes())
    if (use12h) {
        var suffix = h >= 12 ? "PM" : "AM"
        var h12 = h % 12
        if (h12 === 0) h12 = 12
        return "\u2066" + pad2(h12) + ":" + mm + " " + suffix + "\u2069"
    }
    return "\u2066" + pad2(h) + ":" + mm + "\u2069"
}

function formatBarDateTime(dateTable, dateObj, use12h) {
    if (!dateObj || !dateTable || !dateTable.daysShort || !dateTable.monthsShort) {
        return ""
    }
    var dayShort = dateTable.daysShort[dateObj.getDay()] || ""
    var dayNum = pad2(dateObj.getDate())
    var monthShort = dateTable.monthsShort[dateObj.getMonth()] || ""
    return dayShort + " " + dayNum + " " + monthShort + "  " + formatClockTime(dateObj, Boolean(use12h))
}

function monthNameFull(dateTable, monthIndex0) {
    if (!dateTable || !dateTable.monthsFull) {
        return ""
    }
    var idx = Number(monthIndex0)
    if (isNaN(idx) || idx < 0 || idx > 11) {
        return ""
    }
    var raw = String(dateTable.monthsFull[idx] || "")
    if (raw.length === 0) {
        return ""
    }
    return raw.charAt(0).toUpperCase() + raw.slice(1)
}

function monthNameShort(dateTable, monthIndex0) {
    if (!dateTable || !dateTable.monthsShort) {
        return ""
    }
    var idx = Number(monthIndex0)
    if (isNaN(idx) || idx < 0 || idx > 11) {
        return ""
    }
    return String(dateTable.monthsShort[idx] || "")
}

function formatCompactDate(dateTable, year, month1, day) {
    var mShort = monthNameShort(dateTable, Number(month1) - 1)
    if (mShort.length === 0) {
        return String(year) + "-" + pad2(Number(month1)) + "-" + pad2(Number(day))
    }
    return pad2(Number(day)) + " " + mShort.toUpperCase() + " " + String(year)
}

function translateFromDict(activeDict, fallbackDict, key) {
    if (activeDict && activeDict[key] !== undefined) {
        return String(activeDict[key])
    }
    if (fallbackDict && fallbackDict[key] !== undefined) {
        return String(fallbackDict[key])
    }
    return String(key)
}

.pragma library

var MIN_YEAR = 1900
var MAX_YEAR = 2100

function clampYear(year) {
    var y = Math.round(Number(year))
    if (isNaN(y)) {
        return 2026
    }
    if (y < MIN_YEAR) {
        return MIN_YEAR
    }
    if (y > MAX_YEAR) {
        return MAX_YEAR
    }
    return y
}

function isLeapYear(year) {
    var y = Math.floor(Number(year))
    return (y % 4 === 0 && y % 100 !== 0) || (y % 400 === 0)
}

function daysInMonth(year, month1) {
    var m = Math.floor(Number(month1))
    if (m === 1 || m === 3 || m === 5 || m === 7 || m === 8 || m === 10 || m === 12) {
        return 31
    }
    if (m === 4 || m === 6 || m === 9 || m === 11) {
        return 30
    }
    if (m === 2) {
        return isLeapYear(year) ? 29 : 28
    }
    return 0
}

function daysFromCivil(year, month1, day) {
    var y = Math.floor(Number(year)) - (month1 <= 2 ? 1 : 0)
    var era = Math.floor((y >= 0 ? y : y - 399) / 400)
    var yoe = y - era * 400
    var m = Math.floor(Number(month1))
    var d = Math.floor(Number(day))
    var doy = Math.floor((153 * (m > 2 ? m - 3 : m + 9) + 2) / 5) + d - 1
    var doe = yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy
    return era * 146097 + doe - 719468
}

function isoWeekday(year, month1, day) {
    var days = daysFromCivil(year, month1, day)
    var rem = (days + 3) % 7
    if (rem < 0) {
        rem += 7
    }
    return rem + 1
}

function pad2(n) {
    var v = Math.floor(Number(n))
    return v < 10 ? ("0" + v) : String(v)
}

function pad4(n) {
    var s = String(Math.floor(Number(n)))
    while (s.length < 4) {
        s = "0" + s
    }
    return s
}

function formatIsoDate(year, month1, day) {
    return pad4(year) + "-" + pad2(month1) + "-" + pad2(day)
}

function parseIsoDate(raw) {
    var text = String(raw || "").trim()
    if (text.length !== 10 || text.charAt(4) !== "-" || text.charAt(7) !== "-") {
        return null
    }
    var y = parseInt(text.slice(0, 4), 10)
    var m = parseInt(text.slice(5, 7), 10)
    var d = parseInt(text.slice(8, 10), 10)
    if (isNaN(y) || isNaN(m) || isNaN(d)) {
        return null
    }
    if (y < MIN_YEAR || y > MAX_YEAR || m < 1 || m > 12) {
        return null
    }
    var maxD = daysInMonth(y, m)
    if (d < 1 || d > maxD) {
        return null
    }
    return { year: y, month: m, day: d }
}

function dateObjToIso(dateObj) {
    var d = dateObj || new Date()
    return formatIsoDate(clampYear(d.getFullYear()), d.getMonth() + 1, d.getDate())
}

function shiftMonth(year, month1, delta) {
    var safeY = clampYear(year)
    var safeM = Math.max(1, Math.min(12, Math.floor(Number(month1) || 1)))
    var total = safeY * 12 + (safeM - 1) + Math.round(Number(delta) || 0)
    var minTotal = MIN_YEAR * 12
    var maxTotal = MAX_YEAR * 12 + 11
    if (total < minTotal) {
        total = minTotal
    }
    if (total > maxTotal) {
        total = maxTotal
    }
    return {
        year: Math.floor(total / 12),
        month: (total % 12) + 1
    }
}

function decadeRange(year) {
    var y = clampYear(year)
    var start = Math.floor(y / 10) * 10
    var end = Math.min(MAX_YEAR, start + 9)
    var years = []
    for (var cur = start; cur <= end; cur++) {
        years.push(cur)
    }
    return {
        start: start,
        end: end,
        years: years
    }
}

function quickYearStrip(year) {
    var y = clampYear(year)
    var start = y - 2
    if (start < MIN_YEAR) {
        start = MIN_YEAR
    }
    if (start + 4 > MAX_YEAR) {
        start = MAX_YEAR - 4
    }
    var list = []
    for (var i = 0; i < 5; i++) {
        list.push(start + i)
    }
    return list
}

function extractTags(text) {
    var raw = String(text || "")
    var parts = raw.split(/\s+/)
    var seen = {}
    var out = []
    for (var i = 0; i < parts.length; i++) {
        var token = parts[i]
        if (token && token.charAt(0) === "#" && token.length > 1) {
            var cleaned = ""
            for (var c = 1; c < token.length; c++) {
                var ch = token.charAt(c)
                if (/[A-Za-z0-9_-]/.test(ch)) {
                    cleaned += ch.toLowerCase()
                } else {
                    break
                }
            }
            if (cleaned.length > 0) {
                var tag = "#" + cleaned
                if (!seen[tag]) {
                    seen[tag] = true
                    out.push(tag)
                }
            }
        }
    }
    out.sort()
    return out
}

function buildDateMarkersMap(calendarEvents, quickNotes, icsEvents) {
    var map = {}
    var ensure = function (iso) {
        if (!map[iso]) {
            map[iso] = {
                hasEvent: false,
                hasNote: false,
                hasIcs: false,
                primaryTag: "",
                count: 0
            }
        }
        return map[iso]
    }

    var events = Array.isArray(calendarEvents) ? calendarEvents : []
    for (var i = 0; i < events.length; i++) {
        var ev = events[i]
        if (ev && typeof ev.date === "string" && ev.date.length === 10) {
            var slot = ensure(ev.date)
            slot.hasEvent = true
            slot.count += 1
            if (slot.primaryTag.length === 0) {
                slot.primaryTag = String(ev.accent_tag || "primary")
            }
        }
    }

    var icsList = Array.isArray(icsEvents) ? icsEvents : []
    for (var k = 0; k < icsList.length; k++) {
        var ics = icsList[k]
        if (ics && typeof ics.date === "string" && ics.date.length === 10) {
            var icsSlot = ensure(ics.date)
            icsSlot.hasIcs = true
            icsSlot.count += 1
            if (icsSlot.primaryTag.length === 0) {
                icsSlot.primaryTag = "secondary"
            }
        }
    }

    var notes = Array.isArray(quickNotes) ? quickNotes : []
    for (var j = 0; j < notes.length; j++) {
        var n = notes[j]
        if (n && typeof n.date === "string" && n.date.length === 10) {
            var nSlot = ensure(n.date)
            nSlot.hasNote = true
            nSlot.count += 1
            if (nSlot.primaryTag.length === 0) {
                nSlot.primaryTag = "tertiary"
            }
        }
    }

    return map
}

function buildMonthCells(year, month1, sundayFirst, todayIso, selectedIso, markersMap) {
    var safeY = clampYear(year)
    var safeM = Math.max(1, Math.min(12, Math.floor(Number(month1) || 1)))
    var firstIso = isoWeekday(safeY, safeM, 1)
    var leadDays = sundayFirst ? (firstIso % 7) : (firstIso - 1)
    var prevY = safeM <= 1 ? (safeY - 1) : safeY
    var prevM = safeM <= 1 ? 12 : (safeM - 1)
    var prevDays = daysInMonth(prevY, prevM)
    var curDays = daysInMonth(safeY, safeM)
    var nextY = safeM >= 12 ? (safeY + 1) : safeY
    var nextM = safeM >= 12 ? 1 : (safeM + 1)
    var map = markersMap || {}
    var cells = []

    var pushCell = function (cy, cm, cd, inCur) {
        var validRange = cy >= MIN_YEAR && cy <= MAX_YEAR
        var iso = validRange ? formatIsoDate(cy, cm, cd) : ""
        var marker = iso.length > 0 && map[iso] ? map[iso] : null
        cells.push({
            year: cy,
            month: cm,
            day: cd,
            isoDate: iso,
            inCurrentMonth: inCur,
            selectable: validRange,
            isToday: validRange && iso === todayIso,
            isSelected: validRange && iso === selectedIso,
            hasEvent: marker ? marker.hasEvent : false,
            hasNote: marker ? marker.hasNote : false,
            hasIcs: marker ? marker.hasIcs : false,
            primaryTag: marker ? marker.primaryTag : "",
            count: marker ? marker.count : 0
        })
    }

    for (var p = 0; p < leadDays; p++) {
        var pd = prevDays - leadDays + p + 1
        pushCell(prevY, prevM, pd, false)
    }
    for (var d = 1; d <= curDays; d++) {
        pushCell(safeY, safeM, d, true)
    }
    var td = 1
    while (cells.length < 42) {
        pushCell(nextY, nextM, td, false)
        td += 1
    }
    return cells
}

function buildMiniMonthCells(year, month1, sundayFirst, todayIso, selectedIso, markersMap) {
    var safeY = clampYear(year)
    var safeM = Math.max(1, Math.min(12, Math.floor(Number(month1) || 1)))
    var firstIso = isoWeekday(safeY, safeM, 1)
    var leadDays = sundayFirst ? (firstIso % 7) : (firstIso - 1)
    var curDays = daysInMonth(safeY, safeM)
    var map = markersMap || {}
    var cells = []

    for (var p = 0; p < leadDays; p++) {
        cells.push({
            day: 0,
            isoDate: "",
            isToday: false,
            isSelected: false,
            hasMarker: false,
            primaryTag: ""
        })
    }
    for (var d = 1; d <= curDays; d++) {
        var iso = formatIsoDate(safeY, safeM, d)
        var marker = map[iso] || null
        cells.push({
            day: d,
            isoDate: iso,
            isToday: iso === todayIso,
            isSelected: iso === selectedIso,
            hasMarker: marker !== null && marker.count > 0,
            primaryTag: marker ? marker.primaryTag : ""
        })
    }
    while (cells.length < 42) {
        cells.push({
            day: 0,
            isoDate: "",
            isToday: false,
            isSelected: false,
            hasMarker: false,
            primaryTag: ""
        })
    }
    return cells
}

function buildDayAgenda(isoDate, calendarEvents, quickNotes, icsEvents, activeFilter) {
    var target = String(isoDate || "")
    var filter = String(activeFilter || "all").toLowerCase()
    var rawEvents = []
    var rawTasks = []
    var tagSeen = {}
    var customTags = []

    var collectTags = function (list) {
        for (var t = 0; t < list.length; t++) {
            var tg = list[t]
            if (!tagSeen[tg]) {
                tagSeen[tg] = true
                customTags.push(tg)
            }
        }
    }

    var events = Array.isArray(calendarEvents) ? calendarEvents : []
    for (var i = 0; i < events.length; i++) {
        var ev = events[i]
        if (ev && String(ev.date || "") === target) {
            var evTags = extractTags(ev.title)
            collectTags(evTags)
            rawEvents.push({
                id: Number(ev.id || 0),
                source: "event",
                editable: true,
                time: String(ev.time || ""),
                title: String(ev.title || ""),
                body: "",
                done: Boolean(ev.done),
                pinned: false,
                accentTag: String(ev.accent_tag || "primary"),
                tags: evTags,
                rawNote: null
            })
        }
    }

    var icsList = Array.isArray(icsEvents) ? icsEvents : []
    for (var k = 0; k < icsList.length; k++) {
        var ics = icsList[k]
        if (ics && String(ics.date || "") === target) {
            var icsTags = extractTags(ics.title)
            collectTags(icsTags)
            rawEvents.push({
                id: Number(ics.id || 0),
                source: "ics",
                editable: false,
                time: String(ics.time || ""),
                title: String(ics.title || ""),
                body: "",
                done: Boolean(ics.done),
                pinned: false,
                accentTag: "secondary",
                tags: icsTags,
                rawNote: null
            })
        }
    }

    var notes = Array.isArray(quickNotes) ? quickNotes : []
    for (var j = 0; j < notes.length; j++) {
        var n = notes[j]
        if (n && String(n.date || "") === target) {
            var nTags = extractTags(String(n.text || "") + " " + String(n.body || ""))
            collectTags(nTags)
            rawTasks.push({
                id: Number(n.id || 0),
                source: String(n.kind || "note") === "task" ? "task" : "note",
                editable: true,
                time: "",
                title: String(n.text || ""),
                body: String(n.body || ""),
                done: String(n.state || "open") === "completed",
                pinned: Boolean(n.pinned),
                accentTag: "tertiary",
                tags: nTags,
                rawNote: n
            })
        }
    }

    rawEvents.sort(function (a, b) {
        if ((a.time.length === 0) !== (b.time.length === 0)) {
            return a.time.length === 0 ? 1 : -1
        }
        if (a.time !== b.time) {
            return a.time < b.time ? -1 : 1
        }
        return a.title < b.title ? -1 : (a.title > b.title ? 1 : 0)
    })

    rawTasks.sort(function (a, b) {
        if (a.done !== b.done) {
            return a.done ? 1 : -1
        }
        if (a.pinned !== b.pinned) {
            return a.pinned ? -1 : 1
        }
        return a.title < b.title ? -1 : (a.title > b.title ? 1 : 0)
    })

    var matches = function (item) {
        if (filter === "all" || filter.length === 0) {
            return true
        }
        if (filter === "event") {
            return item.source === "event"
        }
        if (filter === "task") {
            return item.source === "task" || item.source === "note"
        }
        if (filter === "ics") {
            return item.source === "ics"
        }
        for (var idx = 0; idx < item.tags.length; idx++) {
            if (item.tags[idx] === filter) {
                return true
            }
        }
        return false
    }

    var filteredEvents = []
    for (var ei = 0; ei < rawEvents.length; ei++) {
        if (matches(rawEvents[ei])) {
            filteredEvents.push(rawEvents[ei])
        }
    }
    var filteredTasks = []
    for (var ti = 0; ti < rawTasks.length; ti++) {
        if (matches(rawTasks[ti])) {
            filteredTasks.push(rawTasks[ti])
        }
    }

    customTags.sort()
    var chips = [{ key: "all", kind: "builtin" }]
    if (rawEvents.some(function (x) { return x.source === "event" })) {
        chips.push({ key: "event", kind: "builtin" })
    }
    if (rawTasks.length > 0) {
        chips.push({ key: "task", kind: "builtin" })
    }
    if (rawEvents.some(function (x) { return x.source === "ics" })) {
        chips.push({ key: "ics", kind: "builtin" })
    }
    for (var ci = 0; ci < customTags.length; ci++) {
        chips.push({ key: customTags[ci], kind: "hashtag" })
    }

    return {
        events: filteredEvents,
        tasks: filteredTasks,
        chips: chips,
        totalCount: rawEvents.length + rawTasks.length,
        visibleCount: filteredEvents.length + filteredTasks.length
    }
}

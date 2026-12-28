.pragma library

var STYLE_TOKENS = [
    "classic",
    "spotlight",
    "categories",
    "dock",
    "smart-list",
    "carousel",
    "compact",
    "modular"
]

var CATEGORY_LIST = [
    { id: "all", icon: "\uf00a", titleKey: "cat_all" },
    { id: "favorites", icon: "\uf005", titleKey: "cat_favorites" },
    { id: "internet", icon: "\uf0ac", titleKey: "cat_internet" },
    { id: "work", icon: "\uf0b1", titleKey: "cat_work" },
    { id: "multimedia", icon: "\uf001", titleKey: "cat_multimedia" },
    { id: "graphics", icon: "\uf53f", titleKey: "cat_graphics" },
    { id: "games", icon: "\uf11b", titleKey: "cat_games" },
    { id: "system", icon: "\uf085", titleKey: "cat_system" },
    { id: "utilities", icon: "\uf0ad", titleKey: "cat_utilities" },
    { id: "other", icon: "\uf12e", titleKey: "cat_other" }
]

var CATEGORY_FALLBACK_ICONS = {
    internet: "internet-web-browser",
    work: "applications-development",
    multimedia: "applications-multimedia",
    graphics: "applications-graphics",
    games: "applications-games",
    system: "applications-system",
    utilities: "applications-utilities",
    other: "application-x-executable"
}

function normalizeStyle(raw) {
    var token = String(raw || "").trim().toLowerCase()
    if (token === "smartlist") {
        return "smart-list"
    }
    if (STYLE_TOKENS.indexOf(token) !== -1) {
        return token
    }
    return "classic"
}

function normalizeBlockSize(raw) {
    var token = String(raw || "").trim().toLowerCase()
    if (token === "compact" || token === "list" || token === "grid_2_col") {
        return token
    }
    return "compact"
}

var SPOTLIGHT_CATEGORY_IDS = [
    "all",
    "favorites",
    "internet",
    "work",
    "multimedia",
    "system",
    "utilities"
]

var SORT_ORDERS = [
    "name",
    "recent",
    "favorites"
]

function normalizeSortOrder(raw) {
    var token = String(raw || "").trim().toLowerCase()
    if (SORT_ORDERS.indexOf(token) !== -1) {
        return token
    }
    return "name"
}

function categoryTitleKey(categoryId) {
    var id = String(categoryId || "other")
    if (id === "recents") {
        return "launcher_sort_recent"
    }
    for (var i = 0; i < CATEGORY_LIST.length; i++) {
        if (CATEGORY_LIST[i].id === id) {
            return CATEGORY_LIST[i].titleKey
        }
    }
    return "cat_other"
}

function categoryIconName(categoryId) {
    var id = String(categoryId || "other")
    if (id === "recents") {
        return "\uf017"
    }
    for (var i = 0; i < CATEGORY_LIST.length; i++) {
        if (CATEGORY_LIST[i].id === id) {
            return CATEGORY_LIST[i].icon
        }
    }
    return "\uf12e"
}

function resolveStyleViewUrl(style) {
    var normalized = normalizeStyle(style)
    if (normalized === "spotlight") {
        return "views/LauncherSpotlightView.qml"
    }
    if (normalized === "compact") {
        return "views/LauncherCompactView.qml"
    }
    if (normalized === "smart-list") {
        return "views/LauncherSmartListView.qml"
    }
    if (normalized === "categories") {
        return "views/LauncherCategoriesView.qml"
    }
    if (normalized === "dock") {
        return "views/LauncherDockView.qml"
    }
    if (normalized === "carousel") {
        return "views/LauncherCarouselView.qml"
    }
    if (normalized === "modular") {
        return "views/LauncherModularView.qml"
    }
    return "views/LauncherClassicView.qml"
}

var MODULAR_BLOCK_IDS = [
    "favorites",
    "recents",
    "categories",
    "recommended",
    "system"
]

var MODULAR_BLOCK_SIZES = [
    "compact",
    "list",
    "grid_2_col"
]

var DEFAULT_MODULAR_BLOCKS = [
    { id: "favorites", visible: true, size: "grid_2_col" },
    { id: "recents", visible: true, size: "list" },
    { id: "categories", visible: true, size: "grid_2_col" },
    { id: "recommended", visible: true, size: "list" },
    { id: "system", visible: true, size: "compact" }
]

function normalizeModularConfig(raw) {
    var input = raw && Array.isArray(raw.blocks) ? raw.blocks : []
    var seen = {}
    var out = []
    for (var i = 0; i < input.length; i++) {
        var b = input[i]
        if (!b || !b.id) {
            continue
        }
        var id = String(b.id).trim().toLowerCase()
        if (MODULAR_BLOCK_IDS.indexOf(id) === -1 || seen[id]) {
            continue
        }
        seen[id] = true
        out.push({
            id: id,
            visible: b.visible !== false,
            size: normalizeBlockSize(b.size)
        })
    }
    for (var d = 0; d < DEFAULT_MODULAR_BLOCKS.length; d++) {
        var def = DEFAULT_MODULAR_BLOCKS[d]
        if (!seen[def.id]) {
            seen[def.id] = true
            out.push({
                id: def.id,
                visible: def.visible,
                size: def.size
            })
        }
    }
    var anyVisible = false
    for (var v = 0; v < out.length; v++) {
        if (out[v].visible) {
            anyVisible = true
            break
        }
    }
    if (!anyVisible && out.length > 0) {
        out[0].visible = true
    }
    return { blocks: out }
}

function cloneModularBlocks(config) {
    var normalized = normalizeModularConfig(config)
    var out = []
    for (var i = 0; i < normalized.blocks.length; i++) {
        var b = normalized.blocks[i]
        out.push({ id: b.id, visible: b.visible, size: b.size })
    }
    return out
}

function moveModularBlock(config, blockId, targetIndex) {
    var blocks = cloneModularBlocks(config)
    var fromIdx = -1
    for (var i = 0; i < blocks.length; i++) {
        if (blocks[i].id === blockId) {
            fromIdx = i
            break
        }
    }
    if (fromIdx === -1) {
        return { blocks: blocks }
    }
    var clamped = Math.max(0, Math.min(blocks.length - 1, Math.floor(Number(targetIndex || 0))))
    if (clamped === fromIdx) {
        return { blocks: blocks }
    }
    var moved = blocks.splice(fromIdx, 1)[0]
    blocks.splice(clamped, 0, moved)
    return { blocks: blocks }
}

function toggleModularBlockVisibility(config, blockId) {
    var blocks = cloneModularBlocks(config)
    var visibleCount = 0
    for (var i = 0; i < blocks.length; i++) {
        if (blocks[i].visible) {
            visibleCount += 1
        }
    }
    for (var j = 0; j < blocks.length; j++) {
        if (blocks[j].id === blockId) {
            if (blocks[j].visible && visibleCount <= 1) {
                return { blocks: blocks }
            }
            blocks[j].visible = !blocks[j].visible
            break
        }
    }
    return { blocks: blocks }
}

function setModularBlockSize(config, blockId, size) {
    var blocks = cloneModularBlocks(config)
    var normalizedSize = normalizeBlockSize(size)
    for (var i = 0; i < blocks.length; i++) {
        if (blocks[i].id === blockId) {
            blocks[i].size = normalizedSize
            break
        }
    }
    return { blocks: blocks }
}

function cycleModularBlockSize(config, blockId) {
    var blocks = cloneModularBlocks(config)
    for (var i = 0; i < blocks.length; i++) {
        if (blocks[i].id === blockId) {
            var cur = MODULAR_BLOCK_SIZES.indexOf(blocks[i].size)
            var next = MODULAR_BLOCK_SIZES[(cur + 1) % MODULAR_BLOCK_SIZES.length]
            blocks[i].size = next
            break
        }
    }
    return { blocks: blocks }
}

function modularBlockTitleKey(blockId) {
    if (blockId === "favorites") return "cat_favorites"
    if (blockId === "recents") return "launcher_sort_recent"
    if (blockId === "categories") return "launcher_modular_block_categories"
    if (blockId === "recommended") return "launcher_modular_block_recommended"
    if (blockId === "system") return "cat_system"
    return "cat_other"
}

function modularBlockIconName(blockId) {
    if (blockId === "favorites") return "\uf005"
    if (blockId === "recents") return "\uf017"
    if (blockId === "categories") return "\uf00a"
    if (blockId === "recommended") return "\uf0e7"
    if (blockId === "system") return "\uf085"
    return "\uf12e"
}

function buildModularBlockData(apps, favoriteIds, usageRanking, blockId, searchQuery) {
    var entries = Array.isArray(apps) ? apps : []
    var favList = Array.isArray(favoriteIds) ? favoriteIds : []
    var q = String(searchQuery || "").trim()
    var id = String(blockId || "")
    if (id === "favorites") {
        return {
            kind: "apps",
            items: buildCategoryDrilldownApps(entries, favList, usageRanking, "favorites", q)
        }
    }
    if (id === "recents") {
        return {
            kind: "apps",
            items: buildCategoryDrilldownApps(entries, favList, usageRanking, "recents", q).slice(0, 8)
        }
    }
    if (id === "categories") {
        var overview = buildCategoryOverview(entries, favList, usageRanking)
        var cats = overview.categories || []
        if (q.length > 0) {
            var qLower = q.toLowerCase()
            var filteredCats = []
            for (var c = 0; c < cats.length; c++) {
                if (cats[c].id.toLowerCase().indexOf(qLower) !== -1) {
                    filteredCats.push(cats[c])
                }
            }
            return { kind: "categories", items: filteredCats }
        }
        return { kind: "categories", items: cats }
    }
    if (id === "system") {
        var sysPool = []
        var seenSys = {}
        for (var s = 0; s < entries.length; s++) {
            var se = entries[s]
            if (!se) {
                continue
            }
            var sid = String(se.id || "")
            if (seenSys[sid]) {
                continue
            }
            var tags = classifyEntryCategories(se)
            if (tags.indexOf("system") !== -1 || tags.indexOf("utilities") !== -1) {
                seenSys[sid] = true
                sysPool.push(se)
            }
        }
        return {
            kind: "apps",
            items: filterAndRankApps(sysPool, q, "all", favList, usageRanking, "smart").slice(0, 8)
        }
    }
    var recList = q.length > 0
        ? filterAndRankApps(entries, q, "all", favList, usageRanking, "smart")
        : filterAndRankApps(entries, "", "all", favList, usageRanking, "frequent")
    return {
        kind: "apps",
        items: recList.slice(0, 8)
    }
}

function clampCarouselIndex(index, count) {
    var total = Math.max(0, Math.floor(Number(count || 0)))
    if (total === 0) {
        return 0
    }
    var idx = Math.floor(Number(index || 0))
    if (idx < 0) {
        return 0
    }
    if (idx >= total) {
        return total - 1
    }
    return idx
}

function stepCarouselIndex(index, delta, count) {
    var total = Math.max(0, Math.floor(Number(count || 0)))
    if (total === 0) {
        return 0
    }
    var step = Math.floor(Number(delta || 0))
    return clampCarouselIndex(clampCarouselIndex(index, total) + step, total)
}

function carouselProgressRatio(index, count) {
    var total = Math.max(0, Math.floor(Number(count || 0)))
    if (total <= 1) {
        return total === 1 ? 1.0 : 0.0
    }
    return clampCarouselIndex(index, total) / (total - 1)
}

function buildCarouselApps(apps, favoriteIds, usageRanking, selectedCategory, searchQuery) {
    var entries = Array.isArray(apps) ? apps : []
    var favList = Array.isArray(favoriteIds) ? favoriteIds : []
    var usage = buildUsageMap(usageRanking)
    var cat = String(selectedCategory || "all")
    var q = String(searchQuery || "").trim()
    var baseEntries
    if (cat === "all") {
        if (q.length === 0) {
            baseEntries = filterAndRankApps(entries, "", "all", favList, usageRanking, "recent")
        } else {
            baseEntries = filterAndRankApps(entries, q, "all", favList, usageRanking, "smart")
        }
    } else {
        baseEntries = buildCategoryDrilldownApps(entries, favList, usageRanking, cat, q)
    }
    var out = []
    for (var i = 0; i < baseEntries.length; i++) {
        var entry = baseEntries[i]
        if (!entry) {
            continue
        }
        var idStr = String(entry.id || "")
        var stat = usage[idStr] || { count: 0, last: 0 }
        out.push({
            entry: entry,
            categories: classifyEntryCategories(entry),
            primaryCategory: classifyPrimaryCategory(entry),
            isFavorite: favList.indexOf(idStr) !== -1,
            launchCount: stat.count,
            lastLaunchedUnix: stat.last
        })
    }
    return out
}

function buildDockRailItems(apps, favoriteIds, usageRanking) {
    var entries = Array.isArray(apps) ? apps : []
    var overview = buildCategoryOverview(entries, favoriteIds, usageRanking)
    var out = [
        {
            id: "all",
            titleKey: categoryTitleKey("all"),
            iconName: categoryIconName("all"),
            count: entries.length,
            disabled: entries.length === 0
        }
    ]
    var qa = overview.quickAccess || []
    for (var i = 0; i < qa.length; i++) {
        out.push(qa[i])
    }
    var cats = overview.categories || []
    for (var j = 0; j < cats.length; j++) {
        out.push(cats[j])
    }
    return out
}

function buildDockApps(apps, favoriteIds, usageRanking, categoryId, searchQuery) {
    var entries = Array.isArray(apps) ? apps : []
    var favList = Array.isArray(favoriteIds) ? favoriteIds : []
    var usage = buildUsageMap(usageRanking)
    var cat = String(categoryId || "all")
    var q = String(searchQuery || "").trim()
    var baseEntries = cat === "all"
        ? filterAndRankApps(entries, q, "all", favList, usageRanking, "alpha")
        : buildCategoryDrilldownApps(entries, favList, usageRanking, cat, q)
    var items = []
    for (var i = 0; i < baseEntries.length; i++) {
        var entry = baseEntries[i]
        if (!entry) {
            continue
        }
        var idStr = String(entry.id || "")
        var stat = usage[idStr] || { count: 0, last: 0 }
        items.push({
            entry: entry,
            launchCount: stat.count,
            lastLaunchedUnix: stat.last,
            categories: classifyEntryCategories(entry),
            isFavorite: favList.indexOf(idStr) !== -1
        })
    }
    return items
}

function buildCategoryOverview(apps, favoriteIds, usageRanking) {
    var entries = Array.isArray(apps) ? apps : []
    var favList = Array.isArray(favoriteIds) ? favoriteIds : []
    var usage = buildUsageMap(usageRanking)
    var counts = computeCategoryCounts(entries, favList)
    var recentsCount = 0
    for (var i = 0; i < entries.length; i++) {
        var entry = entries[i]
        if (!entry) {
            continue
        }
        var stat = usage[String(entry.id || "")]
        if (stat && (stat.last > 0 || stat.count > 0)) {
            recentsCount += 1
        }
    }
    var quickAccess = [
        {
            id: "favorites",
            titleKey: categoryTitleKey("favorites"),
            iconName: categoryIconName("favorites"),
            count: counts.favorites || 0,
            disabled: (counts.favorites || 0) === 0
        },
        {
            id: "recents",
            titleKey: categoryTitleKey("recents"),
            iconName: categoryIconName("recents"),
            count: recentsCount,
            disabled: recentsCount === 0
        }
    ]
    var categories = []
    for (var j = 0; j < CATEGORY_LIST.length; j++) {
        var cat = CATEGORY_LIST[j]
        if (cat.id === "all" || cat.id === "favorites") {
            continue
        }
        var catCount = counts[cat.id] || 0
        if (catCount > 0) {
            categories.push({
                id: cat.id,
                titleKey: cat.titleKey,
                iconName: cat.icon,
                count: catCount,
                disabled: false
            })
        }
    }
    return {
        quickAccess: quickAccess,
        categories: categories
    }
}

function buildCategoryDrilldownApps(apps, favoriteIds, usageRanking, categoryId, searchQuery) {
    var entries = Array.isArray(apps) ? apps : []
    var favList = Array.isArray(favoriteIds) ? favoriteIds : []
    var usage = buildUsageMap(usageRanking)
    var cat = String(categoryId || "all")
    var q = String(searchQuery || "").trim().toLowerCase()

    if (q.length > 0 && (cat === "all" || cat.length === 0)) {
        return filterAndRankApps(entries, q, "all", favList, usageRanking, "smart")
    }
    if (cat === "recents") {
        var recentItems = []
        var seenRecents = {}
        for (var i = 0; i < entries.length; i++) {
            var re = entries[i]
            var rMeta = getEntryMeta(re)
            if (!rMeta) {
                continue
            }
            var rId = rMeta.idStr
            if (seenRecents[rId]) {
                continue
            }
            var stat = usage[rId]
            if (!stat || (stat.last <= 0 && stat.count <= 0)) {
                continue
            }
            var rScore = queryMatchScoreMeta(rMeta, q)
            if (q.length > 0 && rScore <= 0) {
                continue
            }
            seenRecents[rId] = true
            recentItems.push({
                entry: re,
                qScore: rScore,
                last: stat.last,
                count: stat.count,
                nameLower: rMeta.nameLower
            })
        }
        recentItems.sort(function (a, b) {
            if (q.length > 0 && a.qScore !== b.qScore) return b.qScore - a.qScore
            if (a.last !== b.last) return b.last - a.last
            if (a.count !== b.count) return b.count - a.count
            return compareLower(a.nameLower, b.nameLower)
        })
        var outRecents = []
        for (var r = 0; r < recentItems.length; r++) {
            outRecents.push(recentItems[r].entry)
        }
        return outRecents
    }
    if (cat === "favorites") {
        var favSet = buildFavoriteSet(favList)
        var favItems = []
        var seenFavs = {}
        for (var f = 0; f < entries.length; f++) {
            var fe = entries[f]
            var fMeta = getEntryMeta(fe)
            if (!fMeta) {
                continue
            }
            var fId = fMeta.idStr
            if (seenFavs[fId] || !favSet[fId]) {
                continue
            }
            var fScore = queryMatchScoreMeta(fMeta, q)
            if (q.length > 0 && fScore <= 0) {
                continue
            }
            var fStat = usage[fId] || { count: 0, last: 0 }
            seenFavs[fId] = true
            favItems.push({
                entry: fe,
                qScore: fScore,
                last: fStat.last,
                count: fStat.count,
                nameLower: fMeta.nameLower
            })
        }
        favItems.sort(function (a, b) {
            if (q.length > 0 && a.qScore !== b.qScore) return b.qScore - a.qScore
            if (a.last !== b.last) return b.last - a.last
            if (a.count !== b.count) return b.count - a.count
            return compareLower(a.nameLower, b.nameLower)
        })
        var outFavs = []
        for (var k = 0; k < favItems.length; k++) {
            outFavs.push(favItems[k].entry)
        }
        return outFavs
    }
    if (cat === "all" || cat.length === 0) {
        return []
    }
    var seen = {}
    var uniqueEntries = []
    for (var u = 0; u < entries.length; u++) {
        var ue = entries[u]
        if (!ue) {
            continue
        }
        var uId = String(ue.id || "")
        if (!seen[uId]) {
            seen[uId] = true
            uniqueEntries.push(ue)
        }
    }
    return filterAndRankApps(uniqueEntries, q, cat, favList, usageRanking, "smart")
}

function buildSmartListApps(apps, favoriteIds, usageRanking, selectedCategory, searchQuery, sortOrder) {
    var entries = Array.isArray(apps) ? apps : []
    var favSet = buildFavoriteSet(favoriteIds)
    var usage = buildUsageMap(usageRanking)
    var category = String(selectedCategory || "all")
    var q = String(searchQuery || "").trim().toLowerCase()
    var mode = normalizeSortOrder(sortOrder)
    var items = []

    for (var i = 0; i < entries.length; i++) {
        var entry = entries[i]
        var meta = getEntryMeta(entry)
        if (!meta || !matchesCategoryMeta(meta, category, favSet)) {
            continue
        }
        var qScore = queryMatchScoreMeta(meta, q)
        if (q.length > 0 && qScore <= 0) {
            continue
        }
        var stat = usage[meta.idStr] || { count: 0, last: 0 }
        items.push({
            entry: entry,
            qScore: qScore,
            name: meta.name,
            nameLower: meta.nameLower,
            isFavorite: Boolean(favSet[meta.idStr]),
            launchCount: stat.count,
            lastLaunchedUnix: stat.last,
            categories: meta.categories.slice(),
            primaryCategory: meta.primaryCategory
        })
    }

    items.sort(function (a, b) {
        if (q.length > 0 && a.qScore !== b.qScore) {
            return b.qScore - a.qScore
        }
        if (mode === "favorites") {
            if (a.isFavorite !== b.isFavorite) return a.isFavorite ? -1 : 1
            if (a.lastLaunchedUnix !== b.lastLaunchedUnix) return b.lastLaunchedUnix - a.lastLaunchedUnix
            if (a.launchCount !== b.launchCount) return b.launchCount - a.launchCount
            return compareLower(a.nameLower, b.nameLower)
        }
        if (mode === "recent") {
            if (a.lastLaunchedUnix !== b.lastLaunchedUnix) return b.lastLaunchedUnix - a.lastLaunchedUnix
            if (a.launchCount !== b.launchCount) return b.launchCount - a.launchCount
            return compareLower(a.nameLower, b.nameLower)
        }
        return compareLower(a.nameLower, b.nameLower)
    })

    return items
}

function buildCompactApps(apps, favoriteIds, usageRanking, searchQuery, maxCount) {
    var limit = Math.max(1, Math.floor(Number(maxCount || 8)))
    var q = String(searchQuery || "").trim()
    var ranked = filterAndRankApps(apps || [], q, "all", favoriteIds, usageRanking, "smart")
    var total = ranked.length
    var items = total > limit ? ranked.slice(0, limit) : ranked
    return {
        items: items,
        totalMatches: total,
        hasMore: total > limit
    }
}

function buildSpotlightCategories() {
    var out = []
    for (var i = 0; i < CATEGORY_LIST.length; i++) {
        if (SPOTLIGHT_CATEGORY_IDS.indexOf(CATEGORY_LIST[i].id) !== -1) {
            out.push(CATEGORY_LIST[i])
        }
    }
    return out
}

function buildSpotlightApps(entries, query, categoryId, favs, usageRanking) {
    var q = String(query || "").trim()
    var cat = String(categoryId || "all")
    if (q.length === 0 && cat === "all") {
        return filterAndRankApps(entries, "", "all", favs, usageRanking, "recent")
    }
    return filterAndRankApps(entries, q, cat, favs, usageRanking, "smart")
}

function normalizeExecBase(execVal) {
    if (!execVal) {
        return ""
    }
    var raw = ""
    if (typeof execVal === "string") {
        raw = execVal
    } else if (Array.isArray(execVal) && execVal.length > 0) {
        raw = String(execVal[0] || "")
    } else if (execVal.command && Array.isArray(execVal.command) && execVal.command.length > 0) {
        raw = String(execVal.command[0] || "")
    }
    raw = raw.trim()
    if (raw.length === 0) {
        return ""
    }
    var parts = raw.split(/\s+/)
    var cmd = ""
    for (var i = 0; i < parts.length; i++) {
        var token = parts[i].replace(/^["']|["']$/g, "")
        if (token === "env" || token.indexOf("=") !== -1) {
            continue
        }
        cmd = token
        break
    }
    if (cmd.length === 0) {
        return ""
    }
    var slash = cmd.lastIndexOf("/")
    if (slash !== -1 && slash + 1 < cmd.length) {
        cmd = cmd.slice(slash + 1)
    }
    return cmd.toLowerCase()
}

function normalizeTextKey(raw) {
    return String(raw || "").trim().toLowerCase().replace(/\s+/g, " ")
}

function metadataScore(entry) {
    if (!entry) {
        return 0
    }
    var score = 0
    if (String(entry.icon || "").trim().length > 0) score += 4
    if (String(entry.comment || "").trim().length > 0) score += 3
    if (String(entry.genericName || "").trim().length > 0) score += 2
    if (entry.categories && entry.categories.length > 0) score += 2
    if (entry.keywords && entry.keywords.length > 0) score += 2
    var idText = String(entry.id || "").toLowerCase()
    if (idText.indexOf("/") === -1) score += 1
    if (idText.endsWith(".desktop")) score += 1
    var pathText = String(entry.desktopFile || entry.path || "").toLowerCase()
    if (pathText.indexOf("/.local/share/applications/") !== -1) score += 3
    else if (pathText.indexOf("/usr/local/share/applications/") !== -1) score += 2
    else if (pathText.indexOf("/usr/share/applications/") !== -1) score += 1
    return score
}

function buildDedupeSignature(entry) {
    var nameKey = normalizeTextKey(entry.name)
    if (nameKey.length === 0) {
        return "id:" + normalizeTextKey(entry.id)
    }
    var execBase = normalizeExecBase(entry.command || entry.exec || entry.execString || "")
    if (execBase.length > 0) {
        return "nx:" + nameKey + "|" + execBase
    }
    var iconKey = normalizeTextKey(entry.icon)
    var descKey = normalizeTextKey(entry.comment || entry.genericName)
    if (iconKey.length > 0 || descKey.length > 0) {
        return "nd:" + nameKey + "|" + iconKey + "|" + descKey
    }
    return "nm:" + nameKey
}

function deduplicateDesktopEntries(rawEntries) {
    if (!rawEntries || rawEntries.length === 0) {
        return []
    }
    var bestBySig = {}
    var order = []
    for (var i = 0; i < rawEntries.length; i++) {
        var entry = rawEntries[i]
        if (!entry || entry.noDisplay) {
            continue
        }
        var sig = buildDedupeSignature(entry)
        var score = metadataScore(entry)
        if (!bestBySig.hasOwnProperty(sig)) {
            bestBySig[sig] = { entry: entry, score: score }
            order.push(sig)
        } else if (score > bestBySig[sig].score) {
            bestBySig[sig] = { entry: entry, score: score }
        }
    }
    var out = []
    for (var j = 0; j < order.length; j++) {
        out.push(bestBySig[order[j]].entry)
    }
    return out
}

var ENTRY_META_CACHE = Object.create(null)
var ENTRY_META_COUNT = 0

function buildFavoriteSet(favs) {
    var set = {}
    if (!Array.isArray(favs)) {
        return set
    }
    for (var i = 0; i < favs.length; i++) {
        set[String(favs[i])] = true
    }
    return set
}

function getEntryMeta(entry) {
    if (!entry) {
        return null
    }
    var idStr = String(entry.id || "")
    var name = String(entry.name || "")
    var cacheKey = idStr + "\0" + name
    var cached = ENTRY_META_CACHE[cacheKey]
    if (cached) {
        return cached
    }
    var tags = []
    var tagSet = {}
    var cats = entry.categories ? entry.categories : []
    for (var i = 0; i < cats.length; i++) {
        var c = String(cats[i] || "")
        var mapped = ""
        if (c === "Game") mapped = "games"
        else if (c === "Network") mapped = "internet"
        else if (c === "Office" || c === "Development") mapped = "work"
        else if (c === "AudioVideo" || c === "Audio" || c === "Video") mapped = "multimedia"
        else if (c === "Graphics") mapped = "graphics"
        else if (c === "System" || c === "Settings") mapped = "system"
        else if (c === "Utility") mapped = "utilities"
        if (mapped.length > 0 && !tagSet[mapped]) {
            tagSet[mapped] = true
            tags.push(mapped)
        }
    }
    if (tags.length === 0) {
        tagSet["other"] = true
        tags.push("other")
    }
    var primary = "other"
    var priority = ["games", "internet", "work", "multimedia", "graphics", "system", "utilities", "other"]
    for (var p = 0; p < priority.length; p++) {
        if (tagSet[priority[p]]) {
            primary = priority[p]
            break
        }
    }
    var kwLower = []
    var kw = entry.keywords
    if (kw && kw.length > 0) {
        for (var k = 0; k < kw.length; k++) {
            var kwStr = String(kw[k] || "").toLowerCase()
            if (kwStr.length > 0) {
                kwLower.push(kwStr)
            }
        }
    }
    var meta = {
        idStr: idStr,
        idLower: idStr.toLowerCase(),
        name: name,
        nameLower: name.toLowerCase(),
        genericLower: String(entry.genericName || "").toLowerCase(),
        commentLower: String(entry.comment || "").toLowerCase(),
        execLower: normalizeExecBase(entry.command || entry.exec || entry.execString || ""),
        keywordsLower: kwLower,
        categories: tags,
        categorySet: tagSet,
        primaryCategory: primary
    }
    if (ENTRY_META_COUNT >= 1024) {
        ENTRY_META_CACHE = Object.create(null)
        ENTRY_META_COUNT = 0
    }
    ENTRY_META_CACHE[cacheKey] = meta
    ENTRY_META_COUNT += 1
    return meta
}

function classifyEntryCategories(entry) {
    var meta = getEntryMeta(entry)
    return meta ? meta.categories.slice() : ["other"]
}

function classifyPrimaryCategory(entry) {
    var meta = getEntryMeta(entry)
    return meta ? meta.primaryCategory : "other"
}

function fallbackIconName(entry) {
    var bucket = classifyPrimaryCategory(entry)
    return CATEGORY_FALLBACK_ICONS[bucket] || "application-x-executable"
}

function compareLower(a, b) {
    return a < b ? -1 : (a > b ? 1 : 0)
}

function matchesCategoryMeta(meta, categoryId, favSet) {
    if (!meta) {
        return false
    }
    if (categoryId === "all" || !categoryId) {
        return true
    }
    if (categoryId === "favorites") {
        return Boolean(favSet && favSet[meta.idStr])
    }
    return Boolean(meta.categorySet[categoryId])
}

function matchesCategoryWithSet(entry, categoryId, favSet) {
    return matchesCategoryMeta(getEntryMeta(entry), categoryId, favSet)
}

function matchesCategory(entry, categoryId, favs) {
    return matchesCategoryWithSet(entry, categoryId, buildFavoriteSet(favs))
}

function computeCategoryCounts(entries, favs) {
    var counts = {
        all: 0,
        favorites: 0,
        internet: 0,
        work: 0,
        multimedia: 0,
        graphics: 0,
        games: 0,
        system: 0,
        utilities: 0,
        other: 0
    }
    if (!entries || entries.length === 0) {
        return counts
    }
    var favSet = buildFavoriteSet(favs)
    for (var i = 0; i < entries.length; i++) {
        var meta = getEntryMeta(entries[i])
        if (!meta) {
            continue
        }
        counts.all += 1
        if (favSet[meta.idStr]) {
            counts.favorites += 1
        }
        var tags = meta.categories
        for (var j = 0; j < tags.length; j++) {
            var tag = tags[j]
            counts[tag] = (counts[tag] || 0) + 1
        }
    }
    return counts
}

function fuzzyScore(text, query) {
    if (query.length === 0) {
        return 1
    }
    if (text.length === 0) {
        return 0
    }
    var direct = text.indexOf(query)
    if (direct === 0) {
        return 120 - Math.min(40, text.length)
    }
    if (direct > 0) {
        var prev = text.charAt(direct - 1)
        var wordBonus = (prev === " " || prev === "-" || prev === "_" || prev === ".") ? 25 : 0
        return 70 + wordBonus - Math.min(30, direct)
    }
    var qi = 0
    var streak = 0
    var score = 0
    var tLen = text.length
    var qLen = query.length
    var qChar = query.charCodeAt(0)
    for (var ti = 0; ti < tLen && qi < qLen; ti++) {
        if (text.charCodeAt(ti) === qChar) {
            qi += 1
            streak += 1
            score += 4 + streak * 2
            if (qi < qLen) {
                qChar = query.charCodeAt(qi)
            }
        } else {
            streak = 0
        }
    }
    return qi === qLen ? score : 0
}

function queryMatchScoreMeta(meta, queryLower) {
    if (!queryLower || queryLower.length === 0) {
        return 1
    }
    if (!meta) {
        return 0
    }
    var best = fuzzyScore(meta.nameLower, queryLower) * 3
    var s2 = fuzzyScore(meta.execLower, queryLower) * 2
    if (s2 > best) best = s2
    var s3 = fuzzyScore(meta.idLower, queryLower) * 2
    if (s3 > best) best = s3
    var s4 = fuzzyScore(meta.genericLower, queryLower)
    if (s4 > best) best = s4
    var s5 = fuzzyScore(meta.commentLower, queryLower)
    if (s5 > best) best = s5
    var kw = meta.keywordsLower
    if (kw.length > 0) {
        for (var k = 0; k < kw.length; k++) {
            var kwScore = fuzzyScore(kw[k], queryLower) * 2
            if (kwScore > best) {
                best = kwScore
            }
        }
    }
    return best
}

function queryMatchScore(entry, queryLower) {
    if (!queryLower || queryLower.length === 0) {
        return 1
    }
    return queryMatchScoreMeta(getEntryMeta(entry), queryLower)
}

function buildUsageMap(usageRanking) {
    var map = {}
    if (!usageRanking) {
        return map
    }
    var lists = []
    if (Array.isArray(usageRanking.frequent)) lists.push(usageRanking.frequent)
    if (Array.isArray(usageRanking.recents)) lists.push(usageRanking.recents)
    for (var l = 0; l < lists.length; l++) {
        var arr = lists[l]
        for (var i = 0; i < arr.length; i++) {
            var item = arr[i]
            if (!item || !item.desktop_id) {
                continue
            }
            var key = String(item.desktop_id)
            var count = Number(item.count || 0)
            var last = Number(item.last_launched_unix || 0)
            if (!map.hasOwnProperty(key)) {
                map[key] = { count: count, last: last }
            } else {
                map[key].count = Math.max(map[key].count, count)
                map[key].last = Math.max(map[key].last, last)
            }
        }
    }
    return map
}

function filterAndRankApps(entries, query, categoryId, favs, usageRanking, sortOrder) {
    var q = String(query || "").trim().toLowerCase()
    var favSet = buildFavoriteSet(favs)
    var usage = buildUsageMap(usageRanking)
    var mode = String(sortOrder || "smart")
    var scored = []

    for (var i = 0; i < entries.length; i++) {
        var entry = entries[i]
        var meta = getEntryMeta(entry)
        if (!meta || !matchesCategoryMeta(meta, categoryId, favSet)) {
            continue
        }
        var qScore = queryMatchScoreMeta(meta, q)
        if (q.length > 0 && qScore <= 0) {
            continue
        }
        var idStr = meta.idStr
        var isFav = Boolean(favSet[idStr])
        var stat = usage[idStr] || { count: 0, last: 0 }
        scored.push({
            entry: entry,
            qScore: qScore,
            isFav: isFav,
            count: stat.count,
            last: stat.last,
            name: meta.name,
            nameLower: meta.nameLower
        })
    }

    scored.sort(function (a, b) {
        if (q.length > 0 && a.qScore !== b.qScore) {
            return b.qScore - a.qScore
        }
        if (mode === "alpha") {
            return compareLower(a.nameLower, b.nameLower)
        }
        if (mode === "recent") {
            if (a.last !== b.last) return b.last - a.last
            if (a.isFav !== b.isFav) return a.isFav ? -1 : 1
            return compareLower(a.nameLower, b.nameLower)
        }
        if (mode === "frequent") {
            if (a.count !== b.count) return b.count - a.count
            if (a.last !== b.last) return b.last - a.last
            return compareLower(a.nameLower, b.nameLower)
        }
        if (q.length === 0 && (categoryId === "all" || !categoryId)) {
            if (a.isFav !== b.isFav) return a.isFav ? -1 : 1
            if (a.count !== b.count) return b.count - a.count
            if (a.last !== b.last) return b.last - a.last
        }
        return compareLower(a.nameLower, b.nameLower)
    })

    var results = []
    for (var j = 0; j < scored.length; j++) {
        results.push(scored[j].entry)
    }
    return results
}

function appDescription(entry, fallbackText) {
    if (!entry) {
        return ""
    }
    if (entry.comment && String(entry.comment).length > 0) {
        return String(entry.comment)
    }
    if (entry.genericName && String(entry.genericName).length > 0) {
        return String(entry.genericName)
    }
    return String(fallbackText || "")
}

function monogramText(name) {
    var clean = String(name || "").trim()
    if (clean.length === 0) {
        return "?"
    }
    return clean.charAt(0).toUpperCase()
}

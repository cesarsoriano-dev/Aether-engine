pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import "bridge"
import "components"
import "files"
import "files/FilesFormatHelper.js" as FormatHelper

FloatingWindow {
    id: filesWindow

    property int windowId: 0
    property string initialPath: ""
    property bool closeDispatched: false

    signal closeRequested()

    property bool showTrash: false
    property bool showHidden: false
    property bool gridView: false
    property bool filterOpen: false
    property string filterQuery: ""
    property string sortBy: "name"
    property bool descending: false
    property bool dirsFirst: true
    property int gridCellWidth: 132
    property int gridCellHeight: 122
    property var closedTabs: []
    property string typeAheadQuery: ""
    property int pageLimit: 120
    property var selectedPaths: []
    property int anchorIndex: -1
    property int cursorIndex: 0
    property bool newFileOpen: false
    property bool newFolderOpen: false
    property string renamingPath: ""
    property bool renamingIsDir: false
    property string pendingSelectPath: ""
    property var pendingDeletePaths: []
    property var pendingArchivePaths: []
    property string statusBanner: ""
    property bool statusIsError: false
    property string homePath: Quickshell.env("HOME") || ""
    property var navHistory: []
    property int navHistoryIndex: -1
    property var tabs: []
    property int activeTabIndex: 0
    property int nextTabId: 1
    property bool dualPane: false
    property int activePane: 0
    property string secondaryPath: ""
    property string secondaryParentPath: ""
    property var secondaryEntries: []
    property var secondarySelectedPaths: []
    property string pendingSnapshotTarget: ""
    property bool shelfOpen: false
    property var shelfPaths: []
    property bool batchRenameOpen: false
    property var batchRenamePaths: []
    property int lastSearchReqId: 0
    property bool showGit: true
    property bool termLogOpen: false
    property bool dupOpen: false
    property int lastDupReqId: 0
    property var pendingSimSources: []
    property string infoBanner: ""
    property var favoritePaths: []
    property bool lassoActive: false
    property bool lassoMoved: false
    property real lassoStartX: 0
    property real lassoStartY: 0
    property real lassoStartContentX: 0
    property real lassoStartContentY: 0
    property real lassoCurrentX: 0
    property real lassoCurrentY: 0
    property real lassoX: 0
    property real lassoY: 0
    property real lassoW: 0
    property real lassoH: 0
    property var lassoBaseSelection: []
    property int lassoAnchorItemIndex: -1
    property real edgeScrollVelocity: 0
    property bool itemDragActive: false
    property bool itemDragMoved: false
    property var itemDragPaths: []
    property real itemDragStartX: 0
    property real itemDragStartY: 0
    property real itemDragX: 0
    property real itemDragY: 0
    property bool itemDragCopyMode: false
    property int itemDragUnselectedIndex: -1
    property string dropTargetPath: ""
    property bool contentDropHighlight: false
    property bool nativeDragRunning: false
    property int secondaryCursorIndex: 0
    property int secondaryAnchorIndex: -1
    property bool contextMenuOpen: false
    property real ctxMenuX: 0
    property real ctxMenuY: 0
    property bool ctxMenuOnEntry: false
    property bool ctxMenuSingle: false
    property bool ctxMenuArchive: false
    property int ctxMenuCount: 0
    property int ctxMenuSeq: 0
    property int searchFocusSeq: 0
    property bool searchPanelFocused: false
    property bool propsDialogFocused: false
    readonly property bool hasOpenModal: AetherBridge.filesTransferSimulation !== null
        || filesWindow.dupOpen
        || filesWindow.batchRenameOpen
        || filesWindow.activeConflictJob !== null
        || AetherBridge.filesProperties !== null
        || filesWindow.pendingArchivePaths.length > 0
        || filesWindow.pendingDeletePaths.length > 0
        || filesWindow.contextMenuOpen
        || Boolean(filesWindow.quickLook)
        || breadcrumbs.editMode
        || filesWindow.newFileOpen
        || filesWindow.newFolderOpen
        || filesWindow.renamingPath.length > 0
    readonly property int activeSelectionCount: (filesWindow.dualPane && filesWindow.activePane === 1)
        ? filesWindow.secondarySelectedPaths.length
        : filesWindow.selectedPaths.length

    readonly property var gitStatusMap: {
        const st = AetherBridge.filesGitStatus
        if (!filesWindow.showGit || !st || !st.is_repo || !Array.isArray(st.entries)) {
            return ({})
        }
        const map = ({})
        for (let i = 0; i < st.entries.length; i++) {
            const it = st.entries[i]
            if (it && it.name && it.code) {
                map[String(it.name)] = String(it.code)
            }
        }
        return map
    }

    readonly property var userDirs: AetherBridge.filesUserDirs
    readonly property var userPlaces: {
        const list = [{ icon: "\uf015", label: AetherI18n.t("files_home"), path: filesWindow.homePath }]
        const d = filesWindow.userDirs
        if (d) {
            if (d.desktop) list.push({ icon: "\uf108", label: AetherI18n.t("files_desktop"), path: String(d.desktop) })
            if (d.downloads) list.push({ icon: "\uf019", label: AetherI18n.t("files_downloads"), path: String(d.downloads) })
            if (d.documents) list.push({ icon: "\uf15c", label: AetherI18n.t("files_documents"), path: String(d.documents) })
            if (d.pictures) list.push({ icon: "\uf03e", label: AetherI18n.t("files_pictures"), path: String(d.pictures) })
            if (d.music) list.push({ icon: "\uf001", label: AetherI18n.t("files_music"), path: String(d.music) })
            if (d.videos) list.push({ icon: "\uf03d", label: AetherI18n.t("files_videos"), path: String(d.videos) })
        }
        return list
    }
    readonly property var activeConflictJob: {
        const list = Array.isArray(AetherBridge.filesJobs) ? AetherBridge.filesJobs : []
        for (let i = 0; i < list.length; i++) {
            if (list[i] && list[i].state === "conflict" && list[i].conflict) {
                return list[i]
            }
        }
        return null
    }

    property var primarySnapshot: null
    readonly property var snapshot: filesWindow.primarySnapshot || AetherBridge.filesSnapshot
    readonly property string currentPath: snapshot && snapshot.current_path ? String(snapshot.current_path) : homePath
    readonly property string parentPath: snapshot && snapshot.parent_path ? String(snapshot.parent_path) : ""
    readonly property var entries: snapshot && Array.isArray(snapshot.entries) ? snapshot.entries : []
    readonly property int totalEntries: snapshot ? Number(snapshot.total_entries || entries.length) : 0
    readonly property bool hasMore: snapshot ? Boolean(snapshot.has_more) : false
    readonly property int trashCount: AetherBridge.filesSnapshot ? Number(AetherBridge.filesSnapshot.trash_count || 0) : 0
    readonly property var trashEntries: Array.isArray(AetherBridge.filesTrashEntries) ? AetherBridge.filesTrashEntries : []
    readonly property var quickLook: AetherBridge.filesQuickLook
    readonly property var cutPaths: AetherBridge.filesClipboardMode === "cut" && Array.isArray(AetherBridge.filesClipboardPaths)
        ? AetherBridge.filesClipboardPaths
        : []
    readonly property int cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(10, AetherBridge.effectiveRounding)
    readonly property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8
    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property color safeAccent: Math.abs(filesWindow.primaryLum - filesWindow.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.accentLabel
    readonly property color safeAccentSubtle: Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.14)
    readonly property color safeOutline: Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.24)
    readonly property bool anyInputFocused: breadcrumbs.inputActiveFocus
        || filesWindow.searchPanelFocused
        || filesWindow.propsDialogFocused
        || newFileInput.activeFocus
        || newFolderInput.activeFocus
        || renameInput.activeFocus
        || filesWindow.batchRenameOpen
        || filesWindow.pendingArchivePaths.length > 0
        || AetherBridge.filesTransferSimulation !== null
        || filesWindow.dupOpen
        || filesWindow.pendingDeletePaths.length > 0
        || filesWindow.activeConflictJob !== null
    readonly property int selectedTotalBytes: {
        const list = (filesWindow.dualPane && filesWindow.activePane === 1) ? filesWindow.secondaryEntries : filesWindow.entries
        const sel = (filesWindow.dualPane && filesWindow.activePane === 1) ? filesWindow.secondarySelectedPaths : filesWindow.selectedPaths
        let sum = 0
        for (let i = 0; i < list.length; i++) {
            const item = list[i]
            if (item && sel.indexOf(String(item.path)) !== -1) {
                sum += Number(item.size_bytes || 0)
            }
        }
        return sum
    }

    function formatSize(bytes) {
        const val = Math.max(0, Number(bytes || 0))
        if (val < 1024) {
            return String(val) + " B"
        }
        if (val < 1048576) {
            return (val / 1024).toFixed(1) + " KiB"
        }
        if (val < 1073741824) {
            return (val / 1048576).toFixed(1) + " MiB"
        }
        return (val / 1073741824).toFixed(2) + " GiB"
    }

    function formatTimestamp(unixSecs) {
        const sec = Number(unixSecs || 0)
        if (sec <= 0) {
            return "-"
        }
        const dt = new Date(sec * 1000)
        return Qt.formatDate(dt, "yyyy-MM-dd") + " " + AetherBridge.formatClockShort(dt)
    }

    function iconForEntry(entry) {
        if (!entry) {
            return "\uf15b"
        }
        return FormatHelper.detectFormatInfo(
            entry.name,
            entry.kind === "directory",
            entry.kind === "symlink"
        ).icon
    }

    readonly property var selectedPathSet: {
        const map = ({})
        const list = filesWindow.selectedPaths
        for (let i = 0; i < list.length; i++) {
            map[String(list[i])] = true
        }
        return map
    }

    readonly property var cutPathSet: {
        const map = ({})
        const list = filesWindow.cutPaths
        for (let i = 0; i < list.length; i++) {
            map[String(list[i])] = true
        }
        return map
    }

    function isPathSelected(pathStr) {
        return Boolean(filesWindow.selectedPathSet[String(pathStr || "")])
    }

    function isPathCut(pathStr) {
        return Boolean(filesWindow.cutPathSet[String(pathStr || "")])
    }

    function primarySelectedEntry() {
        if (filesWindow.selectedPaths.length > 0) {
            const first = filesWindow.selectedPaths[0]
            for (let i = 0; i < filesWindow.entries.length; i++) {
                if (filesWindow.entries[i] && String(filesWindow.entries[i].path) === first) {
                    return filesWindow.entries[i]
                }
            }
        }
        if (filesWindow.cursorIndex >= 0 && filesWindow.cursorIndex < filesWindow.entries.length) {
            return filesWindow.entries[filesWindow.cursorIndex]
        }
        return null
    }

    function activeSelectionPaths() {
        if (filesWindow.selectedPaths.length > 0) {
            return filesWindow.selectedPaths.slice()
        }
        const cur = filesWindow.primarySelectedEntry()
        return cur && cur.path ? [String(cur.path)] : []
    }

    function setInfoNotice(text) {
        filesWindow.infoBanner = String(text || "")
        filesWindow.statusBanner = ""
        filesWindow.statusIsError = false
        if (filesWindow.infoBanner.length > 0) {
            infoBannerTimer.restart()
        }
    }

    function selectRangeIndices(list, anchorIdx, idx) {
        const start = Math.min(anchorIdx, idx)
        const end = Math.max(anchorIdx, idx)
        const range = []
        for (let i = start; i <= end; i++) {
            if (list[i] && list[i].path) {
                range.push(String(list[i].path))
            }
        }
        return range
    }

    function handleItemClick(idx, entry, modifiers) {
        if (!entry || !entry.path) {
            return
        }
        const pathStr = String(entry.path)
        const ctrl = Boolean(modifiers & Qt.ControlModifier)
        const shift = Boolean(modifiers & Qt.ShiftModifier)
        filesWindow.cursorIndex = idx
        if (shift && filesWindow.anchorIndex >= 0 && filesWindow.entries.length > 0) {
            filesWindow.selectedPaths = filesWindow.selectRangeIndices(filesWindow.entries, filesWindow.anchorIndex, idx)
        } else if (ctrl) {
            const copy = filesWindow.selectedPaths.slice()
            const pos = copy.indexOf(pathStr)
            if (pos === -1) {
                copy.push(pathStr)
            } else {
                copy.splice(pos, 1)
            }
            filesWindow.selectedPaths = copy
            filesWindow.anchorIndex = idx
        } else {
            filesWindow.selectedPaths = [pathStr]
            filesWindow.anchorIndex = idx
        }
        filesWindow.focusKeyboardRoot()
    }

    function focusKeyboardRoot() {
        keySink.forceActiveFocus()
    }

    function copySelectedText(mode) {
        const paths = filesWindow.activePaneSelection()
        if (paths.length === 0) {
            return
        }
        AetherBridge.requestFilesCopyPaths(paths, String(mode || "absolute"), filesWindow.activePanePath())
    }

    function isFavoritePath(pathStr) {
        return filesWindow.favoritePaths.indexOf(String(pathStr || "")) !== -1
    }

    function toggleFavoriteCurrent() {
        const target = filesWindow.activePanePath()
        if (target.length === 0) {
            return
        }
        if (filesWindow.isFavoritePath(target)) {
            const next = []
            for (let i = 0; i < filesWindow.favoritePaths.length; i++) {
                if (filesWindow.favoritePaths[i] !== target) {
                    next.push(filesWindow.favoritePaths[i])
                }
            }
            filesWindow.favoritePaths = next
            filesWindow.setInfoNotice(AetherI18n.t("files_favorite_remove"))
            return
        }
        const copy = filesWindow.favoritePaths.slice()
        copy.push(target)
        filesWindow.favoritePaths = copy
        filesWindow.setInfoNotice(AetherI18n.t("files_favorite_saved"))
    }

    function removeFavoritePath(pathStr) {
        const next = []
        for (let i = 0; i < filesWindow.favoritePaths.length; i++) {
            if (filesWindow.favoritePaths[i] !== pathStr) {
                next.push(filesWindow.favoritePaths[i])
            }
        }
        filesWindow.favoritePaths = next
    }

    function gridColumns() {
        return Math.max(1, Math.floor((filesGrid.width - 16) / Math.max(1, filesGrid.cellWidth)))
    }

    function activeCursorIndex() {
        return (filesWindow.dualPane && filesWindow.activePane === 1)
            ? filesWindow.secondaryCursorIndex
            : filesWindow.cursorIndex
    }

    function activeAnchorIndex() {
        return (filesWindow.dualPane && filesWindow.activePane === 1)
            ? filesWindow.secondaryAnchorIndex
            : filesWindow.anchorIndex
    }

    function setActiveCursorState(idx, anchorIdx, paths) {
        if (filesWindow.dualPane && filesWindow.activePane === 1) {
            filesWindow.secondaryCursorIndex = idx
            filesWindow.secondaryAnchorIndex = anchorIdx
            filesWindow.secondarySelectedPaths = paths
        } else {
            filesWindow.cursorIndex = idx
            filesWindow.anchorIndex = anchorIdx
            filesWindow.selectedPaths = paths
        }
    }

    function moveActiveCursor(step, extendSelection) {
        const list = filesWindow.activePaneEntries()
        if (!Array.isArray(list) || list.length === 0) {
            return
        }
        let idx = filesWindow.activeCursorIndex()
        idx = Math.max(0, Math.min(list.length - 1, idx + step))
        const item = list[idx]
        if (!item || !item.path) {
            return
        }
        if (extendSelection) {
            const anchor = filesWindow.activeAnchorIndex() >= 0 ? filesWindow.activeAnchorIndex() : idx
            const range = filesWindow.selectRangeIndices(list, anchor, idx)
            filesWindow.setActiveCursorState(idx, anchor, range)
        } else {
            filesWindow.setActiveCursorState(idx, idx, [String(item.path)])
        }
        filesWindow.focusKeyboardRoot()
    }

    function activePrimaryView() {
        return filesWindow.gridView ? filesGrid : filesList
    }

    function clampPrimaryContentY(nextY) {
        const view = filesWindow.activePrimaryView()
        const maxY = Math.max(0, view.contentHeight - view.height)
        return Math.max(0, Math.min(maxY, nextY))
    }

    function lassoItemContentRect(idx) {
        if (idx < 0 || idx >= filesWindow.entries.length) {
            return null
        }
        if (filesWindow.gridView) {
            const cols = filesWindow.gridColumns()
            const col = idx % cols
            const row = Math.floor(idx / cols)
            return {
                x: 8 + col * filesGrid.cellWidth,
                y: 8 + row * filesGrid.cellHeight,
                w: filesGrid.cellWidth,
                h: filesGrid.cellHeight
            }
        }
        return {
            x: 6,
            y: 6 + idx * 46,
            w: Math.max(0, filesList.width),
            h: 42
        }
    }

    function lassoItemRect(idx) {
        const crect = filesWindow.lassoItemContentRect(idx)
        if (!crect) {
            return null
        }
        const view = filesWindow.activePrimaryView()
        return {
            x: crect.x - view.contentX,
            y: crect.y - view.contentY,
            w: crect.w,
            h: crect.h
        }
    }

    function updateLassoEdgeScrollVelocity(vy) {
        if (!filesWindow.lassoActive) {
            filesWindow.edgeScrollVelocity = 0
            return
        }
        const zone = 40
        if (vy < zone) {
            const ratio = Math.min(1, Math.max(0, (zone - vy) / zone))
            filesWindow.edgeScrollVelocity = -Math.round(6 + ratio * 22)
        } else if (vy > (contentPane.height - zone)) {
            const ratio = Math.min(1, Math.max(0, (vy - (contentPane.height - zone)) / zone))
            filesWindow.edgeScrollVelocity = Math.round(6 + ratio * 22)
        } else {
            filesWindow.edgeScrollVelocity = 0
        }
    }

    function refreshLassoGeometry() {
        const view = filesWindow.activePrimaryView()
        const anchorVx = filesWindow.lassoStartContentX - view.contentX
        const anchorVy = filesWindow.lassoStartContentY - view.contentY
        const curVx = filesWindow.lassoCurrentX
        const curVy = filesWindow.lassoCurrentY
        filesWindow.lassoStartX = anchorVx
        filesWindow.lassoStartY = anchorVy
        const x1 = Math.max(0, Math.min(anchorVx, curVx))
        const y1 = Math.max(0, Math.min(anchorVy, curVy))
        const x2 = Math.min(contentPane.width, Math.max(anchorVx, curVx))
        const y2 = Math.min(contentPane.height, Math.max(anchorVy, curVy))
        filesWindow.lassoX = x1
        filesWindow.lassoY = y1
        filesWindow.lassoW = Math.max(0, x2 - x1)
        filesWindow.lassoH = Math.max(0, y2 - y1)
    }

    function beginLasso(px, py, additive) {
        const view = filesWindow.activePrimaryView()
        filesWindow.lassoActive = true
        filesWindow.lassoMoved = false
        filesWindow.lassoStartContentX = px + view.contentX
        filesWindow.lassoStartContentY = py + view.contentY
        filesWindow.lassoCurrentX = px
        filesWindow.lassoCurrentY = py
        filesWindow.lassoStartX = px
        filesWindow.lassoStartY = py
        filesWindow.lassoX = px
        filesWindow.lassoY = py
        filesWindow.lassoW = 0
        filesWindow.lassoH = 0
        filesWindow.lassoBaseSelection = additive ? filesWindow.selectedPaths.slice() : []
        filesWindow.lassoAnchorItemIndex = -1
        filesWindow.edgeScrollVelocity = 0
    }

    function applyLassoSelection() {
        const view = filesWindow.activePrimaryView()
        const selected = filesWindow.lassoBaseSelection.slice()
        const curCX = filesWindow.lassoCurrentX + view.contentX
        const curCY = filesWindow.lassoCurrentY + view.contentY
        const lx1 = Math.min(filesWindow.lassoStartContentX, curCX)
        const ly1 = Math.min(filesWindow.lassoStartContentY, curCY)
        const lx2 = Math.max(filesWindow.lassoStartContentX, curCX)
        const ly2 = Math.max(filesWindow.lassoStartContentY, curCY)
        let firstIdx = -1
        let lastIdx = -1
        for (let i = 0; i < filesWindow.entries.length; i++) {
            const rect = filesWindow.lassoItemContentRect(i)
            if (!rect || !filesWindow.entries[i] || !filesWindow.entries[i].path) {
                continue
            }
            const intersects = rect.x < lx2 && (rect.x + rect.w) > lx1
                && rect.y < ly2 && (rect.y + rect.h) > ly1
            if (intersects) {
                const p = String(filesWindow.entries[i].path)
                if (selected.indexOf(p) === -1) {
                    selected.push(p)
                }
                if (firstIdx < 0) {
                    firstIdx = i
                }
                lastIdx = i
            }
        }
        filesWindow.selectedPaths = selected
        if (filesWindow.lassoAnchorItemIndex < 0 && firstIdx >= 0) {
            filesWindow.lassoAnchorItemIndex = firstIdx
            filesWindow.anchorIndex = firstIdx
        } else if (filesWindow.lassoAnchorItemIndex >= 0) {
            filesWindow.anchorIndex = filesWindow.lassoAnchorItemIndex
        }
        if (lastIdx >= 0) {
            filesWindow.cursorIndex = lastIdx
        }
    }

    function updateLasso(px, py) {
        if (!filesWindow.lassoActive) {
            return
        }
        const view = filesWindow.activePrimaryView()
        filesWindow.lassoCurrentX = px
        filesWindow.lassoCurrentY = py
        const dx = (px + view.contentX) - filesWindow.lassoStartContentX
        const dy = (py + view.contentY) - filesWindow.lassoStartContentY
        if (!filesWindow.lassoMoved && Math.abs(dx) < 5 && Math.abs(dy) < 5) {
            return
        }
        filesWindow.lassoMoved = true
        filesWindow.updateLassoEdgeScrollVelocity(py)
        filesWindow.refreshLassoGeometry()
        filesWindow.applyLassoSelection()
    }

    function finishLasso() {
        filesWindow.lassoActive = false
        filesWindow.lassoMoved = false
        filesWindow.lassoW = 0
        filesWindow.lassoH = 0
        filesWindow.edgeScrollVelocity = 0
        filesWindow.lassoAnchorItemIndex = -1
    }

    function handleLassoWheel(wheelEvent) {
        if (!filesWindow.lassoActive || filesWindow.showTrash) {
            return
        }
        let deltaY = 0
        if (wheelEvent.pixelDelta && wheelEvent.pixelDelta.y !== 0) {
            deltaY = -wheelEvent.pixelDelta.y * 2.0
        } else if (wheelEvent.angleDelta && wheelEvent.angleDelta.y !== 0) {
            deltaY = -(wheelEvent.angleDelta.y / 120.0) * 180.0
        }
        if (deltaY === 0) {
            return
        }
        deltaY = Math.max(-360, Math.min(360, deltaY))
        const view = filesWindow.activePrimaryView()
        const prevY = view.contentY
        view.contentY = filesWindow.clampPrimaryContentY(prevY + deltaY)
        wheelEvent.accepted = true
        if (view.contentY !== prevY || filesWindow.lassoMoved) {
            filesWindow.lassoMoved = true
            filesWindow.refreshLassoGeometry()
            filesWindow.applyLassoSelection()
        }
    }

    function tickLassoEdgeScroll() {
        if (!filesWindow.lassoActive || filesWindow.edgeScrollVelocity === 0) {
            return
        }
        const view = filesWindow.activePrimaryView()
        const prevY = view.contentY
        view.contentY = filesWindow.clampPrimaryContentY(prevY + filesWindow.edgeScrollVelocity)
        if (view.contentY === prevY) {
            filesWindow.edgeScrollVelocity = 0
            return
        }
        filesWindow.lassoMoved = true
        filesWindow.refreshLassoGeometry()
        filesWindow.applyLassoSelection()
    }

    function isValidDropDir(dirPath, draggedPaths) {
        return FormatHelper.isValidDropDirectory(dirPath, filesWindow.currentPath, draggedPaths)
    }

    function isSameParentDir(paths, targetDir) {
        if (!Array.isArray(paths) || paths.length === 0) {
            return true
        }
        return paths.every(function(p) {
            const s = String(p || "")
            const slash = s.lastIndexOf("/")
            const parentDir = slash > 0 ? s.slice(0, slash) : "/"
            return parentDir === targetDir
        })
    }

    function executeDroppedFiles(targetDir, paths, copyMode, isInternal) {
        const cleanTarget = String(targetDir || "").trim()
        if (cleanTarget.length === 0 || !Array.isArray(paths) || paths.length === 0) {
            return
        }
        if (!FormatHelper.isValidDropDirectory(cleanTarget, "", paths)) {
            return
        }
        if (filesWindow.isSameParentDir(paths, cleanTarget)) {
            return
        }
        const safeCopy = !isInternal || Boolean(copyMode)
        AetherBridge.requestFilesBatchOperate(safeCopy ? "copy" : "move", paths, cleanTarget, "skip", true)
    }

    function resolveDropFolderAt(paneX, paneY, draggedPaths) {
        if (paneX < 0 || paneX > contentPane.width || paneY < 0 || paneY > contentPane.height) {
            return ""
        }
        for (let i = 0; i < filesWindow.entries.length; i++) {
            const entry = filesWindow.entries[i]
            if (!entry || entry.kind !== "directory" || !entry.path) {
                continue
            }
            const rect = filesWindow.lassoItemRect(i)
            if (rect
                && paneX >= rect.x && paneX <= (rect.x + rect.w)
                && paneY >= rect.y && paneY <= (rect.y + rect.h)) {
                const dirPath = String(entry.path)
                if (filesWindow.isValidDropDir(dirPath, draggedPaths)) {
                    return dirPath
                }
                return ""
            }
        }
        return ""
    }

    function resolveDropTargetAt(rootX, rootY) {
        const crumbPt = rootCard.mapToItem(breadcrumbs, rootX, rootY)
        const crumbDir = breadcrumbs.segmentPathAt(crumbPt.x, crumbPt.y)
        if (crumbDir.length > 0 && filesWindow.isValidDropDir(crumbDir, filesWindow.itemDragPaths)) {
            return crumbDir
        }
        const panePt = rootCard.mapToItem(contentPane, rootX, rootY)
        return filesWindow.resolveDropFolderAt(panePt.x, panePt.y, filesWindow.itemDragPaths)
    }

    function beginItemDrag(rootX, rootY, paths, copyMode, unselectedIdx) {
        filesWindow.itemDragActive = true
        filesWindow.itemDragMoved = false
        filesWindow.itemDragPaths = Array.isArray(paths) ? paths.slice() : []
        filesWindow.itemDragStartX = rootX
        filesWindow.itemDragStartY = rootY
        filesWindow.itemDragX = rootX
        filesWindow.itemDragY = rootY
        filesWindow.itemDragCopyMode = Boolean(copyMode)
        filesWindow.itemDragUnselectedIndex = unselectedIdx === undefined ? -1 : Number(unselectedIdx)
        filesWindow.dropTargetPath = ""
    }

    function resetAfterNativeDrag() {
        filesWindow.nativeDragRunning = false
        nativeDragProxy.Drag.active = false
        filesWindow.contentDropHighlight = false
        filesWindow.finishItemDrag()
        filesWindow.focusKeyboardRoot()
    }

    function startNativeExternalDrag(rootX, rootY, paths, copyMode) {
        if (filesWindow.nativeDragRunning) {
            return
        }
        const uriList = FormatHelper.formatTextUriList(paths)
        if (uriList.length === 0) {
            filesWindow.finishItemDrag()
            return
        }
        filesWindow.itemDragActive = true
        filesWindow.itemDragMoved = true
        filesWindow.itemDragPaths = paths.slice()
        filesWindow.itemDragX = rootX
        filesWindow.itemDragY = rootY
        filesWindow.itemDragCopyMode = Boolean(copyMode)
        filesWindow.nativeDragRunning = true
        nativeDragProxy.x = Math.max(0, Math.min(rootCard.width - 1, rootX))
        nativeDragProxy.y = Math.max(0, Math.min(rootCard.height - 1, rootY))
        nativeDragProxy.Drag.mimeData = ({
            "text/uri-list": uriList,
            "application/x-aether-files-drag": copyMode ? "copy" : "move"
        })
        nativeDragProxy.Drag.active = true
        nativeDragProxy.Drag.startDrag(Qt.CopyAction | Qt.MoveAction)
        if (filesWindow.nativeDragRunning) {
            filesWindow.resetAfterNativeDrag()
        }
    }

    function updateItemDrag(rootX, rootY, copyMode) {
        if (!filesWindow.itemDragActive || filesWindow.nativeDragRunning) {
            return
        }
        const dx = rootX - filesWindow.itemDragStartX
        const dy = rootY - filesWindow.itemDragStartY
        const threshold = Math.max(4, Qt.styleHints.startDragDistance)
        if (!filesWindow.itemDragMoved && Math.abs(dx) < threshold && Math.abs(dy) < threshold) {
            return
        }
        if (filesWindow.itemDragUnselectedIndex >= 0 && filesWindow.itemDragPaths.length === 1) {
            filesWindow.selectedPaths = filesWindow.itemDragPaths.slice()
            filesWindow.cursorIndex = filesWindow.itemDragUnselectedIndex
            filesWindow.anchorIndex = filesWindow.itemDragUnselectedIndex
            filesWindow.itemDragUnselectedIndex = -1
        }
        const paths = filesWindow.itemDragPaths.slice()
        filesWindow.startNativeExternalDrag(rootX, rootY, paths, copyMode)
    }

    function finishItemDrag() {
        const result = {
            moved: filesWindow.itemDragMoved,
            target: filesWindow.dropTargetPath,
            paths: filesWindow.itemDragPaths.slice(),
            copyMode: filesWindow.itemDragCopyMode
        }
        filesWindow.itemDragActive = false
        filesWindow.itemDragMoved = false
        filesWindow.itemDragPaths = []
        filesWindow.dropTargetPath = ""
        filesWindow.itemDragCopyMode = false
        filesWindow.itemDragUnselectedIndex = -1
        filesWindow.contentDropHighlight = false
        return result
    }

    function cancelPointerInteractions() {
        filesWindow.finishLasso()
        if (filesWindow.nativeDragRunning) {
            nativeDragProxy.Drag.cancel()
        }
        filesWindow.finishItemDrag()
    }

    function dispatchWindowClose() {
        if (filesWindow.closeDispatched) {
            return
        }
        filesWindow.closeDispatched = true
        filesWindow.contextMenuOpen = false
        filterDebounceTimer.stop()
        filesWindow.cancelPointerInteractions()
        AetherBridge.setWindowFilesWatches(filesWindow.windowId, [])
        filesWindow.closeRequested()
    }

    function selectAllEntries() {
        const list = filesWindow.activePaneEntries()
        const all = []
        for (let i = 0; i < list.length; i++) {
            if (list[i] && list[i].path) {
                all.push(String(list[i].path))
            }
        }
        if (filesWindow.dualPane && filesWindow.activePane === 1) {
            filesWindow.secondarySelectedPaths = all
            filesWindow.secondaryAnchorIndex = all.length > 0 ? 0 : -1
        } else {
            filesWindow.selectedPaths = all
            filesWindow.anchorIndex = all.length > 0 ? 0 : -1
        }
    }

    function clearSelection() {
        filesWindow.selectedPaths = []
        filesWindow.anchorIndex = -1
        filesWindow.lassoActive = false
        filesWindow.lassoMoved = false
    }

    function clearActiveSelection() {
        if (filesWindow.dualPane && filesWindow.activePane === 1) {
            filesWindow.secondarySelectedPaths = []
        } else {
            filesWindow.clearSelection()
        }
    }

    function requestReload(offsetVal) {
        if (filesWindow.showTrash) {
            AetherBridge.requestListTrash()
            return
        }
        AetherBridge.requestListFilesDir(
            filesWindow.currentPath,
            filesWindow.showHidden,
            filesWindow.sortBy,
            filesWindow.descending,
            filesWindow.filterQuery,
            offsetVal || 0,
            filesWindow.pageLimit,
            filesWindow.windowId,
            filesWindow.dirsFirst
        )
    }

    readonly property var currentSubdirs: {
        const out = []
        const list = Array.isArray(filesWindow.entries) ? filesWindow.entries : []
        for (let i = 0; i < list.length; i++) {
            if (list[i] && list[i].kind === "directory" && list[i].name) {
                out.push(String(list[i].name))
            }
        }
        return out
    }

    function zoomGrid(delta) {
        const nextW = Math.max(96, Math.min(220, filesWindow.gridCellWidth + delta))
        filesWindow.gridCellWidth = nextW
        filesWindow.gridCellHeight = Math.round(nextW * 0.92)
    }

    function handleTypeAhead(ch) {
        if (!ch || ch.length !== 1) return false
        const list = filesWindow.activePaneEntries()
        if (!Array.isArray(list) || list.length === 0) return false
        filesWindow.typeAheadQuery = (filesWindow.typeAheadQuery + ch).toLowerCase()
        typeAheadResetTimer.restart()
        for (let i = 0; i < list.length; i++) {
            const name = list[i] && list[i].name ? String(list[i].name).toLowerCase() : ""
            if (name.indexOf(filesWindow.typeAheadQuery) === 0) {
                const p = String(list[i].path || "")
                filesWindow.setActiveCursorState(i, i, p.length > 0 ? [p] : [])
                return true
            }
        }
        return false
    }

    function pushHistory(targetPath) {
        const clean = String(targetPath || "").trim()
        if (clean.length === 0) {
            return
        }
        if (filesWindow.navHistoryIndex >= 0 && filesWindow.navHistory[filesWindow.navHistoryIndex] === clean) {
            return
        }
        const trimmed = filesWindow.navHistory.slice(0, filesWindow.navHistoryIndex + 1)
        trimmed.push(clean)
        filesWindow.navHistory = trimmed
        filesWindow.navHistoryIndex = trimmed.length - 1
    }

    function baseFolderTitle(p) {
        const clean = String(p || "").replace(/\/+$/, "")
        if (clean.length === 0) return "/"
        const idx = clean.lastIndexOf("/")
        return idx >= 0 ? clean.slice(idx + 1) : clean
    }

    function syncWatches() {
        if (filesWindow.showTrash) {
            AetherBridge.setWindowFilesWatches(filesWindow.windowId, [])
            return
        }
        const list = []
        if (filesWindow.currentPath.length > 0) list.push(filesWindow.currentPath)
        if (filesWindow.dualPane && filesWindow.secondaryPath.length > 0 && filesWindow.secondaryPath !== filesWindow.currentPath) {
            list.push(filesWindow.secondaryPath)
        }
        AetherBridge.setWindowFilesWatches(filesWindow.windowId, list)
    }

    function initFirstTab(initialPath) {
        if (filesWindow.tabs.length > 0) return
        const p = String(initialPath || filesWindow.homePath || "/")
        filesWindow.tabs = [{
            id: filesWindow.nextTabId,
            path: p,
            title: filesWindow.baseFolderTitle(p),
            history: [p],
            historyIndex: 0,
            sortBy: filesWindow.sortBy,
            descending: filesWindow.descending,
            filterQuery: "",
            gridView: filesWindow.gridView
        }]
        filesWindow.nextTabId += 1
        filesWindow.activeTabIndex = 0
    }

    function saveActiveTabState() {
        if (filesWindow.tabs.length === 0 || filesWindow.activeTabIndex < 0 || filesWindow.activeTabIndex >= filesWindow.tabs.length) {
            return
        }
        const copy = filesWindow.tabs.slice()
        const p = filesWindow.currentPath
        copy[filesWindow.activeTabIndex] = {
            id: copy[filesWindow.activeTabIndex].id,
            path: p,
            title: filesWindow.baseFolderTitle(p),
            history: filesWindow.navHistory.slice(),
            historyIndex: filesWindow.navHistoryIndex,
            sortBy: filesWindow.sortBy,
            descending: filesWindow.descending,
            filterQuery: filesWindow.filterQuery,
            gridView: filesWindow.gridView
        }
        filesWindow.tabs = copy
    }

    function addNewTab(pathStr) {
        filesWindow.saveActiveTabState()
        const p = String(pathStr || filesWindow.currentPath || filesWindow.homePath || "/")
        const copy = filesWindow.tabs.slice()
        copy.push({
            id: filesWindow.nextTabId,
            path: p,
            title: filesWindow.baseFolderTitle(p),
            history: [p],
            historyIndex: 0,
            sortBy: filesWindow.sortBy,
            descending: filesWindow.descending,
            filterQuery: "",
            gridView: filesWindow.gridView
        })
        filesWindow.nextTabId += 1
        filesWindow.tabs = copy
        filesWindow.switchToTab(copy.length - 1)
    }

    function switchToTab(idx) {
        if (idx < 0 || idx >= filesWindow.tabs.length) return
        filesWindow.saveActiveTabState()
        filesWindow.activeTabIndex = idx
        filesWindow.activePane = 0
        const t = filesWindow.tabs[idx]
        filesWindow.showTrash = false
        filesWindow.sortBy = String(t.sortBy || "name")
        filesWindow.descending = Boolean(t.descending)
        filesWindow.filterQuery = String(t.filterQuery || "")
        filesWindow.gridView = Boolean(t.gridView)
        filesWindow.navHistory = Array.isArray(t.history) ? t.history.slice() : [String(t.path)]
        filesWindow.navHistoryIndex = Math.max(0, Math.min(filesWindow.navHistory.length - 1, Number(t.historyIndex || 0)))
        filesWindow.clearSelection()
        filesWindow.pendingSnapshotTarget = "primary"
        AetherBridge.requestListFilesDir(String(t.path), filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, filesWindow.filterQuery, 0, filesWindow.pageLimit, filesWindow.windowId)
        filesWindow.syncWatches()
        if (filesWindow.showGit && String(t.path).length > 0) {
            AetherBridge.requestFilesGetGitStatus(String(t.path))
        }
    }

    function closeTabAt(idx) {
        if (filesWindow.tabs.length <= 1 || idx < 0 || idx >= filesWindow.tabs.length) return
        const copy = filesWindow.tabs.slice()
        const closed = copy.splice(idx, 1)[0]
        if (closed && closed.path) {
            const hist = filesWindow.closedTabs.slice()
            hist.push(String(closed.path))
            if (hist.length > 20) hist.shift()
            filesWindow.closedTabs = hist
        }
        filesWindow.tabs = copy
        const nextIdx = Math.max(0, Math.min(copy.length - 1, filesWindow.activeTabIndex >= idx ? filesWindow.activeTabIndex - 1 : filesWindow.activeTabIndex))
        filesWindow.activeTabIndex = nextIdx
        filesWindow.switchToTab(nextIdx)
    }

    function reopenLastClosedTab() {
        if (filesWindow.closedTabs.length === 0) return
        const hist = filesWindow.closedTabs.slice()
        const path = String(hist.pop() || "")
        filesWindow.closedTabs = hist
        if (path.length > 0) {
            filesWindow.addNewTab(path)
        }
    }

    function toggleDualPane() {
        filesWindow.dualPane = !filesWindow.dualPane
        if (filesWindow.dualPane && filesWindow.secondaryPath.length === 0) {
            filesWindow.navigateSecondary(filesWindow.currentPath)
        } else {
            if (!filesWindow.dualPane) filesWindow.activePane = 0
            filesWindow.syncWatches()
        }
    }

    function navigateSecondary(pathStr) {
        const clean = String(pathStr || filesWindow.currentPath || filesWindow.homePath || "/").trim()
        if (clean.length === 0) return
        filesWindow.secondaryPath = clean
        filesWindow.secondarySelectedPaths = []
        filesWindow.secondaryCursorIndex = 0
        filesWindow.secondaryAnchorIndex = -1
        if (filesWindow.snapshot && String(filesWindow.snapshot.current_path || "") === clean) {
            filesWindow.secondaryParentPath = filesWindow.parentPath
            filesWindow.secondaryEntries = filesWindow.entries.slice()
            filesWindow.pendingSnapshotTarget = ""
            filesWindow.syncWatches()
            return
        }
        filesWindow.pendingSnapshotTarget = "secondary"
        AetherBridge.requestListFilesDir(clean, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit, filesWindow.windowId)
        filesWindow.syncWatches()
        if (filesWindow.showGit && clean.length > 0) {
            AetherBridge.requestFilesGetGitStatus(clean)
        }
    }

    function activePanePath() {
        return (filesWindow.dualPane && filesWindow.activePane === 1 && filesWindow.secondaryPath.length > 0)
            ? filesWindow.secondaryPath
            : filesWindow.currentPath
    }

    function activePaneParentPath() {
        return (filesWindow.dualPane && filesWindow.activePane === 1)
            ? filesWindow.secondaryParentPath
            : filesWindow.parentPath
    }

    function activePaneEntries() {
        return (filesWindow.dualPane && filesWindow.activePane === 1)
            ? filesWindow.secondaryEntries
            : filesWindow.entries
    }

    function activePanePrimaryEntry() {
        if (filesWindow.dualPane && filesWindow.activePane === 1) {
            if (filesWindow.secondarySelectedPaths.length > 0) {
                const first = filesWindow.secondarySelectedPaths[0]
                for (let i = 0; i < filesWindow.secondaryEntries.length; i++) {
                    if (filesWindow.secondaryEntries[i] && String(filesWindow.secondaryEntries[i].path) === first) {
                        return filesWindow.secondaryEntries[i]
                    }
                }
            }
            return filesWindow.secondaryEntries.length > 0 ? filesWindow.secondaryEntries[0] : null
        }
        return filesWindow.primarySelectedEntry()
    }

    function oppositePanePath() {
        if (!filesWindow.dualPane) return ""
        return filesWindow.activePane === 1 ? filesWindow.currentPath : filesWindow.secondaryPath
    }

    function activePaneSelection() {
        if (filesWindow.dualPane && filesWindow.activePane === 1) {
            return filesWindow.secondarySelectedPaths.slice()
        }
        return filesWindow.activeSelectionPaths()
    }

    function navigateActivePane(targetPath) {
        if (filesWindow.dualPane && filesWindow.activePane === 1) {
            filesWindow.navigateSecondary(targetPath)
        } else {
            filesWindow.navigate(targetPath, true)
        }
    }

    function beginNewFile() {
        if (filesWindow.showTrash) {
            return
        }
        filesWindow.newFolderOpen = false
        filesWindow.renamingPath = ""
        filesWindow.newFileOpen = true
        const suggested = FormatHelper.defaultNewFileName(filesWindow.activePaneEntries())
        newFileInput.text = suggested
        newFileInput.forceActiveFocus()
        newFileInput.select(0, FormatHelper.stemEndIndex(suggested))
    }

    function submitNewFile() {
        const name = newFileInput.text.trim()
        if (name.length > 0) {
            AetherBridge.requestFilesCreateFile(filesWindow.activePanePath(), name)
        }
        filesWindow.newFileOpen = false
        filesWindow.focusKeyboardRoot()
    }

    function beginNewFolder() {
        if (filesWindow.showTrash) {
            return
        }
        filesWindow.newFileOpen = false
        filesWindow.renamingPath = ""
        filesWindow.newFolderOpen = true
        newFolderInput.text = ""
        newFolderInput.forceActiveFocus()
    }

    function transferAcrossPanes(cut) {
        if (!filesWindow.dualPane) return
        const sources = filesWindow.activePaneSelection()
        const dest = filesWindow.oppositePanePath()
        if (sources.length > 0 && dest.length > 0) {
            AetherBridge.requestFilesEnqueueTransfer(sources, dest, Boolean(cut))
        }
    }

    function addPathsToShelf(pathsList) {
        if (!Array.isArray(pathsList) || pathsList.length === 0) return
        const next = filesWindow.shelfPaths.slice()
        for (let i = 0; i < pathsList.length; i++) {
            const p = String(pathsList[i] || "").trim()
            if (p.length > 0 && next.indexOf(p) === -1) next.push(p)
        }
        filesWindow.shelfPaths = next
        filesWindow.shelfOpen = true
    }

    function removeShelfPath(pathStr) {
        const next = []
        for (let i = 0; i < filesWindow.shelfPaths.length; i++) {
            if (filesWindow.shelfPaths[i] !== pathStr) next.push(filesWindow.shelfPaths[i])
        }
        filesWindow.shelfPaths = next
    }

    function openBatchRename() {
        const paths = filesWindow.activePaneSelection()
        if (paths.length === 0 || filesWindow.showTrash) return
        filesWindow.batchRenamePaths = paths
        filesWindow.batchRenameOpen = true
    }

    function parseExtList(raw) {
        const parts = String(raw || "").split(",")
        const out = []
        for (let i = 0; i < parts.length; i++) {
            const item = parts[i].trim()
            if (item.length > 0) out.push(item)
        }
        return out
    }

    function refreshGitForActive() {
        if (filesWindow.showGit && !filesWindow.showTrash && filesWindow.activePanePath().length > 0) {
            AetherBridge.requestFilesGetGitStatus(filesWindow.activePanePath())
        }
    }

    function openDryRun(sourcesList, destDir, isMove) {
        if (!Array.isArray(sourcesList) || sourcesList.length === 0 || String(destDir || "").length === 0) {
            return
        }
        filesWindow.pendingSimSources = sourcesList.slice()
        AetherBridge.requestFilesSimulateTransfer(sourcesList, destDir, Boolean(isMove))
    }

    function openDuplicatesDialog() {
        filesWindow.dupOpen = true
        AetherBridge.clearFilesDuplicates()
    }

    function navigate(pathStr, recordHistory) {
        const clean = String(pathStr || "").trim()
        if (recordHistory !== false && clean.length > 0) {
            filesWindow.pushHistory(clean)
        }
        filesWindow.showTrash = false
        filesWindow.newFileOpen = false
        filesWindow.newFolderOpen = false
        filesWindow.renamingPath = ""
        filterDebounceTimer.stop()
        filesWindow.filterQuery = ""
        filesWindow.filterOpen = false
        AetherBridge.clearFilesSearchResults()
        filesWindow.cursorIndex = 0
        filesWindow.clearSelection()
        filesWindow.statusBanner = ""
        filesWindow.statusIsError = false
        breadcrumbs.editMode = false
        filesWindow.activePane = 0
        filesWindow.pendingSnapshotTarget = "primary"
        AetherBridge.clearFilesQuickLook()
        AetherBridge.requestListFilesDir(clean, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit, filesWindow.windowId)
        if (filesWindow.tabs.length > 0 && filesWindow.activeTabIndex >= 0 && filesWindow.activeTabIndex < filesWindow.tabs.length) {
            const copy = filesWindow.tabs.slice()
            copy[filesWindow.activeTabIndex] = {
                id: copy[filesWindow.activeTabIndex].id,
                path: clean,
                title: filesWindow.baseFolderTitle(clean),
                history: filesWindow.navHistory.slice(),
                historyIndex: filesWindow.navHistoryIndex,
                sortBy: filesWindow.sortBy,
                descending: filesWindow.descending,
                filterQuery: "",
                gridView: filesWindow.gridView
            }
            filesWindow.tabs = copy
        }
        filesWindow.syncWatches()
        if (filesWindow.showGit && clean.length > 0) {
            AetherBridge.requestFilesGetGitStatus(clean)
        }
    }

    function goBack() {
        if (filesWindow.navHistoryIndex > 0) {
            filesWindow.navHistoryIndex -= 1
            filesWindow.navigate(filesWindow.navHistory[filesWindow.navHistoryIndex], false)
        }
    }

    function goForward() {
        if (filesWindow.navHistoryIndex + 1 < filesWindow.navHistory.length) {
            filesWindow.navHistoryIndex += 1
            filesWindow.navigate(filesWindow.navHistory[filesWindow.navHistoryIndex], false)
        }
    }

    function openTrashView() {
        filesWindow.showTrash = true
        filesWindow.newFileOpen = false
        filesWindow.newFolderOpen = false
        filterDebounceTimer.stop()
        filesWindow.renamingPath = ""
        filesWindow.filterOpen = false
        filesWindow.clearSelection()
        filesWindow.cursorIndex = 0
        filesWindow.statusBanner = ""
        AetherBridge.clearFilesQuickLook()
        AetherBridge.setWindowFilesWatches(filesWindow.windowId, [])
        AetherBridge.requestListTrash()
    }

    function cycleSort() {
        if (filesWindow.sortBy === "name") {
            filesWindow.sortBy = "size"
        } else if (filesWindow.sortBy === "size") {
            filesWindow.sortBy = "modified"
        } else if (filesWindow.sortBy === "modified") {
            filesWindow.sortBy = "type"
        } else {
            filesWindow.sortBy = "name"
        }
        filesWindow.requestReload(0)
    }

    function triggerQuickLookSelected() {
        if (filesWindow.showTrash) {
            return
        }
        if (filesWindow.quickLook) {
            AetherBridge.clearFilesQuickLook()
            filesWindow.focusKeyboardRoot()
            return
        }
        const entry = filesWindow.activePanePrimaryEntry()
        if (entry && entry.path) {
            AetherBridge.requestQuickLook(String(entry.path))
        }
    }

    function activateEntry(entry) {
        if (!entry) {
            return
        }
        if (entry.kind === "directory") {
            filesWindow.navigateActivePane(String(entry.path))
        } else {
            AetherBridge.requestOpenFileEntry(String(entry.path))
        }
    }

    function beginRenameSelected() {
        const entry = filesWindow.activePanePrimaryEntry()
        if (entry && entry.path) {
            filesWindow.newFileOpen = false
            filesWindow.newFolderOpen = false
            filesWindow.renamingPath = String(entry.path)
            filesWindow.renamingIsDir = entry.kind === "directory"
            renameInput.text = String(entry.name || "")
            renameInput.forceActiveFocus()
            if (entry.kind === "directory") {
                renameInput.selectAll()
            } else {
                renameInput.select(0, FormatHelper.stemEndIndex(renameInput.text))
            }
        }
    }

    function requestTrashSelected() {
        const paths = filesWindow.activePaneSelection()
        if (paths.length > 0) {
            AetherBridge.requestFilesBatchOperate("trash", paths, "", "skip", true)
        }
        filesWindow.clearActiveSelection()
    }

    function requestPermanentDeletePrompt() {
        const paths = filesWindow.activePaneSelection()
        if (paths.length > 0) {
            filesWindow.pendingDeletePaths = paths
        }
    }

    function requestTrashBatch(pathsList) {
        if (Array.isArray(pathsList) && pathsList.length > 0) {
            AetherBridge.requestFilesBatchOperate("trash", pathsList, "", "skip", true)
        }
    }

    function isArchiveEntry(entry) {
        if (!entry || entry.kind === "directory") {
            return false
        }
        const n = String(entry.name || "").toLowerCase()
        return n.endsWith(".zip") || n.endsWith(".tar.gz") || n.endsWith(".tgz")
            || n.endsWith(".tar.xz") || n.endsWith(".txz") || n.endsWith(".tar.zst")
            || n.endsWith(".tzst") || n.endsWith(".7z")
    }

    function openContextMenu(px, py, isEntry, isSingle, isArchive, count) {
        filesWindow.ctxMenuX = px
        filesWindow.ctxMenuY = py
        filesWindow.ctxMenuOnEntry = Boolean(isEntry)
        filesWindow.ctxMenuSingle = Boolean(isSingle)
        filesWindow.ctxMenuArchive = Boolean(isArchive)
        filesWindow.ctxMenuCount = count
        filesWindow.ctxMenuSeq += 1
        filesWindow.contextMenuOpen = true
    }

    function handleContextMenu(px, py, idx, entry) {
        filesWindow.activePane = 0
        if (entry && entry.path) {
            const pathStr = String(entry.path)
            if (!filesWindow.isPathSelected(pathStr)) {
                filesWindow.selectedPaths = [pathStr]
                filesWindow.cursorIndex = idx
                filesWindow.anchorIndex = idx
            }
            const count = filesWindow.selectedPaths.length
            filesWindow.openContextMenu(px, py, true, count === 1, filesWindow.isArchiveEntry(entry), count)
        } else {
            filesWindow.openContextMenu(px, py, false, false, false, 0)
        }
    }

    function handleSecondaryContextMenu(px, py, idx, entry) {
        filesWindow.activePane = 1
        if (entry && entry.path) {
            const pathStr = String(entry.path)
            if (filesWindow.secondarySelectedPaths.indexOf(pathStr) === -1) {
                filesWindow.secondarySelectedPaths = [pathStr]
                filesWindow.secondaryCursorIndex = idx
                filesWindow.secondaryAnchorIndex = idx
            }
            const count = filesWindow.secondarySelectedPaths.length
            filesWindow.openContextMenu(px, py, true, count === 1, filesWindow.isArchiveEntry(entry), count)
        } else {
            filesWindow.openContextMenu(px, py, false, false, false, 0)
        }
    }

    function handleEscape() {
        if (filesWindow.itemDragActive || filesWindow.lassoActive) {
            filesWindow.cancelPointerInteractions()
            filesWindow.focusKeyboardRoot()
            return
        }
        if (AetherBridge.filesTransferSimulation !== null) {
            AetherBridge.clearFilesTransferSimulation()
            filesWindow.pendingSimSources = []
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.dupOpen) {
            if (AetherBridge.filesDuplicatesBusy) {
                AetherBridge.requestFilesFindDuplicatesCancel(filesWindow.lastDupReqId)
            }
            filesWindow.dupOpen = false
            AetherBridge.clearFilesDuplicates()
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.batchRenameOpen) {
            filesWindow.batchRenameOpen = false
            AetherBridge.clearFilesBatchRenamePreview()
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.activeConflictJob !== null) {
            AetherBridge.requestFilesJobCancel(Number(filesWindow.activeConflictJob.id))
            return
        }
        if (AetherBridge.filesProperties !== null) {
            AetherBridge.clearFilesProperties()
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.pendingArchivePaths.length > 0) {
            filesWindow.pendingArchivePaths = []
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.pendingDeletePaths.length > 0) {
            filesWindow.pendingDeletePaths = []
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.contextMenuOpen) {
            filesWindow.contextMenuOpen = false
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.quickLook) {
            AetherBridge.clearFilesQuickLook()
            return
        }
        if (breadcrumbs.editMode) {
            breadcrumbs.endEdit()
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.filterOpen) {
            filterDebounceTimer.stop()
            if (AetherBridge.filesSearchBusy) {
                AetherBridge.requestFilesSearchCancel(filesWindow.lastSearchReqId)
            }
            filesWindow.filterOpen = false
            filesWindow.filterQuery = ""
            AetherBridge.clearFilesSearchResults()
            filesWindow.requestReload(0)
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.shelfOpen) {
            filesWindow.shelfOpen = false
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.termLogOpen) {
            filesWindow.termLogOpen = false
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.newFileOpen) {
            filesWindow.newFileOpen = false
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.newFolderOpen) {
            filesWindow.newFolderOpen = false
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.renamingPath.length > 0) {
            filesWindow.renamingPath = ""
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.dualPane && filesWindow.activePane === 1 && filesWindow.secondarySelectedPaths.length > 1) {
            filesWindow.secondarySelectedPaths = []
            filesWindow.focusKeyboardRoot()
            return
        }
        if (filesWindow.selectedPaths.length > 1) {
            filesWindow.clearSelection()
            filesWindow.focusKeyboardRoot()
            return
        }
        filesWindow.dispatchWindowClose()
    }

    function applyPendingSelection(entriesList, isSecondary) {
        if (filesWindow.pendingSelectPath.length === 0 || !Array.isArray(entriesList)) {
            return
        }
        const target = filesWindow.pendingSelectPath
        for (let i = 0; i < entriesList.length; i++) {
            if (entriesList[i] && String(entriesList[i].path || "") === target) {
                if (isSecondary) {
                    filesWindow.secondarySelectedPaths = [target]
                } else {
                    filesWindow.selectedPaths = [target]
                    filesWindow.cursorIndex = i
                    filesWindow.anchorIndex = i
                }
                filesWindow.pendingSelectPath = ""
                return
            }
        }
    }

    Connections {
        target: AetherBridge
        function onFilesActionRevisionChanged() {
            filesWindow.statusBanner = AetherBridge.filesActionError
            filesWindow.statusIsError = AetherBridge.filesActionError.length > 0
            const rep = AetherBridge.filesActionReport
            if (!filesWindow.statusIsError && rep && rep.ok && rep.action === "copy_path") {
                filesWindow.setInfoNotice(AetherI18n.t("files_copy_notice"))
            }
        }
        function onFilesActionReportChanged() {
            const rep = AetherBridge.filesActionReport
            if (!rep) {
                return
            }
            if (rep.action === "copy_path" && rep.ok) {
                filesWindow.setInfoNotice(AetherI18n.t("files_copy_notice"))
                return
            }
            if (!rep.ok) {
                return
            }
            if ((rep.action === "create_file" || rep.action === "create_dir")
                && Array.isArray(rep.created_paths) && rep.created_paths.length > 0) {
                filesWindow.pendingSelectPath = String(rep.created_paths[0])
            } else if (rep.action === "rename" && Array.isArray(rep.moved_paths) && rep.moved_paths.length > 0) {
                const dst = String(rep.moved_paths[0])
                filesWindow.pendingSelectPath = dst
                if (filesWindow.quickLook) {
                    AetherBridge.requestQuickLook(dst)
                }
            }
        }
        function onFilesBatchReportChanged() {
            const report = AetherBridge.filesBatchReport
            if (!report) {
                return
            }
            filesWindow.requestReload(0)
            if (Array.isArray(report.failures) && report.failures.length > 0) {
                const first = report.failures[0]
                filesWindow.statusBanner = String(first && first.error ? first.error : AetherI18n.t("files_job_failed"))
                filesWindow.statusIsError = true
                filesWindow.clearActiveSelection()
                return
            }
            const done = Array.isArray(report.completed_paths) ? report.completed_paths.length : 0
            if (done > 0) {
                filesWindow.setInfoNotice(AetherI18n.t("files_job_completed") + " · " + String(done))
                filesWindow.clearActiveSelection()
            }
        }
        function onFilesWindowSnapshotReady(targetWindowId, snap, appendPage) {
            if (!snap || !snap.current_path) return
            const snapPath = String(snap.current_path)
            if (targetWindowId > 0 && targetWindowId !== filesWindow.windowId) {
                return
            }
            if (targetWindowId === 0) {
                const matchesPrimary = snapPath === filesWindow.currentPath
                const matchesSecondary = filesWindow.dualPane && snapPath === filesWindow.secondaryPath
                if (!matchesPrimary && !matchesSecondary) {
                    return
                }
            }
            if (filesWindow.homePath.length === 0) {
                filesWindow.homePath = snapPath
            }
            if (filesWindow.dualPane && filesWindow.pendingSnapshotTarget === "secondary") {
                filesWindow.secondaryPath = snapPath
                filesWindow.secondaryParentPath = snap.parent_path ? String(snap.parent_path) : ""
                filesWindow.secondaryEntries = Array.isArray(snap.entries) ? snap.entries : []
                filesWindow.pendingSnapshotTarget = ""
                filesWindow.applyPendingSelection(filesWindow.secondaryEntries, true)
                return
            }
            if (filesWindow.dualPane && snapPath === filesWindow.secondaryPath && snapPath !== filesWindow.currentPath) {
                filesWindow.secondaryParentPath = snap.parent_path ? String(snap.parent_path) : ""
                filesWindow.secondaryEntries = Array.isArray(snap.entries) ? snap.entries : []
                filesWindow.applyPendingSelection(filesWindow.secondaryEntries, true)
                return
            }
            if (appendPage
                && filesWindow.primarySnapshot
                && filesWindow.primarySnapshot.current_path === snapPath
                && Number(snap.offset || 0) > 0
                && Array.isArray(filesWindow.primarySnapshot.entries)
                && Array.isArray(snap.entries)) {
                filesWindow.primarySnapshot = Object.assign({}, snap, {
                    entries: filesWindow.primarySnapshot.entries.concat(snap.entries)
                })
            } else {
                filesWindow.primarySnapshot = snap
            }
            if (filesWindow.dualPane && snapPath === filesWindow.secondaryPath) {
                filesWindow.secondaryParentPath = snap.parent_path ? String(snap.parent_path) : ""
                filesWindow.secondaryEntries = Array.isArray(snap.entries) ? snap.entries : []
            }
            if (filesWindow.pendingSnapshotTarget === "primary") {
                filesWindow.pendingSnapshotTarget = ""
            }
            if (filesWindow.tabs.length === 0) {
                filesWindow.initFirstTab(snapPath)
            } else {
                filesWindow.saveActiveTabState()
            }
            if (filesWindow.navHistory.length === 0 && snapPath.length > 0) {
                filesWindow.pushHistory(snapPath)
            }
            filesWindow.applyPendingSelection(filesWindow.entries, false)
            filesWindow.syncWatches()
        }
    }

    title: "AetherFiles — " + filesWindow.baseFolderTitle(filesWindow.currentPath)
    implicitWidth: filesWindow.dualPane
        ? Math.min(1380, Math.max(840, (Screen.width > 0 ? Screen.width : 1280) - 96))
        : Math.min(1080, Math.max(740, (Screen.width > 0 ? Screen.width : 1280) - 140))
    implicitHeight: Math.min(700, Math.max(480, (Screen.height > 0 ? Screen.height : 800) - 110))
    minimumSize: Qt.size(660, 440)
    visible: true
    color: "transparent"

    onClosed: filesWindow.dispatchWindowClose()

    Component.onCompleted: {
        AetherBridge.clearFilesQuickLook()
        AetherBridge.clearFilesOpenWith()
        AetherBridge.clearFilesProperties()
        AetherBridge.clearFilesHashResult()
        AetherBridge.clearFilesTransferSimulation()
        AetherBridge.clearFilesDuplicates()
        AetherBridge.clearFilesSearchResults()
        AetherBridge.clearFilesBatchRenamePreview()
        AetherBridge.requestFilesGetUserDirs()
        AetherBridge.requestFilesArchiveCapabilities()
        AetherBridge.requestFilesListMounts()
        AetherBridge.requestFilesGetTerminalHistory()
        const startDir = filesWindow.initialPath.length > 0 ? filesWindow.initialPath : filesWindow.homePath
        if (startDir.length > 0) {
            filesWindow.initFirstTab(startDir)
            filesWindow.pushHistory(startDir)
            AetherBridge.setWindowFilesWatches(filesWindow.windowId, [startDir])
            if (filesWindow.showGit) {
                AetherBridge.requestFilesGetGitStatus(startDir)
            }
        }
        filesWindow.pendingSnapshotTarget = "primary"
        AetherBridge.requestListFilesDir(startDir, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit, filesWindow.windowId)
        AetherBridge.requestListTrash()
        filesWindow.focusKeyboardRoot()
    }

    Component.onDestruction: {
        filterDebounceTimer.stop()
        AetherBridge.setWindowFilesWatches(filesWindow.windowId, [])
        if (filesWindow.lastSearchReqId > 0 && AetherBridge.filesSearchBusy) {
            AetherBridge.requestFilesSearchCancel(filesWindow.lastSearchReqId)
        }
        if (filesWindow.lastDupReqId > 0 && AetherBridge.filesDuplicatesBusy) {
            AetherBridge.requestFilesFindDuplicatesCancel(filesWindow.lastDupReqId)
        }
    }

    FocusScope {
        id: filesShell
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        focus: true

        Item {
            id: keySink
            focus: true
        }

        Timer {
            id: infoBannerTimer
            interval: 2200
            repeat: false
            running: false
            onTriggered: filesWindow.infoBanner = ""
        }

        Timer {
            id: filterDebounceTimer
            interval: 120
            repeat: false
            running: false
            onTriggered: {
                if (!filesWindow.showTrash) {
                    filesWindow.requestReload(0)
                }
            }
        }

        Keys.onEscapePressed: filesWindow.handleEscape()
        Keys.onPressed: function(event) {
            const ctrl = Boolean(event.modifiers & Qt.ControlModifier)
            const shift = Boolean(event.modifiers & Qt.ShiftModifier)
            const alt = Boolean(event.modifiers & Qt.AltModifier)
            if (event.key === Qt.Key_Q && ctrl && !shift && !alt && !filesWindow.hasOpenModal) {
                filesWindow.dispatchWindowClose()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F4 && alt) {
                filesWindow.dispatchWindowClose()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_N && ctrl && !shift && !alt && !filesWindow.anyInputFocused) {
                AetherBridge.requestNewFilesWindow(filesWindow.activePanePath())
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_T && ctrl && shift && !filesWindow.anyInputFocused) {
                filesWindow.reopenLastClosedTab()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_T && ctrl && !shift && !filesWindow.anyInputFocused) {
                filesWindow.addNewTab(filesWindow.currentPath)
                event.accepted = true
                return
            }
            if (ctrl && !shift && !alt && !filesWindow.anyInputFocused && event.key >= Qt.Key_1 && event.key <= Qt.Key_9) {
                const tabIdx = event.key - Qt.Key_1
                if (tabIdx < filesWindow.tabs.length) {
                    filesWindow.switchToTab(tabIdx)
                }
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Tab && !ctrl && !shift && !alt && filesWindow.dualPane && !filesWindow.anyInputFocused) {
                filesWindow.activePane = filesWindow.activePane === 0 ? 1 : 0
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_W && ctrl && !shift && !filesWindow.anyInputFocused) {
                filesWindow.closeTabAt(filesWindow.activeTabIndex)
                event.accepted = true
                return
            }
            if ((event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) && ctrl) {
                if (filesWindow.tabs.length > 1) {
                    const step = (event.key === Qt.Key_Backtab || shift) ? -1 : 1
                    const nextIdx = (filesWindow.activeTabIndex + step + filesWindow.tabs.length) % filesWindow.tabs.length
                    filesWindow.switchToTab(nextIdx)
                }
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_B && ctrl && !filesWindow.anyInputFocused) {
                filesWindow.shelfOpen = !filesWindow.shelfOpen
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_J && ctrl && !filesWindow.anyInputFocused) {
                filesWindow.termLogOpen = !filesWindow.termLogOpen
                event.accepted = true
                return
            }
            if (((event.key === Qt.Key_D && ctrl && shift) || (event.key === Qt.Key_D && alt))
                && !filesWindow.anyInputFocused) {
                filesWindow.openDuplicatesDialog()
                event.accepted = true
                return
            }
            if (((event.key === Qt.Key_N && ctrl && shift) || (event.key === Qt.Key_N && alt))
                && !filesWindow.anyInputFocused && !filesWindow.showTrash) {
                filesWindow.beginNewFile()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F3 && !filesWindow.anyInputFocused) {
                filesWindow.toggleDualPane()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F4 && !alt && !filesWindow.anyInputFocused) {
                AetherBridge.requestFilesOpenTerminal(filesWindow.activePanePath())
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F5 && shift && filesWindow.dualPane && !filesWindow.anyInputFocused) {
                filesWindow.openDryRun(filesWindow.activePaneSelection(), filesWindow.oppositePanePath(), false)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F6 && shift && filesWindow.dualPane && !filesWindow.anyInputFocused) {
                filesWindow.openDryRun(filesWindow.activePaneSelection(), filesWindow.oppositePanePath(), true)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F5 && filesWindow.dualPane && !filesWindow.anyInputFocused) {
                filesWindow.transferAcrossPanes(false)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F6 && filesWindow.dualPane && !filesWindow.anyInputFocused) {
                filesWindow.transferAcrossPanes(true)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_L && ctrl && !filesWindow.showTrash) {
                breadcrumbs.beginEdit()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F && ctrl && !filesWindow.showTrash) {
                filesWindow.filterOpen = true
                filesWindow.searchFocusSeq += 1
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_H && ctrl && !filesWindow.showTrash && !filesWindow.anyInputFocused) {
                filesWindow.showHidden = !filesWindow.showHidden
                filesWindow.requestReload(0)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Left && alt && !filesWindow.anyInputFocused) {
                filesWindow.goBack()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Right && alt && !filesWindow.anyInputFocused) {
                filesWindow.goForward()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Up && alt && !filesWindow.showTrash && !filesWindow.anyInputFocused) {
                const upTarget = filesWindow.activePaneParentPath()
                if (upTarget.length > 0) {
                    filesWindow.navigateActivePane(upTarget)
                }
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Z && ctrl && shift && !filesWindow.anyInputFocused) {
                AetherBridge.requestFilesRedo()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Z && ctrl && !filesWindow.anyInputFocused) {
                AetherBridge.requestFilesUndo()
                event.accepted = true
                return
            }
            if ((event.key === Qt.Key_Plus || event.key === Qt.Key_Equal) && ctrl && filesWindow.gridView && !filesWindow.anyInputFocused) {
                filesWindow.zoomGrid(16)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Minus && ctrl && filesWindow.gridView && !filesWindow.anyInputFocused) {
                filesWindow.zoomGrid(-16)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_0 && ctrl && filesWindow.gridView && !filesWindow.anyInputFocused) {
                filesWindow.gridCellWidth = 132
                filesWindow.gridCellHeight = 122
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Y && ctrl && !filesWindow.anyInputFocused) {
                AetherBridge.requestFilesRedo()
                event.accepted = true
                return
            }
            if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && alt && !filesWindow.showTrash && !filesWindow.anyInputFocused) {
                const entry = filesWindow.activePanePrimaryEntry()
                if (entry && entry.path) {
                    AetherBridge.requestFilesGetProperties(String(entry.path))
                }
                event.accepted = true
                return
            }
            if (filesWindow.anyInputFocused || filesWindow.showTrash || filesWindow.contextMenuOpen || filesWindow.pendingDeletePaths.length > 0 || filesWindow.pendingArchivePaths.length > 0 || AetherBridge.filesProperties !== null || filesWindow.activeConflictJob !== null) {
                return
            }
            if ((event.key === Qt.Key_A || event.key === Qt.Key_E) && ctrl && !shift && !alt) {
                filesWindow.selectAllEntries()
                event.accepted = true
            } else if (event.key === Qt.Key_C && ctrl && shift && !alt) {
                filesWindow.copySelectedText("absolute")
                event.accepted = true
            } else if (event.key === Qt.Key_C && ctrl && !shift) {
                AetherBridge.requestFilesClipboardSet(filesWindow.activePaneSelection(), false)
                event.accepted = true
            } else if (event.key === Qt.Key_X && ctrl && !shift) {
                AetherBridge.requestFilesClipboardSet(filesWindow.activePaneSelection(), true)
                event.accepted = true
            } else if (event.key === Qt.Key_V && ctrl && !shift) {
                AetherBridge.requestFilesClipboardPaste(filesWindow.activePanePath())
                event.accepted = true
            } else if (event.key === Qt.Key_D && ctrl && !shift) {
                filesWindow.toggleFavoriteCurrent()
                event.accepted = true
            } else if (event.key === Qt.Key_F2 && shift) {
                filesWindow.openBatchRename()
                event.accepted = true
            } else if (event.key === Qt.Key_F2) {
                filesWindow.beginRenameSelected()
                event.accepted = true
            } else if (event.key === Qt.Key_Delete && shift) {
                filesWindow.requestPermanentDeletePrompt()
                event.accepted = true
            } else if (event.key === Qt.Key_Delete) {
                filesWindow.requestTrashSelected()
                event.accepted = true
            } else if (event.key === Qt.Key_Space) {
                filesWindow.triggerQuickLookSelected()
                event.accepted = true
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                filesWindow.activateEntry(filesWindow.activePanePrimaryEntry())
                event.accepted = true
            } else if (event.key === Qt.Key_Up) {
                const grid = filesWindow.gridView && filesWindow.activePane === 0
                filesWindow.moveActiveCursor(grid ? -filesWindow.gridColumns() : -1, shift)
                event.accepted = true
            } else if (event.key === Qt.Key_Down) {
                const grid = filesWindow.gridView && filesWindow.activePane === 0
                filesWindow.moveActiveCursor(grid ? filesWindow.gridColumns() : 1, shift)
                event.accepted = true
            } else if (event.key === Qt.Key_Left && filesWindow.gridView && filesWindow.activePane === 0) {
                filesWindow.moveActiveCursor(AetherBridge.isRtl ? 1 : -1, shift)
                event.accepted = true
            } else if (event.key === Qt.Key_Right && filesWindow.gridView && filesWindow.activePane === 0) {
                filesWindow.moveActiveCursor(AetherBridge.isRtl ? -1 : 1, shift)
                event.accepted = true
            } else if (event.key === Qt.Key_Home) {
                filesWindow.moveActiveCursor(-99999, shift)
                event.accepted = true
            } else if (event.key === Qt.Key_End) {
                filesWindow.moveActiveCursor(99999, shift)
                event.accepted = true
            } else if (!ctrl && !alt && event.text && event.text.length === 1 && /^[a-zA-Z0-9._\- ]$/.test(event.text)) {
                if (filesWindow.handleTypeAhead(event.text)) {
                    event.accepted = true
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: function(mouse) {
                if (mouse.button === Qt.BackButton) {
                    filesWindow.goBack()
                } else if (mouse.button === Qt.ForwardButton) {
                    filesWindow.goForward()
                } else {
                    filesWindow.focusKeyboardRoot()
                }
            }
        }

        AetherGlassCard {
            id: rootCard
            anchors.fill: parent
            cardRadius: filesWindow.cardRadius
            padding: 14
            popoverSurface: true
            showGlow: true

            RowLayout {
                anchors.fill: parent
                spacing: 12

                Rectangle {
                    Layout.preferredWidth: 184
                    Layout.fillHeight: true
                    radius: filesWindow.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 10
                        spacing: 6

                        AetherIconLabel {
                            icon: "\uf07c"
                            text: AetherI18n.t("files_title")
                            iconColor: filesWindow.safeAccent
                            textColor: AetherBridge.onSurface
                            iconSize: 14
                            fontSize: 13
                            bold: true
                        }

                        Text {
                            text: AetherI18n.t("files_places")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.bold: true
                            Layout.topMargin: 6
                        }

                        Repeater {
                            model: filesWindow.userPlaces

                            AetherButton {
                                id: placeBtn
                                required property var modelData
                                readonly property string targetDir: String(placeBtn.modelData.path || "")
                                Layout.fillWidth: true
                                implicitHeight: 28
                                fontSize: 11
                                variant: "ghost"
                                icon: String(placeBtn.modelData.icon)
                                text: String(placeBtn.modelData.label)
                                active: !filesWindow.showTrash && placeBtn.targetDir.length > 0 && filesWindow.currentPath === placeBtn.targetDir
                                onClicked: {
                                    if (placeBtn.targetDir.length > 0) {
                                        filesWindow.navigate(placeBtn.targetDir, true)
                                    }
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                        }

                        Text {
                            visible: filesWindow.favoritePaths.length > 0
                            text: AetherI18n.t("files_favorites")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.bold: true
                            Layout.topMargin: 6
                        }

                        Repeater {
                            model: filesWindow.favoritePaths

                            RowLayout {
                                id: favoriteRow
                                required property var modelData
                                readonly property string targetDir: String(favoriteRow.modelData || "")
                                Layout.fillWidth: true
                                spacing: 2

                                AetherButton {
                                    Layout.fillWidth: true
                                    implicitHeight: 26
                                    horizontalPadding: 6
                                    fontSize: 10
                                    variant: "ghost"
                                    icon: "\uf005"
                                    text: filesWindow.baseFolderTitle(favoriteRow.targetDir)
                                    active: !filesWindow.showTrash && filesWindow.currentPath === favoriteRow.targetDir
                                    onClicked: {
                                        if (favoriteRow.targetDir.length > 0) {
                                            filesWindow.navigate(favoriteRow.targetDir, true)
                                        }
                                        filesWindow.focusKeyboardRoot()
                                    }
                                }

                                AetherButton {
                                    implicitWidth: 22
                                    implicitHeight: 22
                                    horizontalPadding: 2
                                    fontSize: 9
                                    variant: "ghost"
                                    icon: "\uf00d"
                                    onClicked: filesWindow.removeFavoritePath(favoriteRow.targetDir)
                                }
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 1
                            color: AetherBridge.outline
                            Layout.topMargin: 4
                            Layout.bottomMargin: 4
                        }

                        AetherButton {
                            Layout.fillWidth: true
                            implicitHeight: 28
                            fontSize: 11
                            variant: "ghost"
                            icon: "\uf1f8"
                            text: AetherI18n.t("files_trash") + (filesWindow.trashCount > 0 ? (" (" + filesWindow.trashCount + ")") : "")
                            active: filesWindow.showTrash
                            onClicked: filesWindow.openTrashView()
                        }

                        Rectangle {
                            visible: Array.isArray(AetherBridge.filesMounts) && AetherBridge.filesMounts.length > 0
                            Layout.fillWidth: true
                            implicitHeight: 1
                            color: AetherBridge.outline
                            Layout.topMargin: 4
                            Layout.bottomMargin: 4
                        }

                        Text {
                            visible: Array.isArray(AetherBridge.filesMounts) && AetherBridge.filesMounts.length > 0
                            text: AetherI18n.t("files_devices_title")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.bold: true
                        }

                        Repeater {
                            model: Array.isArray(AetherBridge.filesMounts) ? AetherBridge.filesMounts : []

                            RowLayout {
                                id: devRow
                                required property var modelData
                                Layout.fillWidth: true
                                spacing: 2

                                AetherButton {
                                    Layout.fillWidth: true
                                    implicitHeight: 26
                                    horizontalPadding: 6
                                    fontSize: 10
                                    variant: "ghost"
                                    icon: "\uf287"
                                    text: String(devRow.modelData.label || devRow.modelData.name || "")
                                    onClicked: {
                                        if (devRow.modelData.mount_point) {
                                            filesWindow.navigate(String(devRow.modelData.mount_point), true)
                                        } else {
                                            AetherBridge.requestFilesMountDevice(String(devRow.modelData.device_path))
                                        }
                                    }
                                }

                                AetherButton {
                                    visible: Boolean(devRow.modelData.mount_point)
                                    implicitWidth: 24
                                    implicitHeight: 24
                                    horizontalPadding: 3
                                    fontSize: 9
                                    variant: "ghost"
                                    icon: "\uf052"
                                    onClicked: AetherBridge.requestFilesUnmountDevice(String(devRow.modelData.device_path), Boolean(devRow.modelData.removable))
                                }
                            }
                        }

                        Item { Layout.fillHeight: true }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 8

                    FilesTabBar {
                        tabs: filesWindow.tabs
                        activeIndex: filesWindow.activeTabIndex
                        dualPane: filesWindow.dualPane
                        shelfOpen: filesWindow.shelfOpen
                        shelfCount: filesWindow.shelfPaths.length
                        showGit: filesWindow.showGit
                        gitStatus: AetherBridge.filesGitStatus
                        termLogOpen: filesWindow.termLogOpen
                        safeAccent: filesWindow.safeAccent
                        rowRadius: filesWindow.rowRadius
                        onTabSelected: function(idx) { filesWindow.switchToTab(idx); filesWindow.focusKeyboardRoot() }
                        onTabClosed: function(idx) { filesWindow.closeTabAt(idx); filesWindow.focusKeyboardRoot() }
                        onFilesDroppedOnTab: function(idx, paths, copyMode, isInternal) {
                            const t = filesWindow.tabs[idx]
                            if (t && t.path) {
                                filesWindow.executeDroppedFiles(String(t.path), paths, copyMode, isInternal)
                            }
                        }
                        onNewTabRequested: { filesWindow.addNewTab(filesWindow.currentPath); filesWindow.focusKeyboardRoot() }
                        onToggleDualPaneRequested: { filesWindow.toggleDualPane(); filesWindow.focusKeyboardRoot() }
                        onToggleShelfRequested: { filesWindow.shelfOpen = !filesWindow.shelfOpen; filesWindow.focusKeyboardRoot() }
                        onToggleGitRequested: {
                            filesWindow.showGit = !filesWindow.showGit
                            if (filesWindow.showGit) filesWindow.refreshGitForActive()
                            filesWindow.focusKeyboardRoot()
                        }
                        onFindDuplicatesRequested: filesWindow.openDuplicatesDialog()
                        onToggleTermLogRequested: { filesWindow.termLogOpen = !filesWindow.termLogOpen; filesWindow.focusKeyboardRoot() }
                        onOpenTerminalRequested: { AetherBridge.requestFilesOpenTerminal(filesWindow.activePanePath()); filesWindow.focusKeyboardRoot() }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf060"
                            directionalIcon: true
                            enabledState: filesWindow.navHistoryIndex > 0
                            onClicked: filesWindow.goBack()
                        }
                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf061"
                            directionalIcon: true
                            enabledState: filesWindow.navHistoryIndex + 1 < filesWindow.navHistory.length
                            onClicked: filesWindow.goForward()
                        }
                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf062"
                            enabledState: !filesWindow.showTrash && filesWindow.parentPath.length > 0
                            onClicked: {
                                if (filesWindow.parentPath.length > 0) {
                                    filesWindow.navigate(filesWindow.parentPath, true)
                                }
                            }
                        }

                        FilesBreadcrumbs {
                            id: breadcrumbs
                            Layout.fillWidth: true
                            LayoutMirroring.enabled: false
                            LayoutMirroring.childrenInherit: true
                            currentPath: filesWindow.currentPath
                            homePath: filesWindow.homePath
                            knownSubdirs: filesWindow.currentSubdirs
                            readOnlyMode: filesWindow.showTrash
                            readOnlyLabel: AetherI18n.t("files_trash")
                            dragActive: filesWindow.itemDragActive && filesWindow.itemDragMoved
                            dropHighlightPath: filesWindow.dropTargetPath
                            rowRadius: filesWindow.rowRadius
                            onNavigateRequested: function(targetPath) {
                                filesWindow.navigate(targetPath, true)
                                filesWindow.focusKeyboardRoot()
                            }
                            onEditCancelled: filesWindow.focusKeyboardRoot()
                            onDropHoveredPath: function(targetPath) {
                                filesWindow.dropTargetPath = targetPath
                            }
                            onFilesDropped: function(targetPath, paths, copyMode, isInternal) {
                                filesWindow.dropTargetPath = ""
                                filesWindow.executeDroppedFiles(targetPath, paths, copyMode, isInternal)
                            }
                        }

                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf002"
                            active: filesWindow.filterOpen || filesWindow.filterQuery.length > 0
                            onClicked: {
                                filesWindow.filterOpen = !filesWindow.filterOpen
                                if (filesWindow.filterOpen) {
                                    filesWindow.searchFocusSeq += 1
                                } else {
                                    filterDebounceTimer.stop()
                                    if (AetherBridge.filesSearchBusy) {
                                        AetherBridge.requestFilesSearchCancel(filesWindow.lastSearchReqId)
                                    }
                                    filesWindow.filterQuery = ""
                                    AetherBridge.clearFilesSearchResults()
                                    filesWindow.requestReload(0)
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                        }
                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: filesWindow.gridView ? "\uf00b" : "\uf009"
                            onClicked: filesWindow.gridView = !filesWindow.gridView
                        }
                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf06e"
                            active: filesWindow.showHidden
                            onClicked: {
                                filesWindow.showHidden = !filesWindow.showHidden
                                filesWindow.requestReload(0)
                            }
                        }
                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitHeight: 30; horizontalPadding: 8; fontSize: 10; variant: "ghost"
                            icon: filesWindow.descending ? "\uf161" : "\uf160"
                            text: filesWindow.sortBy === "size"
                                ? AetherI18n.t("files_sort_size")
                                : (filesWindow.sortBy === "modified"
                                    ? AetherI18n.t("files_sort_modified")
                                    : (filesWindow.sortBy === "type"
                                        ? "Type"
                                        : AetherI18n.t("files_sort_name")))
                            onClicked: filesWindow.cycleSort()
                        }
                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf15b"
                            active: filesWindow.newFileOpen
                            onClicked: {
                                if (filesWindow.newFileOpen) {
                                    filesWindow.newFileOpen = false
                                    filesWindow.focusKeyboardRoot()
                                } else {
                                    filesWindow.beginNewFile()
                                }
                            }
                        }
                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf65e"
                            active: filesWindow.newFolderOpen
                            onClicked: {
                                if (filesWindow.newFolderOpen) {
                                    filesWindow.newFolderOpen = false
                                    filesWindow.focusKeyboardRoot()
                                } else {
                                    filesWindow.beginNewFolder()
                                }
                            }
                        }
                        AetherButton {
                            visible: filesWindow.showTrash && filesWindow.trashEntries.length > 0
                            implicitHeight: 30; horizontalPadding: 10; fontSize: 10; variant: "danger"
                            icon: "\uf1f8"; text: AetherI18n.t("files_empty_trash")
                            onClicked: AetherBridge.requestEmptyTrash()
                        }
                        AetherButton {
                            implicitWidth: 26; implicitHeight: 30; horizontalPadding: 3; variant: "ghost"
                            icon: "\uf0e2"
                            enabledState: AetherBridge.filesCanUndo
                            onClicked: AetherBridge.requestFilesUndo()
                        }
                        AetherButton {
                            implicitWidth: 26; implicitHeight: 30; horizontalPadding: 3; variant: "ghost"
                            icon: "\uf01e"
                            enabledState: AetherBridge.filesCanRedo
                            onClicked: AetherBridge.requestFilesRedo()
                        }
                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf2d0"
                            Accessible.name: AetherI18n.t("files_new_window")
                            onClicked: AetherBridge.requestNewFilesWindow(filesWindow.activePanePath())
                        }
                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf021"
                            onClicked: filesWindow.requestReload(0)
                        }
                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf00d"
                            onClicked: filesWindow.dispatchWindowClose()
                        }
                    }

                    Loader {
                        id: searchPanelLoader
                        active: filesWindow.filterOpen && !filesWindow.showTrash
                        visible: active
                        Layout.fillWidth: true
                        Layout.preferredHeight: active ? implicitHeight : 0
                        sourceComponent: Component {
                            FilesSearchPanel {
                                id: searchPanel
                                open: true
                                busy: AetherBridge.filesSearchBusy
                                results: AetherBridge.filesSearchResults
                                safeAccent: filesWindow.safeAccent
                                rowRadius: filesWindow.rowRadius
                                Component.onCompleted: searchPanel.focusInput()
                                Component.onDestruction: filesWindow.searchPanelFocused = false
                                onInputActiveFocusChanged: filesWindow.searchPanelFocused = searchPanel.inputActiveFocus
                                Connections {
                                    target: filesWindow
                                    function onSearchFocusSeqChanged() {
                                        if (filesWindow.filterOpen && !filesWindow.showTrash) {
                                            searchPanel.focusInput()
                                        }
                                    }
                                }
                                onLocalQueryChanged: function(txt) {
                                    if (!filesWindow.showTrash) {
                                        filesWindow.filterQuery = txt
                                        filesWindow.clearSelection()
                                        if (String(txt || "").trim().length === 0) {
                                            filterDebounceTimer.stop()
                                            filesWindow.requestReload(0)
                                        } else {
                                            filterDebounceTimer.restart()
                                        }
                                    }
                                }
                                onRecursiveSearchRequested: function(q, contentMode, extText, minKibText) {
                                    const minKib = Number(minKibText || "")
                                    const reqId = AetherBridge.requestFilesSearchStart({
                                        root_dir: filesWindow.activePanePath(),
                                        query: q,
                                        content_mode: contentMode,
                                        extensions: filesWindow.parseExtList(extText),
                                        min_bytes: (minKibText.trim().length > 0 && isFinite(minKib) && minKib >= 0) ? Math.round(minKib * 1024) : null,
                                        include_hidden: filesWindow.showHidden,
                                        offset: 0,
                                        limit: 200
                                    })
                                    filesWindow.lastSearchReqId = reqId
                                }
                                onCancelSearchRequested: AetherBridge.requestFilesSearchCancel(filesWindow.lastSearchReqId)
                                onResultActivated: function(matchItem) {
                                    if (!matchItem || !matchItem.path) return
                                    const p = String(matchItem.path)
                                    if (matchItem.is_dir) {
                                        filesWindow.navigate(p, true)
                                    } else {
                                        const slash = p.lastIndexOf("/")
                                        if (slash > 0) {
                                            filesWindow.navigate(p.slice(0, slash), true)
                                        }
                                    }
                                }
                                onResultQuickLookRequested: function(matchItem) {
                                    if (matchItem && matchItem.path) {
                                        AetherBridge.requestQuickLook(String(matchItem.path))
                                    }
                                }
                                onEscapePressed: filesWindow.handleEscape()
                            }
                        }
                    }

                    RowLayout {
                        id: newFileBar
                        visible: filesWindow.newFileOpen && !filesWindow.showTrash
                        Layout.fillWidth: true
                        spacing: 6
                        readonly property var detectedFmt: FormatHelper.detectFormatInfo(newFileInput.text, false, false)

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 30
                            radius: filesWindow.rowRadius
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: newFileInput.activeFocus ? filesWindow.safeAccent : AetherBridge.outline

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 6
                                spacing: 6

                                Text {
                                    text: newFileBar.detectedFmt.icon
                                    color: filesWindow.safeAccent
                                    font.pixelSize: 12
                                }

                                Controls.TextField {
                                    id: newFileInput
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    placeholderText: AetherI18n.t("files_new_file_ph")
                                    color: AetherBridge.onSurface
                                    placeholderTextColor: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 11
                                    background: null
                                    onAccepted: filesWindow.submitNewFile()
                                    Keys.onEscapePressed: {
                                        filesWindow.newFileOpen = false
                                        filesWindow.focusKeyboardRoot()
                                    }
                                }

                                Rectangle {
                                    implicitHeight: 20
                                    implicitWidth: newFileBadgeText.implicitWidth + 12
                                    radius: Math.max(2, filesWindow.rowRadius - 3)
                                    color: filesWindow.safeAccentSubtle
                                    border.width: 1
                                    border.color: Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.45)

                                    Text {
                                        id: newFileBadgeText
                                        anchors.centerIn: parent
                                        text: String(newFileBar.detectedFmt.badge)
                                        color: filesWindow.safeAccent
                                        font.pixelSize: 9
                                        font.bold: true
                                    }
                                }
                            }
                        }

                        AetherButton {
                            implicitHeight: 30; fontSize: 11; variant: "primary"
                            icon: "\uf15b"
                            text: AetherI18n.t("files_new_file")
                            onClicked: filesWindow.submitNewFile()
                        }

                        AetherButton {
                            implicitHeight: 30; fontSize: 11; variant: "ghost"; icon: "\uf00d"
                            onClicked: {
                                filesWindow.newFileOpen = false
                                filesWindow.focusKeyboardRoot()
                            }
                        }
                    }

                    RowLayout {
                        visible: filesWindow.newFolderOpen && !filesWindow.showTrash
                        Layout.fillWidth: true
                        spacing: 6

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 30
                            radius: filesWindow.rowRadius
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: AetherBridge.primary

                            Controls.TextField {
                                id: newFolderInput
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
                                placeholderText: AetherI18n.t("files_new_folder_ph")
                                color: AetherBridge.onSurface
                                placeholderTextColor: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                background: null
                                onAccepted: {
                                    const name = text.trim()
                                    if (name.length > 0) {
                                        AetherBridge.requestCreateFilesDir(filesWindow.activePanePath(), name)
                                    }
                                    filesWindow.newFolderOpen = false
                                    filesWindow.focusKeyboardRoot()
                                }
                                Keys.onEscapePressed: {
                                    filesWindow.newFolderOpen = false
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                        }

                        AetherButton {
                            implicitHeight: 30; fontSize: 11; variant: "primary"
                            text: AetherI18n.t("files_new_folder")
                            onClicked: {
                                const name = newFolderInput.text.trim()
                                if (name.length > 0) {
                                    AetherBridge.requestCreateFilesDir(filesWindow.activePanePath(), name)
                                }
                                filesWindow.newFolderOpen = false
                                filesWindow.focusKeyboardRoot()
                            }
                        }
                    }

                    RowLayout {
                        id: renameBar
                        visible: filesWindow.renamingPath.length > 0 && !filesWindow.showTrash
                        Layout.fillWidth: true
                        spacing: 6
                        readonly property var detectedFmt: FormatHelper.detectFormatInfo(renameInput.text, filesWindow.renamingIsDir, false)

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 30
                            radius: filesWindow.rowRadius
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: AetherBridge.primary

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 6
                                spacing: 6

                                Text {
                                    text: renameBar.detectedFmt.icon
                                    color: filesWindow.safeAccent
                                    font.pixelSize: 12
                                }

                                Controls.TextField {
                                    id: renameInput
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    placeholderText: AetherI18n.t("files_rename_ph")
                                    color: AetherBridge.onSurface
                                    placeholderTextColor: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 11
                                    background: null
                                    onAccepted: {
                                        const name = text.trim()
                                        if (name.length > 0) {
                                            AetherBridge.requestRenameFileEntry(filesWindow.renamingPath, name)
                                        }
                                        filesWindow.renamingPath = ""
                                        filesWindow.focusKeyboardRoot()
                                    }
                                    Keys.onEscapePressed: {
                                        filesWindow.renamingPath = ""
                                        filesWindow.focusKeyboardRoot()
                                    }
                                }

                                Rectangle {
                                    visible: !filesWindow.renamingIsDir
                                    implicitHeight: 20
                                    implicitWidth: renameBadgeText.implicitWidth + 12
                                    radius: Math.max(2, filesWindow.rowRadius - 3)
                                    color: filesWindow.safeAccentSubtle
                                    border.width: 1
                                    border.color: Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.45)

                                    Text {
                                        id: renameBadgeText
                                        anchors.centerIn: parent
                                        text: String(renameBar.detectedFmt.badge)
                                        color: filesWindow.safeAccent
                                        font.pixelSize: 9
                                        font.bold: true
                                    }
                                }
                            }
                        }

                        AetherButton {
                            implicitHeight: 30; fontSize: 11; variant: "ghost"; icon: "\uf00d"
                            onClicked: {
                                filesWindow.renamingPath = ""
                                filesWindow.focusKeyboardRoot()
                            }
                        }
                    }

                    Rectangle {
                        visible: filesWindow.statusBanner.length > 0
                        Layout.fillWidth: true
                        implicitHeight: 28
                        radius: filesWindow.rowRadius
                        color: Qt.rgba(
                            AetherBridge.dangerColor.r,
                            AetherBridge.dangerColor.g,
                            AetherBridge.dangerColor.b,
                            0.16
                        )
                        border.width: 1
                        border.color: Qt.rgba(
                            AetherBridge.dangerColor.r,
                            AetherBridge.dangerColor.g,
                            AetherBridge.dangerColor.b,
                            0.52
                        )

                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            text: filesWindow.statusBanner
                            color: AetherBridge.dangerColor
                            font.pixelSize: 11
                        }
                    }

                    Rectangle {
                        visible: filesWindow.infoBanner.length > 0
                        Layout.fillWidth: true
                        implicitHeight: 28
                        radius: filesWindow.rowRadius
                        color: filesWindow.safeAccentSubtle
                        border.width: 1
                        border.color: filesWindow.safeAccent

                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            text: filesWindow.infoBanner
                            color: filesWindow.safeAccent
                            font.pixelSize: 11
                            font.bold: true
                        }
                    }

                    Rectangle {
                        id: batchBar
                        visible: !filesWindow.showTrash && filesWindow.activeSelectionCount > 0
                        Layout.fillWidth: true
                        implicitHeight: batchCol.implicitHeight + 12
                        radius: filesWindow.rowRadius
                        color: filesWindow.safeAccentSubtle
                        border.width: 1
                        border.color: filesWindow.safeAccent

                        ColumnLayout {
                            id: batchCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 6
                            spacing: 4

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: String(filesWindow.activeSelectionCount) + " " + AetherI18n.t("files_batch_bar_label")
                                    color: filesWindow.safeAccent
                                    font.pixelSize: 11
                                    font.bold: true
                                }

                                AetherButton {
                                    implicitHeight: 24
                                    horizontalPadding: 6
                                    fontSize: 10
                                    variant: "ghost"
                                    icon: "\uf00d"
                                    text: AetherI18n.t("files_batch_deselect")
                                    onClicked: {
                                        filesWindow.clearActiveSelection()
                                        filesWindow.focusKeyboardRoot()
                                    }
                                }
                                AetherButton {
                                    implicitWidth: 26; implicitHeight: 24; horizontalPadding: 3; fontSize: 10; variant: "ghost"
                                    icon: "\uf0c4"
                                    onClicked: AetherBridge.requestFilesClipboardSet(filesWindow.activePaneSelection(), true)
                                }
                                AetherButton {
                                    implicitWidth: 26; implicitHeight: 24; horizontalPadding: 3; fontSize: 10; variant: "ghost"
                                    icon: "\uf0c5"
                                    onClicked: AetherBridge.requestFilesClipboardSet(filesWindow.activePaneSelection(), false)
                                }
                                AetherButton {
                                    implicitWidth: 26; implicitHeight: 24; horizontalPadding: 3; fontSize: 10; variant: "ghost"
                                    icon: "\uf1f8"
                                    onClicked: filesWindow.requestTrashSelected()
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 4

                                AetherButton {
                                    Layout.fillWidth: true
                                    implicitHeight: 24
                                    horizontalPadding: 4
                                    fontSize: 9
                                    variant: "ghost"
                                    icon: "\uf0c1"
                                    text: AetherI18n.t("files_batch_copy_path")
                                    onClicked: filesWindow.copySelectedText("absolute")
                                }
                                AetherButton {
                                    Layout.fillWidth: true
                                    implicitHeight: 24
                                    horizontalPadding: 4
                                    fontSize: 9
                                    variant: "ghost"
                                    icon: "\uf15b"
                                    text: AetherI18n.t("files_batch_copy_name")
                                    onClicked: filesWindow.copySelectedText("name")
                                }
                                AetherButton {
                                    Layout.fillWidth: true
                                    implicitHeight: 24
                                    horizontalPadding: 4
                                    fontSize: 9
                                    variant: "ghost"
                                    icon: "\uf2d2"
                                    text: AetherI18n.t("files_batch_copy_relative")
                                    onClicked: filesWindow.copySelectedText("relative")
                                }
                                AetherButton {
                                    Layout.fillWidth: true
                                    implicitHeight: 24
                                    horizontalPadding: 4
                                    fontSize: 9
                                    variant: "ghost"
                                    icon: "\uf0ac"
                                    text: AetherI18n.t("files_batch_copy_uri")
                                    onClicked: filesWindow.copySelectedText("uri")
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 8

                    Rectangle {
                        id: contentPane
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: filesWindow.rowRadius
                        color: AetherBridge.surfaceContainer
                        border.width: (filesWindow.dualPane && filesWindow.activePane === 0) || filesWindow.contentDropHighlight ? 2 : 1
                        border.color: filesWindow.contentDropHighlight
                            ? AetherBridge.primary
                            : (filesWindow.dualPane && filesWindow.activePane === 0
                                ? Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.72)
                                : AetherBridge.outline)
                        clip: true

                        MouseArea {
                            anchors.fill: parent
                            preventStealing: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onPressed: function(mouse) {
                                if (mouse.button === Qt.LeftButton && !filesWindow.showTrash) {
                                    filesWindow.activePane = 0
                                    filesWindow.beginLasso(mouse.x, mouse.y, Boolean(mouse.modifiers & Qt.ControlModifier))
                                }
                            }
                            onPositionChanged: function(mouse) {
                                if (mouse.buttons & Qt.LeftButton) {
                                    filesWindow.updateLasso(mouse.x, mouse.y)
                                }
                            }
                            onReleased: function(mouse) {
                                if (mouse.button === Qt.LeftButton) {
                                    const moved = filesWindow.lassoMoved
                                    filesWindow.finishLasso()
                                    if (!moved && !(mouse.modifiers & Qt.ControlModifier)) {
                                        filesWindow.clearSelection()
                                    }
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                            onWheel: function(wheel) {
                                filesWindow.handleLassoWheel(wheel)
                            }
                            onCanceled: filesWindow.cancelPointerInteractions()
                            onClicked: function(mouse) {
                                if (mouse.button === Qt.RightButton && !filesWindow.showTrash) {
                                    filesWindow.activePane = 0
                                    const pt = contentPane.mapToItem(rootCard, mouse.x, mouse.y)
                                    filesWindow.handleContextMenu(pt.x, pt.y, -1, null)
                                } else if (mouse.button === Qt.RightButton) {
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                        }

                        ListView {
                            id: filesList
                            visible: !filesWindow.showTrash && !filesWindow.gridView && filesWindow.entries.length > 0
                            interactive: !filesWindow.lassoActive && !filesWindow.itemDragActive
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 4
                            reuseItems: true
                            model: filesWindow.entries
                            currentIndex: filesWindow.cursorIndex

                            delegate: Rectangle {
                                id: fileRow
                                required property var modelData
                                required property int index
                                readonly property string rowPath: String(fileRow.modelData.path || "")
                                readonly property bool selected: filesWindow.isPathSelected(fileRow.rowPath)
                                readonly property bool isCut: filesWindow.isPathCut(fileRow.rowPath)
                                readonly property bool isDropTarget: filesWindow.itemDragActive
                                    && filesWindow.itemDragMoved
                                    && fileRow.modelData.kind === "directory"
                                    && filesWindow.dropTargetPath === fileRow.rowPath
                                width: filesList.width
                                height: 42
                                radius: filesWindow.rowRadius
                                opacity: fileRow.isCut ? 0.48 : 1.0
                                color: fileRow.isDropTarget
                                    ? AetherBridge.primarySubtle
                                    : (fileRow.selected
                                        ? filesWindow.safeAccentSubtle
                                        : (rowMouse.containsMouse
                                            ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.06)
                                            : Qt.rgba(0, 0, 0, 0)))
                                border.width: fileRow.isDropTarget ? 2 : (fileRow.selected ? 1 : 0)
                                border.color: fileRow.isDropTarget ? AetherBridge.primary : filesWindow.safeAccent

                                MouseArea {
                                    id: rowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    preventStealing: true
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onPressed: function(mouse) {
                                        if (mouse.button !== Qt.LeftButton) {
                                            return
                                        }
                                        filesWindow.activePane = 0
                                        const ctrl = Boolean(mouse.modifiers & Qt.ControlModifier)
                                        const shift = Boolean(mouse.modifiers & Qt.ShiftModifier)
                                        if (!ctrl && !shift) {
                                            const rpt = fileRow.mapToItem(rootCard, mouse.x, mouse.y)
                                            const dragSet = fileRow.selected
                                                ? filesWindow.activeSelectionPaths()
                                                : [fileRow.rowPath]
                                            filesWindow.beginItemDrag(rpt.x, rpt.y, dragSet, false, fileRow.selected ? -1 : fileRow.index)
                                        } else if (ctrl) {
                                            const start = fileRow.mapToItem(contentPane, mouse.x, mouse.y)
                                            filesWindow.beginLasso(start.x, start.y, true)
                                        }
                                    }
                                    onPositionChanged: function(mouse) {
                                        if (!(mouse.buttons & Qt.LeftButton)) {
                                            return
                                        }
                                        const ctrl = Boolean(mouse.modifiers & Qt.ControlModifier)
                                        if (filesWindow.itemDragActive) {
                                            const rpt = fileRow.mapToItem(rootCard, mouse.x, mouse.y)
                                            filesWindow.updateItemDrag(rpt.x, rpt.y, ctrl)
                                        } else if (filesWindow.lassoActive) {
                                            const pt = fileRow.mapToItem(contentPane, mouse.x, mouse.y)
                                            filesWindow.updateLasso(pt.x, pt.y)
                                        }
                                    }
                                    onReleased: function(mouse) {
                                        if (mouse.button !== Qt.LeftButton) {
                                            return
                                        }
                                        if (filesWindow.nativeDragRunning) {
                                            return
                                        }
                                        if (filesWindow.itemDragActive) {
                                            const res = filesWindow.finishItemDrag()
                                            if (!res.moved) {
                                                filesWindow.handleItemClick(fileRow.index, fileRow.modelData, mouse.modifiers)
                                            }
                                            filesWindow.focusKeyboardRoot()
                                            return
                                        }
                                        const moved = filesWindow.lassoMoved
                                        filesWindow.finishLasso()
                                        if (!moved) {
                                            filesWindow.handleItemClick(fileRow.index, fileRow.modelData, mouse.modifiers)
                                        } else {
                                            filesWindow.focusKeyboardRoot()
                                        }
                                    }
                                    onWheel: function(wheel) {
                                        filesWindow.handleLassoWheel(wheel)
                                    }
                                    onCanceled: filesWindow.cancelPointerInteractions()
                                    onClicked: function(mouse) {
                                        if (mouse.button === Qt.RightButton) {
                                            const pt = fileRow.mapToItem(rootCard, mouse.x, mouse.y)
                                            filesWindow.handleContextMenu(pt.x, pt.y, fileRow.index, fileRow.modelData)
                                        }
                                    }
                                    onDoubleClicked: function(mouse) {
                                        if (mouse.button === Qt.LeftButton) {
                                            filesWindow.cancelPointerInteractions()
                                            filesWindow.activateEntry(fileRow.modelData)
                                        }
                                    }
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    spacing: 8

                                    Rectangle {
                                        Layout.preferredWidth: 28
                                        Layout.preferredHeight: 28
                                        radius: AetherBridge.isPixelArtTheme ? 2 : 6
                                        color: filesWindow.safeAccentSubtle
                                        clip: true

                                        Image {
                                            visible: Boolean(fileRow.modelData.thumbnail_path)
                                            anchors.fill: parent
                                            source: fileRow.modelData.thumbnail_path
                                                ? ("file://" + String(fileRow.modelData.thumbnail_path))
                                                : ""
                                            fillMode: Image.PreserveAspectCrop
                                            asynchronous: true
                                            smooth: !AetherBridge.isPixelArtTheme
                                            mipmap: !AetherBridge.isPixelArtTheme
                                            sourceSize: Qt.size(56, 56)
                                        }

                                        Text {
                                            visible: !fileRow.modelData.thumbnail_path
                                            anchors.centerIn: parent
                                            text: filesWindow.iconForEntry(fileRow.modelData)
                                            color: fileRow.modelData.kind === "directory"
                                                ? filesWindow.safeAccent
                                                : AetherBridge.onSurfaceMuted
                                            font.pixelSize: 13
                                        }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        elide: Text.ElideMiddle
                                        text: String(fileRow.modelData.name || "")
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 12
                                        font.bold: fileRow.modelData.kind === "directory"
                                    }

                                    Rectangle {
                                        readonly property string gCode: filesWindow.gitStatusMap[String(fileRow.modelData.name || "")]
                                            ? String(filesWindow.gitStatusMap[String(fileRow.modelData.name || "")])
                                            : ""
                                        visible: gCode.length > 0
                                        implicitWidth: 18
                                        implicitHeight: 16
                                        radius: 3
                                        color: gCode === "D"
                                            ? Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.2)
                                            : (gCode === "A"
                                                ? Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.26)
                                                : Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.14))
                                        Text {
                                            anchors.centerIn: parent
                                            text: parent.gCode
                                            color: parent.gCode === "D" ? AetherBridge.dangerColor : filesWindow.safeAccent
                                            font.pixelSize: 9
                                            font.bold: true
                                        }
                                    }

                                    Text {
                                        Layout.preferredWidth: 74
                                        horizontalAlignment: Text.AlignRight
                                        text: fileRow.modelData.kind === "directory"
                                            ? "-"
                                            : filesWindow.formatSize(fileRow.modelData.size_bytes)
                                        color: AetherBridge.onSurfaceMuted
                                        font.pixelSize: 10
                                        font.features: ({ "tnum": 1 })
                                    }

                                    Text {
                                        Layout.preferredWidth: 118
                                        horizontalAlignment: Text.AlignRight
                                        text: filesWindow.formatTimestamp(fileRow.modelData.modified_unix)
                                        color: AetherBridge.onSurfaceMuted
                                        font.pixelSize: 10
                                        font.features: ({ "tnum": 1 })
                                    }

                                    AetherButton {
                                        implicitWidth: 26; implicitHeight: 24; horizontalPadding: 4; fontSize: 10; variant: "ghost"
                                        icon: "\uf06e"
                                        onClicked: AetherBridge.requestQuickLook(String(fileRow.modelData.path))
                                    }
                                    AetherButton {
                                        implicitWidth: 26; implicitHeight: 24; horizontalPadding: 4; fontSize: 10; variant: "ghost"
                                        icon: "\uf1f8"
                                        onClicked: AetherBridge.requestTrashFileEntry(String(fileRow.modelData.path))
                                    }
                                }
                            }
                        }

                        GridView {
                            id: filesGrid
                            visible: !filesWindow.showTrash && filesWindow.gridView && filesWindow.entries.length > 0
                            interactive: !filesWindow.lassoActive && !filesWindow.itemDragActive
                            anchors.fill: parent
                            anchors.margins: 8
                            cellWidth: filesWindow.gridCellWidth
                            cellHeight: filesWindow.gridCellHeight
                            reuseItems: true
                            clip: true
                            model: filesWindow.entries

                            delegate: Item {
                                id: gridSlot
                                required property var modelData
                                required property int index
                                readonly property string slotPath: String(gridSlot.modelData.path || "")
                                readonly property bool selected: filesWindow.isPathSelected(gridSlot.slotPath)
                                readonly property bool isCut: filesWindow.isPathCut(gridSlot.slotPath)
                                readonly property bool isDropTarget: filesWindow.itemDragActive
                                    && filesWindow.itemDragMoved
                                    && gridSlot.modelData.kind === "directory"
                                    && filesWindow.dropTargetPath === gridSlot.slotPath
                                width: filesGrid.cellWidth
                                height: filesGrid.cellHeight

                                Rectangle {
                                    anchors.fill: parent
                                    anchors.margins: 4
                                    radius: filesWindow.rowRadius
                                    opacity: gridSlot.isCut ? 0.48 : 1.0
                                    color: gridSlot.isDropTarget
                                        ? AetherBridge.primarySubtle
                                        : (gridSlot.selected
                                            ? filesWindow.safeAccentSubtle
                                            : (gridMouse.containsMouse
                                                ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.06)
                                                : Qt.rgba(AetherBridge.surfaceContainerColor.r, AetherBridge.surfaceContainerColor.g, AetherBridge.surfaceContainerColor.b, 0.35)))
                                    border.width: gridSlot.isDropTarget ? 2 : 1
                                    border.color: gridSlot.isDropTarget
                                        ? AetherBridge.primary
                                        : (gridSlot.selected ? filesWindow.safeAccent : filesWindow.safeOutline)

                                    MouseArea {
                                        id: gridMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        preventStealing: true
                                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                                        onPressed: function(mouse) {
                                            if (mouse.button !== Qt.LeftButton) {
                                                return
                                            }
                                            filesWindow.activePane = 0
                                            const ctrl = Boolean(mouse.modifiers & Qt.ControlModifier)
                                            const shift = Boolean(mouse.modifiers & Qt.ShiftModifier)
                                            if (!ctrl && !shift) {
                                                const rpt = gridSlot.mapToItem(rootCard, mouse.x, mouse.y)
                                                const dragSet = gridSlot.selected
                                                    ? filesWindow.activeSelectionPaths()
                                                    : [gridSlot.slotPath]
                                                filesWindow.beginItemDrag(rpt.x, rpt.y, dragSet, false, gridSlot.selected ? -1 : gridSlot.index)
                                            } else if (ctrl) {
                                                const start = gridSlot.mapToItem(contentPane, mouse.x, mouse.y)
                                                filesWindow.beginLasso(start.x, start.y, true)
                                            }
                                        }
                                        onPositionChanged: function(mouse) {
                                            if (!(mouse.buttons & Qt.LeftButton)) {
                                                return
                                            }
                                            const ctrl = Boolean(mouse.modifiers & Qt.ControlModifier)
                                            if (filesWindow.itemDragActive) {
                                                const rpt = gridSlot.mapToItem(rootCard, mouse.x, mouse.y)
                                                filesWindow.updateItemDrag(rpt.x, rpt.y, ctrl)
                                            } else if (filesWindow.lassoActive) {
                                                const pt = gridSlot.mapToItem(contentPane, mouse.x, mouse.y)
                                                filesWindow.updateLasso(pt.x, pt.y)
                                            }
                                        }
                                        onReleased: function(mouse) {
                                            if (mouse.button !== Qt.LeftButton) {
                                                return
                                            }
                                            if (filesWindow.nativeDragRunning) {
                                                return
                                            }
                                            if (filesWindow.itemDragActive) {
                                                const res = filesWindow.finishItemDrag()
                                                if (!res.moved) {
                                                    filesWindow.handleItemClick(gridSlot.index, gridSlot.modelData, mouse.modifiers)
                                                }
                                                filesWindow.focusKeyboardRoot()
                                                return
                                            }
                                            const moved = filesWindow.lassoMoved
                                            filesWindow.finishLasso()
                                            if (!moved) {
                                                filesWindow.handleItemClick(gridSlot.index, gridSlot.modelData, mouse.modifiers)
                                            } else {
                                                filesWindow.focusKeyboardRoot()
                                            }
                                        }
                                        onWheel: function(wheel) {
                                            filesWindow.handleLassoWheel(wheel)
                                        }
                                        onCanceled: filesWindow.cancelPointerInteractions()
                                        onClicked: function(mouse) {
                                            if (mouse.button === Qt.RightButton) {
                                                const pt = gridSlot.mapToItem(rootCard, mouse.x, mouse.y)
                                                filesWindow.handleContextMenu(pt.x, pt.y, gridSlot.index, gridSlot.modelData)
                                            }
                                        }
                                        onDoubleClicked: function(mouse) {
                                            if (mouse.button === Qt.LeftButton) {
                                                filesWindow.cancelPointerInteractions()
                                                filesWindow.activateEntry(gridSlot.modelData)
                                            }
                                        }
                                    }

                                    ColumnLayout {
                                        anchors.fill: parent
                                        anchors.margins: 8
                                        spacing: 6

                                        Rectangle {
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            radius: AetherBridge.isPixelArtTheme ? 2 : 6
                                            color: filesWindow.safeAccentSubtle
                                            clip: true

                                            Image {
                                                visible: Boolean(gridSlot.modelData.thumbnail_path)
                                                anchors.fill: parent
                                                source: gridSlot.modelData.thumbnail_path
                                                    ? ("file://" + String(gridSlot.modelData.thumbnail_path))
                                                    : ""
                                                fillMode: Image.PreserveAspectCrop
                                                asynchronous: true
                                                smooth: !AetherBridge.isPixelArtTheme
                                                mipmap: !AetherBridge.isPixelArtTheme
                                                sourceSize: Qt.size(160, 160)
                                            }

                                            Text {
                                                visible: !gridSlot.modelData.thumbnail_path
                                                anchors.centerIn: parent
                                                text: filesWindow.iconForEntry(gridSlot.modelData)
                                                color: gridSlot.modelData.kind === "directory"
                                                    ? filesWindow.safeAccent
                                                    : AetherBridge.onSurfaceMuted
                                                font.pixelSize: 28
                                            }
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            horizontalAlignment: Text.AlignHCenter
                                            elide: Text.ElideMiddle
                                            text: String(gridSlot.modelData.name || "")
                                            color: AetherBridge.onSurface
                                            font.pixelSize: 10
                                            font.bold: gridSlot.modelData.kind === "directory"
                                        }
                                    }
                                }
                            }
                        }

                        Rectangle {
                            visible: filesWindow.lassoActive && filesWindow.lassoMoved && !filesWindow.showTrash
                            x: filesWindow.lassoX
                            y: filesWindow.lassoY
                            width: filesWindow.lassoW
                            height: filesWindow.lassoH
                            z: 20
                            radius: 3
                            color: filesWindow.safeAccentSubtle
                            border.width: 1
                            border.color: filesWindow.safeAccent
                            enabled: false
                        }

                        WheelHandler {
                            enabled: filesWindow.lassoActive && !filesWindow.showTrash
                            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                            blocking: true
                            onWheel: function(event) {
                                filesWindow.handleLassoWheel(event)
                            }
                        }

                        DropArea {
                            anchors.fill: parent
                            enabled: !filesWindow.showTrash
                            function updateDrop(dragEvent) {
                                const paths = dragEvent && dragEvent.hasUrls ? FormatHelper.urlsToLocalPaths(dragEvent.urls) : []
                                const folderDir = filesWindow.resolveDropFolderAt(dragEvent.x, dragEvent.y, paths)
                                if (folderDir.length > 0) {
                                    filesWindow.dropTargetPath = folderDir
                                    filesWindow.contentDropHighlight = false
                                    dragEvent.accept(Qt.CopyAction | Qt.MoveAction)
                                    return
                                }
                                if (FormatHelper.isValidDropDirectory(filesWindow.currentPath, "", paths)
                                    && !filesWindow.isSameParentDir(paths, filesWindow.currentPath)) {
                                    filesWindow.dropTargetPath = ""
                                    filesWindow.contentDropHighlight = true
                                    dragEvent.accept(Qt.CopyAction | Qt.MoveAction)
                                    return
                                }
                                filesWindow.dropTargetPath = ""
                                filesWindow.contentDropHighlight = false
                                dragEvent.accepted = false
                            }
                            onEntered: function(dragEvent) { updateDrop(dragEvent) }
                            onPositionChanged: function(dragEvent) { updateDrop(dragEvent) }
                            onExited: {
                                filesWindow.dropTargetPath = ""
                                filesWindow.contentDropHighlight = false
                            }
                            onDropped: function(dropEvent) {
                                const paths = dropEvent && dropEvent.hasUrls ? FormatHelper.urlsToLocalPaths(dropEvent.urls) : []
                                const folderDir = filesWindow.resolveDropFolderAt(dropEvent.x, dropEvent.y, paths)
                                const mode = FormatHelper.internalDragMode(dropEvent)
                                const internal = mode.length > 0
                                const target = folderDir.length > 0 ? folderDir : filesWindow.currentPath
                                filesWindow.dropTargetPath = ""
                                filesWindow.contentDropHighlight = false
                                if (target.length === 0 || paths.length === 0 || filesWindow.isSameParentDir(paths, target)) {
                                    dropEvent.accepted = false
                                    return
                                }
                                if (folderDir.length > 0 && !filesWindow.isValidDropDir(folderDir, paths)) {
                                    dropEvent.accepted = false
                                    return
                                }
                                const copyMode = !internal || mode === "copy"
                                filesWindow.executeDroppedFiles(target, paths, copyMode, internal)
                                dropEvent.accept(copyMode ? Qt.CopyAction : Qt.MoveAction)
                            }
                        }

                        ListView {
                            id: trashList
                            visible: filesWindow.showTrash && filesWindow.trashEntries.length > 0
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 4
                            model: filesWindow.trashEntries

                            delegate: Rectangle {
                                id: trashRow
                                required property var modelData
                                width: trashList.width
                                height: 46
                                radius: filesWindow.rowRadius
                                color: Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.04)
                                border.width: 1
                                border.color: AetherBridge.outline

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 10
                                    spacing: 8

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2

                                        Text {
                                            Layout.fillWidth: true
                                            elide: Text.ElideMiddle
                                            text: String(trashRow.modelData.file_name || "")
                                            color: AetherBridge.onSurface
                                            font.pixelSize: 12
                                            font.bold: true
                                        }
                                        Text {
                                            Layout.fillWidth: true
                                            elide: Text.ElideMiddle
                                            text: String(trashRow.modelData.original_path || "")
                                            color: AetherBridge.onSurfaceMuted
                                            font.pixelSize: 10
                                        }
                                    }

                                    AetherButton {
                                        implicitHeight: 26; horizontalPadding: 8; fontSize: 10; variant: "ghost"
                                        icon: "\uf0e2"; text: AetherI18n.t("files_restore")
                                        onClicked: AetherBridge.requestRestoreTrashEntry(String(trashRow.modelData.trash_id))
                                    }
                                    AetherButton {
                                        implicitWidth: 28; implicitHeight: 26; horizontalPadding: 4; fontSize: 10; variant: "danger"
                                        icon: "\uf00d"
                                        onClicked: AetherBridge.requestDeleteTrashEntry(String(trashRow.modelData.trash_id))
                                    }
                                }
                            }
                        }

                        Text {
                            visible: (!filesWindow.showTrash && filesWindow.entries.length === 0)
                                || (filesWindow.showTrash && filesWindow.trashEntries.length === 0)
                            anchors.centerIn: parent
                            text: filesWindow.showTrash
                                ? AetherI18n.t("files_trash_empty")
                                : AetherI18n.t("files_empty_dir")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }

                        Loader {
                            id: quickLookLoader
                            active: filesWindow.quickLook !== null
                            visible: active
                            anchors.fill: parent
                            sourceComponent: Component {
                                FilesQuickLookDialog {
                                    payload: filesWindow.quickLook
                                    safeAccent: filesWindow.safeAccent
                                    rowRadius: filesWindow.rowRadius
                                    onCloseRequested: AetherBridge.clearFilesQuickLook()
                                    onOpenExternalRequested: function(p) { AetherBridge.requestOpenFileEntry(p) }
                                }
                            }
                        }
                    }

                    Loader {
                        id: secondaryPaneLoader
                        active: filesWindow.dualPane && !filesWindow.showTrash
                        visible: active
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        sourceComponent: Component {
                            FilesPaneView {
                                panePath: filesWindow.secondaryPath
                                parentPath: filesWindow.secondaryParentPath
                                entries: filesWindow.secondaryEntries
                                selectedPaths: filesWindow.secondarySelectedPaths
                                gitStatusMap: filesWindow.secondaryPath === filesWindow.currentPath ? filesWindow.gitStatusMap : ({})
                                activePane: filesWindow.activePane === 1
                                safeAccent: filesWindow.safeAccent
                                rowRadius: filesWindow.rowRadius
                                dragThreshold: Math.max(4, Qt.styleHints.startDragDistance)
                                onActivated: {
                                    filesWindow.activePane = 1
                                    filesWindow.focusKeyboardRoot()
                                }
                                onNavigateRequested: function(targetPath) {
                                    filesWindow.navigateSecondary(targetPath)
                                    filesWindow.focusKeyboardRoot()
                                }
                                onSelectionChanged: function(paths) { filesWindow.secondarySelectedPaths = paths }
                                onCursorChanged: function(idx, anchorIdx) {
                                    filesWindow.secondaryCursorIndex = idx
                                    filesWindow.secondaryAnchorIndex = anchorIdx
                                }
                                onEntryActivated: function(entry) {
                                    if (!entry || !entry.path) return
                                    if (entry.kind === "directory") {
                                        filesWindow.navigateSecondary(String(entry.path))
                                    } else {
                                        AetherBridge.requestOpenFileEntry(String(entry.path))
                                    }
                                }
                                onCopyToOppositeRequested: filesWindow.transferAcrossPanes(false)
                                onMoveToOppositeRequested: filesWindow.transferAcrossPanes(true)
                                onQuickLookRequested: function(p) { AetherBridge.requestQuickLook(p) }
                                onContextMenuRequested: function(px, py, idx, entry) {
                                    const pt = secondaryPaneLoader.mapToItem(rootCard, px, py)
                                    filesWindow.handleSecondaryContextMenu(pt.x, pt.y, idx, entry)
                                }
                                onRequestExternalDrag: function(paneX, paneY, paths, copyMode) {
                                    const pt = secondaryPaneLoader.mapToItem(rootCard, paneX, paneY)
                                    filesWindow.startNativeExternalDrag(pt.x, pt.y, paths, copyMode)
                                }
                                onFilesDropped: function(targetPath, paths, copyMode, isInternal) {
                                    filesWindow.executeDroppedFiles(targetPath, paths, copyMode, isInternal)
                                }
                            }
                        }
                    }
                    }

                    Loader {
                        id: shelfDrawerLoader
                        active: filesWindow.shelfOpen
                        visible: active
                        Layout.fillWidth: true
                        Layout.preferredHeight: active ? implicitHeight : 0
                        sourceComponent: Component {
                            FilesShelfDrawer {
                                open: true
                                paths: filesWindow.shelfPaths
                                safeAccent: filesWindow.safeAccent
                                rowRadius: filesWindow.rowRadius
                                onRemovePath: function(p) { filesWindow.removeShelfPath(p) }
                                onRequestExternalDrag: function(px, py, paths, copyMode) {
                                    const pt = shelfDrawerLoader.mapToItem(rootCard, px, py)
                                    filesWindow.startNativeExternalDrag(pt.x, pt.y, paths, copyMode)
                                }
                                onDryRunRequested: filesWindow.openDryRun(filesWindow.shelfPaths, filesWindow.activePanePath(), false)
                                onCopyHereRequested: AetherBridge.requestFilesEnqueueTransfer(filesWindow.shelfPaths, filesWindow.activePanePath(), false)
                                onMoveHereRequested: {
                                    AetherBridge.requestFilesEnqueueTransfer(filesWindow.shelfPaths, filesWindow.activePanePath(), true)
                                    filesWindow.shelfPaths = []
                                }
                                onCompressRequested: {
                                    if (filesWindow.shelfPaths.length > 0) {
                                        filesWindow.pendingArchivePaths = filesWindow.shelfPaths.slice()
                                    }
                                }
                                onTrashRequested: {
                                    if (filesWindow.shelfPaths.length > 0) {
                                        filesWindow.requestTrashBatch(filesWindow.shelfPaths)
                                    }
                                    filesWindow.shelfPaths = []
                                }
                                onClearRequested: filesWindow.shelfPaths = []
                                onCloseRequested: {
                                    filesWindow.shelfOpen = false
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                        }
                    }

                    Loader {
                        id: jobsDrawerLoader
                        active: Array.isArray(AetherBridge.filesJobs) && AetherBridge.filesJobs.length > 0
                        visible: active
                        Layout.fillWidth: true
                        Layout.preferredHeight: active ? implicitHeight : 0
                        sourceComponent: Component {
                            FilesJobsDrawer {
                                jobs: AetherBridge.filesJobs
                                safeAccent: filesWindow.safeAccent
                                rowRadius: filesWindow.rowRadius
                                onPauseJob: function(jobId) { AetherBridge.requestFilesJobPause(jobId) }
                                onResumeJob: function(jobId) { AetherBridge.requestFilesJobResume(jobId) }
                                onCancelJob: function(jobId) { AetherBridge.requestFilesJobCancel(jobId) }
                                onDismissAll: AetherBridge.requestFilesJobsDismiss(0)
                            }
                        }
                    }

                    Loader {
                        id: termLogDrawerLoader
                        active: filesWindow.termLogOpen
                        visible: active
                        Layout.fillWidth: true
                        Layout.preferredHeight: active ? implicitHeight : 0
                        sourceComponent: Component {
                            FilesTerminalLogDrawer {
                                open: true
                                entries: AetherBridge.filesTerminalHistory
                                safeAccent: filesWindow.safeAccent
                                rowRadius: filesWindow.rowRadius
                                onCloseRequested: {
                                    filesWindow.termLogOpen = false
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: {
                                if (filesWindow.showTrash) {
                                    return String(filesWindow.trashEntries.length) + " " + AetherI18n.t("files_items_label")
                                }
                                const sel = (filesWindow.dualPane && filesWindow.activePane === 1)
                                    ? filesWindow.secondarySelectedPaths.length
                                    : filesWindow.selectedPaths.length
                                const tot = (filesWindow.dualPane && filesWindow.activePane === 1)
                                    ? filesWindow.secondaryEntries.length
                                    : filesWindow.totalEntries
                                if (sel > 0) {
                                    return String(sel) + " " + AetherI18n.t("files_selected_label")
                                        + " · " + filesWindow.formatSize(filesWindow.selectedTotalBytes)
                                        + " · " + String(tot) + " " + AetherI18n.t("files_items_label")
                                }
                                const freePart = (!filesWindow.showTrash && filesWindow.primarySnapshot && filesWindow.primarySnapshot.volume_avail_bytes !== undefined)
                                    ? (" · " + filesWindow.formatSize(filesWindow.primarySnapshot.volume_avail_bytes) + " free")
                                    : ""
                                return String(filesWindow.entries.length) + " / " + String(filesWindow.totalEntries) + " " + AetherI18n.t("files_items_label") + freePart
                            }
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.features: ({ "tnum": 1 })
                        }

                        Text {
                            Layout.maximumWidth: 340
                            elide: Text.ElideRight
                            text: AetherI18n.t("files_shortcuts_hint")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                            opacity: 0.85
                        }

                        AetherButton {
                            visible: !filesWindow.showTrash && filesWindow.hasMore
                            implicitHeight: 24
                            horizontalPadding: 10
                            fontSize: 10
                            variant: "ghost"
                            icon: "\uf078"
                            text: AetherI18n.t("files_load_more")
                            onClicked: filesWindow.requestReload(filesWindow.entries.length)
                        }
                    }
                }
            }

            Loader {
                id: contextMenuLoader
                active: filesWindow.contextMenuOpen
                visible: active
                anchors.fill: parent
                z: 40
                sourceComponent: Component {
                    FilesContextMenu {
                        id: contextMenu
                        showHiddenState: filesWindow.showHidden
                        openWithApps: AetherBridge.filesOpenWithApps
                        openWithMime: AetherBridge.filesOpenWithMime
                        Component.onCompleted: contextMenu.showAt(
                            filesWindow.ctxMenuX,
                            filesWindow.ctxMenuY,
                            filesWindow.ctxMenuOnEntry,
                            filesWindow.ctxMenuSingle,
                            filesWindow.ctxMenuArchive,
                            filesWindow.ctxMenuCount
                        )
                        Connections {
                            target: filesWindow
                            function onCtxMenuSeqChanged() {
                                if (filesWindow.contextMenuOpen) {
                                    contextMenu.showAt(
                                        filesWindow.ctxMenuX,
                                        filesWindow.ctxMenuY,
                                        filesWindow.ctxMenuOnEntry,
                                        filesWindow.ctxMenuSingle,
                                        filesWindow.ctxMenuArchive,
                                        filesWindow.ctxMenuCount
                                    )
                                }
                            }
                        }
                        onDismissed: {
                            const seq = filesWindow.ctxMenuSeq
                            filesWindow.focusKeyboardRoot()
                            Qt.callLater(function() {
                                if (filesWindow.ctxMenuSeq === seq) {
                                    filesWindow.contextMenuOpen = false
                                }
                            })
                        }
                        onOpenSelected: filesWindow.activateEntry(filesWindow.activePanePrimaryEntry())
                        onOpenWithRequested: {
                            const entry = filesWindow.activePanePrimaryEntry()
                            if (entry && entry.path) {
                                AetherBridge.requestFilesOpenWithList(String(entry.path))
                            }
                        }
                        onOpenWithAppChosen: function(desktopId) {
                            const entry = filesWindow.activePanePrimaryEntry()
                            if (entry && entry.path) {
                                AetherBridge.requestFilesOpenWithApp(String(entry.path), desktopId)
                            }
                        }
                        onQuickLookSelected: filesWindow.triggerQuickLookSelected()
                        onCutSelected: AetherBridge.requestFilesClipboardSet(filesWindow.activePaneSelection(), true)
                        onCopySelected: AetherBridge.requestFilesClipboardSet(filesWindow.activePaneSelection(), false)
                        onPasteSelected: AetherBridge.requestFilesClipboardPaste(filesWindow.activePanePath())
                        onDuplicateSelected: AetherBridge.requestFilesDuplicate(filesWindow.activePaneSelection())
                        onRenameSelected: filesWindow.beginRenameSelected()
                        onBatchRenameSelected: filesWindow.openBatchRename()
                        onAddToShelfSelected: filesWindow.addPathsToShelf(filesWindow.activePaneSelection())
                        onSimulateTransferSelected: {
                            const dest = filesWindow.dualPane ? filesWindow.oppositePanePath() : filesWindow.activePanePath()
                            filesWindow.openDryRun(filesWindow.activePaneSelection(), dest, false)
                        }
                        onFindDuplicatesSelected: filesWindow.openDuplicatesDialog()
                        onOpenTerminalSelected: AetherBridge.requestFilesOpenTerminal(filesWindow.activePanePath())
                        onCopyTextRequested: function(mode) {
                            filesWindow.copySelectedText(mode)
                        }
                        onCompressSelected: {
                            const paths = filesWindow.activePaneSelection()
                            if (paths.length > 0) {
                                filesWindow.pendingArchivePaths = paths
                            }
                        }
                        onExtractSelected: {
                            const entry = filesWindow.activePanePrimaryEntry()
                            if (entry && entry.path) {
                                AetherBridge.requestFilesExtractArchive(String(entry.path), filesWindow.activePanePath())
                            }
                        }
                        onPropertiesSelected: {
                            const entry = filesWindow.activePanePrimaryEntry()
                            if (entry && entry.path) {
                                AetherBridge.requestFilesGetProperties(String(entry.path))
                            }
                        }
                        onTrashSelected: filesWindow.requestTrashSelected()
                        onDeletePermanentSelected: filesWindow.requestPermanentDeletePrompt()
                        onNewFileSelected: filesWindow.beginNewFile()
                        onNewFolderSelected: filesWindow.beginNewFolder()
                        onToggleHiddenSelected: {
                            filesWindow.showHidden = !filesWindow.showHidden
                            filesWindow.requestReload(0)
                        }
                        onRefreshSelected: filesWindow.requestReload(0)
                    }
                }
            }

            Loader {
                id: confirmDeleteLoader
                active: filesWindow.pendingDeletePaths.length > 0
                visible: active
                anchors.fill: parent
                z: 50
                sourceComponent: Component {
                    FilesConfirmDeleteDialog {
                        targetPaths: filesWindow.pendingDeletePaths
                        totalSizeLabel: filesWindow.selectedTotalBytes > 0 ? filesWindow.formatSize(filesWindow.selectedTotalBytes) : ""
                        onCancelled: {
                            filesWindow.pendingDeletePaths = []
                            filesWindow.focusKeyboardRoot()
                        }
                        onConfirmed: function(paths) {
                            filesWindow.pendingDeletePaths = []
                            AetherBridge.requestFilesBatchOperate("delete_permanent", paths, "", "skip", true)
                            filesWindow.clearActiveSelection()
                            filesWindow.focusKeyboardRoot()
                        }
                    }
                }
            }

            Loader {
                id: archiveDialogLoader
                active: filesWindow.pendingArchivePaths.length > 0
                visible: active
                anchors.fill: parent
                z: 53
                sourceComponent: Component {
                    FilesArchiveDialog {
                        targetPaths: filesWindow.pendingArchivePaths
                        capabilities: AetherBridge.filesArchiveCaps
                        safeAccent: filesWindow.safeAccent
                        onCancelled: {
                            filesWindow.pendingArchivePaths = []
                            filesWindow.focusKeyboardRoot()
                        }
                        onCreateRequested: function(sources, archiveName, format) {
                            filesWindow.pendingArchivePaths = []
                            AetherBridge.requestFilesCreateArchive(sources, filesWindow.activePanePath(), archiveName, format)
                            filesWindow.focusKeyboardRoot()
                        }
                    }
                }
            }

            Loader {
                id: propsDialogLoader
                active: AetherBridge.filesProperties !== null
                visible: active
                anchors.fill: parent
                z: 52
                sourceComponent: Component {
                    FilesPropertiesDialog {
                        id: propsDialog
                        properties: AetherBridge.filesProperties
                        hashResult: AetherBridge.filesHashResult
                        safeAccent: filesWindow.safeAccent
                        Component.onDestruction: filesWindow.propsDialogFocused = false
                        onInputActiveFocusChanged: filesWindow.propsDialogFocused = propsDialog.inputActiveFocus
                        onClosed: {
                            AetherBridge.clearFilesProperties()
                            AetherBridge.clearFilesHashResult()
                            filesWindow.focusKeyboardRoot()
                        }
                        onApplyPermissions: function(path, modeOctal, recursive) {
                            AetherBridge.requestFilesSetPermissions(path, modeOctal, recursive)
                        }
                        onComputeHashRequested: function(path) {
                            AetherBridge.requestFilesComputeHash(path)
                        }
                    }
                }
            }

            Loader {
                id: conflictDialogLoader
                active: filesWindow.activeConflictJob !== null
                visible: active
                anchors.fill: parent
                z: 55
                sourceComponent: Component {
                    FilesConflictDialog {
                        activeJob: filesWindow.activeConflictJob
                        safeAccent: filesWindow.safeAccent
                        onResolved: function(jobId, resolution, applyAll) {
                            AetherBridge.requestFilesJobResolveConflict(jobId, resolution, applyAll)
                        }
                        onCancelled: function(jobId) {
                            AetherBridge.requestFilesJobCancel(jobId)
                        }
                    }
                }
            }

            Loader {
                id: batchRenameDialogLoader
                active: filesWindow.batchRenameOpen
                visible: active
                anchors.fill: parent
                z: 54
                sourceComponent: Component {
                    FilesBatchRenameDialog {
                        id: batchRenameDialog
                        open: true
                        dirPath: filesWindow.activePanePath()
                        targetPaths: filesWindow.batchRenamePaths
                        preview: AetherBridge.filesBatchRenamePreview
                        safeAccent: filesWindow.safeAccent
                        Component.onCompleted: batchRenameDialog.requestPreviewNow()
                        onPreviewRequested: function(spec) { AetherBridge.requestFilesBatchRenamePreview(spec) }
                        onApplyRequested: function(spec) {
                            AetherBridge.requestFilesBatchRenameApply(spec)
                            filesWindow.batchRenameOpen = false
                            AetherBridge.clearFilesBatchRenamePreview()
                            filesWindow.focusKeyboardRoot()
                        }
                        onClosed: {
                            filesWindow.batchRenameOpen = false
                            AetherBridge.clearFilesBatchRenamePreview()
                            filesWindow.focusKeyboardRoot()
                        }
                    }
                }
            }

            Loader {
                id: dryRunDialogLoader
                active: AetherBridge.filesTransferSimulation !== null
                visible: active
                anchors.fill: parent
                z: 56
                sourceComponent: Component {
                    FilesDryRunDialog {
                        simulation: AetherBridge.filesTransferSimulation
                        pendingSources: filesWindow.pendingSimSources
                        safeAccent: filesWindow.safeAccent
                        onCancelled: {
                            AetherBridge.clearFilesTransferSimulation()
                            filesWindow.pendingSimSources = []
                            filesWindow.focusKeyboardRoot()
                        }
                        onExecuteRequested: function(sources, destDir, isMove) {
                            AetherBridge.clearFilesTransferSimulation()
                            filesWindow.pendingSimSources = []
                            AetherBridge.requestFilesEnqueueTransfer(sources, destDir, isMove)
                            filesWindow.focusKeyboardRoot()
                        }
                    }
                }
            }

            Loader {
                id: dupDialogLoader
                active: filesWindow.dupOpen
                visible: active
                anchors.fill: parent
                z: 56
                sourceComponent: Component {
                    FilesDuplicatesDialog {
                        id: dupDialog
                        open: true
                        rootDir: filesWindow.activePanePath()
                        busy: AetherBridge.filesDuplicatesBusy
                        result: AetherBridge.filesDuplicates
                        safeAccent: filesWindow.safeAccent
                        Component.onCompleted: dupDialog.forceActiveFocus()
                        onStartRequested: function(dir) {
                            filesWindow.lastDupReqId = AetherBridge.requestFilesFindDuplicatesStart(dir, filesWindow.showHidden, 1)
                        }
                        onCancelRequested: AetherBridge.requestFilesFindDuplicatesCancel(filesWindow.lastDupReqId)
                        onQuickLookRequested: function(p) { AetherBridge.requestQuickLook(p) }
                        onTrashRequested: function(paths) {
                            filesWindow.requestTrashBatch(paths)
                        }
                        onClosed: {
                            filesWindow.dupOpen = false
                            AetherBridge.clearFilesDuplicates()
                            filesWindow.focusKeyboardRoot()
                        }
                    }
                }
            }

            Timer {
                id: typeAheadResetTimer
                interval: 700
                repeat: false
                running: false
                onTriggered: filesWindow.typeAheadQuery = ""
            }

            Timer {
                id: lassoEdgeScrollTimer
                interval: 16
                repeat: true
                running: filesWindow.lassoActive && filesWindow.edgeScrollVelocity !== 0
                onTriggered: filesWindow.tickLassoEdgeScroll()
            }

            Item {
                id: nativeDragProxy
                width: 1
                height: 1
                visible: false
                Drag.dragType: Drag.Automatic
                Drag.supportedActions: Qt.CopyAction | Qt.MoveAction
                Drag.proposedAction: Qt.CopyAction
                Drag.hotSpot: Qt.point(8, 8)
                Drag.onDragFinished: function(dropAction) {
                    filesWindow.resetAfterNativeDrag()
                }
            }

            Rectangle {
                visible: filesWindow.itemDragActive && filesWindow.itemDragMoved && !filesWindow.nativeDragRunning
                x: Math.max(8, Math.min(rootCard.width - width - 8, filesWindow.itemDragX + 14))
                y: Math.max(8, Math.min(rootCard.height - height - 8, filesWindow.itemDragY + 14))
                z: 35
                enabled: false
                implicitWidth: dragBadgeRow.implicitWidth + 18
                implicitHeight: 28
                radius: 14
                color: AetherBridge.glassPopoverTop
                border.width: 1.5
                border.color: filesWindow.dropTargetPath.length > 0 ? AetherBridge.primary : AetherBridge.outline

                RowLayout {
                    id: dragBadgeRow
                    anchors.centerIn: parent
                    spacing: 6

                    Text {
                        text: filesWindow.itemDragCopyMode ? "\uf0c5" : "\uf07c"
                        color: filesWindow.safeAccent
                        font.pixelSize: 11
                    }

                    Text {
                        text: String(filesWindow.itemDragPaths.length) + " · "
                            + AetherI18n.t(filesWindow.itemDragCopyMode ? "files_drag_copy" : "files_drag_move")
                            + (filesWindow.dropTargetPath.length > 0 ? (" → " + filesWindow.baseFolderTitle(filesWindow.dropTargetPath)) : "")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.bold: true
                    }
                }
            }
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"
import "files"
import "files/FilesFormatHelper.js" as FormatHelper

PanelWindow {
    id: filesWindow

    signal closeRequested()

    property bool showTrash: false
    property bool showHidden: false
    property bool gridView: false
    property bool filterOpen: false
    property string filterQuery: ""
    property string sortBy: "name"
    property bool descending: false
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
        || searchPanel.inputActiveFocus
        || propsDialog.inputActiveFocus
        || newFileInput.activeFocus
        || newFolderInput.activeFocus
        || renameInput.activeFocus
        || batchRenameDialog.visible
        || archiveDialog.visible
        || dryRunDialog.visible
        || dupDialog.visible
        || confirmDelete.visible
        || conflictDialog.visible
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

    function isPathSelected(pathStr) {
        return filesWindow.selectedPaths.indexOf(String(pathStr || "")) !== -1
    }

    function isPathCut(pathStr) {
        return filesWindow.cutPaths.indexOf(String(pathStr || "")) !== -1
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

    function handleItemClick(idx, entry, modifiers) {
        if (!entry || !entry.path) {
            return
        }
        const pathStr = String(entry.path)
        const ctrl = Boolean(modifiers & Qt.ControlModifier)
        const shift = Boolean(modifiers & Qt.ShiftModifier)
        filesWindow.cursorIndex = idx
        if (shift && filesWindow.anchorIndex >= 0 && filesWindow.entries.length > 0) {
            const start = Math.min(filesWindow.anchorIndex, idx)
            const end = Math.max(filesWindow.anchorIndex, idx)
            const range = []
            for (let i = start; i <= end; i++) {
                if (filesWindow.entries[i] && filesWindow.entries[i].path) {
                    range.push(String(filesWindow.entries[i].path))
                }
            }
            filesWindow.selectedPaths = range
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
        } else {
            filesWindow.selectedPaths = all
        }
    }

    function clearSelection() {
        filesWindow.selectedPaths = []
        filesWindow.anchorIndex = -1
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
            filesWindow.pageLimit
        )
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
            AetherBridge.requestSetFilesWatches([])
            return
        }
        const list = []
        if (filesWindow.currentPath.length > 0) list.push(filesWindow.currentPath)
        if (filesWindow.dualPane && filesWindow.secondaryPath.length > 0 && filesWindow.secondaryPath !== filesWindow.currentPath) {
            list.push(filesWindow.secondaryPath)
        }
        AetherBridge.requestSetFilesWatches(list)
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
        AetherBridge.requestListFilesDir(String(t.path), filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, filesWindow.filterQuery, 0, filesWindow.pageLimit)
        filesWindow.syncWatches()
        if (filesWindow.showGit && String(t.path).length > 0) {
            AetherBridge.requestFilesGetGitStatus(String(t.path))
        }
    }

    function closeTabAt(idx) {
        if (filesWindow.tabs.length <= 1 || idx < 0 || idx >= filesWindow.tabs.length) return
        const copy = filesWindow.tabs.slice()
        copy.splice(idx, 1)
        filesWindow.tabs = copy
        const nextIdx = Math.max(0, Math.min(copy.length - 1, filesWindow.activeTabIndex >= idx ? filesWindow.activeTabIndex - 1 : filesWindow.activeTabIndex))
        filesWindow.activeTabIndex = nextIdx
        filesWindow.switchToTab(nextIdx)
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
        if (filesWindow.snapshot && String(filesWindow.snapshot.current_path || "") === clean) {
            filesWindow.secondaryParentPath = filesWindow.parentPath
            filesWindow.secondaryEntries = filesWindow.entries.slice()
            filesWindow.pendingSnapshotTarget = ""
            filesWindow.syncWatches()
            return
        }
        filesWindow.pendingSnapshotTarget = "secondary"
        AetherBridge.requestListFilesDir(clean, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit)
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
        batchRenameDialog.requestPreviewNow()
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
        dupDialog.forceActiveFocus()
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
        filesWindow.filterQuery = ""
        filesWindow.filterOpen = false
        searchPanel.clearInput()
        AetherBridge.clearFilesSearchResults()
        filesWindow.cursorIndex = 0
        filesWindow.clearSelection()
        filesWindow.statusBanner = ""
        filesWindow.statusIsError = false
        breadcrumbs.editMode = false
        filesWindow.activePane = 0
        filesWindow.pendingSnapshotTarget = "primary"
        AetherBridge.clearFilesQuickLook()
        AetherBridge.requestListFilesDir(clean, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit)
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
        filesWindow.renamingPath = ""
        filesWindow.filterOpen = false
        filesWindow.clearSelection()
        filesWindow.cursorIndex = 0
        filesWindow.statusBanner = ""
        AetherBridge.clearFilesQuickLook()
        AetherBridge.requestSetFilesWatches([])
        AetherBridge.requestListTrash()
    }

    function cycleSort() {
        if (filesWindow.sortBy === "name") {
            filesWindow.sortBy = "size"
        } else if (filesWindow.sortBy === "size") {
            filesWindow.sortBy = "modified"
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
            AetherBridge.requestFilesTrashBatch(paths)
        }
        filesWindow.clearActiveSelection()
    }

    function requestPermanentDeletePrompt() {
        const paths = filesWindow.activePaneSelection()
        if (paths.length > 0) {
            filesWindow.pendingDeletePaths = paths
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

    function handleContextMenu(px, py, idx, entry) {
        if (entry && entry.path) {
            if (!filesWindow.isPathSelected(String(entry.path))) {
                filesWindow.selectedPaths = [String(entry.path)]
                filesWindow.cursorIndex = idx
                filesWindow.anchorIndex = idx
            }
            const count = filesWindow.selectedPaths.length
            contextMenu.showAt(px, py, true, count === 1, filesWindow.isArchiveEntry(entry), count)
        } else {
            contextMenu.showAt(px, py, false, false, false, 0)
        }
    }

    function handleEscape() {
        if (dryRunDialog.visible) {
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
        if (confirmDelete.visible) {
            filesWindow.pendingDeletePaths = []
            filesWindow.focusKeyboardRoot()
            return
        }
        if (contextMenu.open) {
            contextMenu.hideMenu()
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
            if (AetherBridge.filesSearchBusy) {
                AetherBridge.requestFilesSearchCancel(filesWindow.lastSearchReqId)
            }
            filesWindow.filterOpen = false
            filesWindow.filterQuery = ""
            searchPanel.clearInput()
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
        filesWindow.closeRequested()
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
        }
        function onFilesActionReportChanged() {
            const rep = AetherBridge.filesActionReport
            if (!rep || !rep.ok) {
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
        function onFilesSnapshotChanged() {
            const snap = AetherBridge.filesSnapshot
            if (!snap || !snap.current_path) return
            const snapPath = String(snap.current_path)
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
            filesWindow.primarySnapshot = snap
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

    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: AetherBridge.filesVisible ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    WlrLayershell.namespace: "aether:files"
    color: Qt.rgba(0, 0, 0, 0)

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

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
        if (filesWindow.homePath.length > 0) {
            filesWindow.initFirstTab(filesWindow.homePath)
            filesWindow.pushHistory(filesWindow.homePath)
            filesWindow.syncWatches()
            if (filesWindow.showGit) {
                AetherBridge.requestFilesGetGitStatus(filesWindow.homePath)
            }
        }
        filesWindow.pendingSnapshotTarget = "primary"
        AetherBridge.requestListFilesDir(filesWindow.homePath, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit)
        AetherBridge.requestListTrash()
        filesWindow.focusKeyboardRoot()
    }

    Component.onDestruction: {
        AetherBridge.clearFilesQuickLook()
        AetherBridge.clearFilesOpenWith()
        AetherBridge.clearFilesProperties()
        AetherBridge.clearFilesHashResult()
        AetherBridge.clearFilesTransferSimulation()
        AetherBridge.clearFilesDuplicates()
        AetherBridge.clearFilesSearchResults()
        AetherBridge.clearFilesBatchRenamePreview()
        if (AetherBridge.filesSearchBusy) {
            AetherBridge.requestFilesSearchCancel(filesWindow.lastSearchReqId)
        }
        if (AetherBridge.filesDuplicatesBusy) {
            AetherBridge.requestFilesFindDuplicatesCancel(filesWindow.lastDupReqId)
        }
        AetherBridge.requestSetFilesWatches([])
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.46
        )

        MouseArea {
            anchors.fill: parent
            onClicked: filesWindow.handleEscape()
        }
    }

    FocusScope {
        id: filesShell
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        width: filesWindow.dualPane
            ? Math.min(1380, Math.max(820, filesWindow.width - 48))
            : Math.min(1040, Math.max(660, filesWindow.width - 72))
        height: Math.min(680, Math.max(440, filesWindow.height - 80))
        anchors.centerIn: parent
        focus: true

        Item {
            id: keySink
            focus: true
        }

        Keys.onEscapePressed: filesWindow.handleEscape()
        Keys.onPressed: function(event) {
            const ctrl = Boolean(event.modifiers & Qt.ControlModifier)
            const shift = Boolean(event.modifiers & Qt.ShiftModifier)
            const alt = Boolean(event.modifiers & Qt.AltModifier)
            if (event.key === Qt.Key_T && ctrl && !shift && !filesWindow.anyInputFocused) {
                filesWindow.addNewTab(filesWindow.currentPath)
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
            if (event.key === Qt.Key_F4 && !filesWindow.anyInputFocused) {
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
                searchPanel.focusInput()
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
            if (event.key === Qt.Key_Z && ctrl && !filesWindow.anyInputFocused) {
                AetherBridge.requestFilesUndo()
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
            if (filesWindow.anyInputFocused || filesWindow.showTrash || contextMenu.open || confirmDelete.visible || archiveDialog.visible || propsDialog.visible || conflictDialog.visible) {
                return
            }
            if ((event.key === Qt.Key_A || event.key === Qt.Key_E) && ctrl && !shift && !alt) {
                filesWindow.selectAllEntries()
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
                AetherBridge.requestFilesDuplicate(filesWindow.activePaneSelection())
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
            } else if (event.key === Qt.Key_Up && filesWindow.activePane === 0 && filesWindow.cursorIndex > 0) {
                filesWindow.cursorIndex -= 1
                const item = filesWindow.entries[filesWindow.cursorIndex]
                if (item && item.path) {
                    filesWindow.selectedPaths = [String(item.path)]
                    filesWindow.anchorIndex = filesWindow.cursorIndex
                }
                event.accepted = true
            } else if (event.key === Qt.Key_Down && filesWindow.activePane === 0 && filesWindow.cursorIndex + 1 < filesWindow.entries.length) {
                filesWindow.cursorIndex += 1
                const item = filesWindow.entries[filesWindow.cursorIndex]
                if (item && item.path) {
                    filesWindow.selectedPaths = [String(item.path)]
                    filesWindow.anchorIndex = filesWindow.cursorIndex
                }
                event.accepted = true
            }
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: filesWindow.focusKeyboardRoot()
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
                                    onClicked: AetherBridge.requestFilesUnmountDevice(String(devRow.modelData.device_path))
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
                            readOnlyMode: filesWindow.showTrash
                            readOnlyLabel: AetherI18n.t("files_trash")
                            rowRadius: filesWindow.rowRadius
                            onNavigateRequested: function(targetPath) {
                                filesWindow.navigate(targetPath, true)
                                filesWindow.focusKeyboardRoot()
                            }
                            onEditCancelled: filesWindow.focusKeyboardRoot()
                        }

                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf002"
                            active: filesWindow.filterOpen || filesWindow.filterQuery.length > 0
                            onClicked: {
                                filesWindow.filterOpen = !filesWindow.filterOpen
                                if (filesWindow.filterOpen) {
                                    searchPanel.focusInput()
                                } else {
                                    if (AetherBridge.filesSearchBusy) {
                                        AetherBridge.requestFilesSearchCancel(filesWindow.lastSearchReqId)
                                    }
                                    filesWindow.filterQuery = ""
                                    searchPanel.clearInput()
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
                                    : AetherI18n.t("files_sort_name"))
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
                            icon: "\uf021"
                            onClicked: filesWindow.requestReload(0)
                        }
                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf00d"
                            onClicked: filesWindow.closeRequested()
                        }
                    }

                    FilesSearchPanel {
                        id: searchPanel
                        open: filesWindow.filterOpen && !filesWindow.showTrash
                        busy: AetherBridge.filesSearchBusy
                        results: AetherBridge.filesSearchResults
                        safeAccent: filesWindow.safeAccent
                        rowRadius: filesWindow.rowRadius
                        onLocalQueryChanged: function(txt) {
                            if (!filesWindow.showTrash) {
                                filesWindow.filterQuery = txt
                                filesWindow.clearSelection()
                                filesWindow.requestReload(0)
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
                        border.width: filesWindow.dualPane && filesWindow.activePane === 0 ? 2 : 1
                        border.color: filesWindow.dualPane && filesWindow.activePane === 0
                            ? Qt.rgba(filesWindow.safeAccent.r, filesWindow.safeAccent.g, filesWindow.safeAccent.b, 0.72)
                            : AetherBridge.outline
                        clip: true

                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: function(mouse) {
                                filesWindow.activePane = 0
                                if (mouse.button === Qt.RightButton && !filesWindow.showTrash) {
                                    const pt = contentPane.mapToItem(rootCard, mouse.x, mouse.y)
                                    filesWindow.handleContextMenu(pt.x, pt.y, -1, null)
                                } else {
                                    filesWindow.clearSelection()
                                    filesWindow.focusKeyboardRoot()
                                }
                            }
                        }

                        ListView {
                            id: filesList
                            visible: !filesWindow.showTrash && !filesWindow.gridView && filesWindow.entries.length > 0
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 4
                            model: filesWindow.entries
                            currentIndex: filesWindow.cursorIndex

                            delegate: Rectangle {
                                id: fileRow
                                required property var modelData
                                required property int index
                                readonly property bool selected: filesWindow.isPathSelected(String(fileRow.modelData.path || ""))
                                readonly property bool isCut: filesWindow.isPathCut(String(fileRow.modelData.path || ""))
                                width: filesList.width
                                height: 42
                                radius: filesWindow.rowRadius
                                opacity: fileRow.isCut ? 0.48 : 1.0
                                color: fileRow.selected
                                    ? filesWindow.safeAccentSubtle
                                    : (rowMouse.containsMouse
                                        ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.06)
                                        : Qt.rgba(0, 0, 0, 0))
                                border.width: fileRow.selected ? 1 : 0
                                border.color: filesWindow.safeAccent

                                MouseArea {
                                    id: rowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: function(mouse) {
                                        if (mouse.button === Qt.RightButton) {
                                            const pt = fileRow.mapToItem(rootCard, mouse.x, mouse.y)
                                            filesWindow.handleContextMenu(pt.x, pt.y, fileRow.index, fileRow.modelData)
                                        } else {
                                            filesWindow.handleItemClick(fileRow.index, fileRow.modelData, mouse.modifiers)
                                        }
                                    }
                                    onDoubleClicked: function(mouse) {
                                        if (mouse.button === Qt.LeftButton) {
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
                            anchors.fill: parent
                            anchors.margins: 8
                            cellWidth: 132
                            cellHeight: 122
                            clip: true
                            model: filesWindow.entries

                            delegate: Item {
                                id: gridSlot
                                required property var modelData
                                required property int index
                                readonly property bool selected: filesWindow.isPathSelected(String(gridSlot.modelData.path || ""))
                                readonly property bool isCut: filesWindow.isPathCut(String(gridSlot.modelData.path || ""))
                                width: filesGrid.cellWidth
                                height: filesGrid.cellHeight

                                Rectangle {
                                    anchors.fill: parent
                                    anchors.margins: 4
                                    radius: filesWindow.rowRadius
                                    opacity: gridSlot.isCut ? 0.48 : 1.0
                                    color: gridSlot.selected
                                        ? filesWindow.safeAccentSubtle
                                        : (gridMouse.containsMouse
                                            ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.06)
                                            : Qt.rgba(AetherBridge.surfaceContainerColor.r, AetherBridge.surfaceContainerColor.g, AetherBridge.surfaceContainerColor.b, 0.35))
                                    border.width: 1
                                    border.color: gridSlot.selected ? filesWindow.safeAccent : filesWindow.safeOutline

                                    MouseArea {
                                        id: gridMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                                        onClicked: function(mouse) {
                                            if (mouse.button === Qt.RightButton) {
                                                const pt = gridSlot.mapToItem(rootCard, mouse.x, mouse.y)
                                                filesWindow.handleContextMenu(pt.x, pt.y, gridSlot.index, gridSlot.modelData)
                                            } else {
                                                filesWindow.handleItemClick(gridSlot.index, gridSlot.modelData, mouse.modifiers)
                                            }
                                        }
                                        onDoubleClicked: function(mouse) {
                                            if (mouse.button === Qt.LeftButton) {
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

                        FilesQuickLookDialog {
                            payload: filesWindow.quickLook
                            safeAccent: filesWindow.safeAccent
                            rowRadius: filesWindow.rowRadius
                            onCloseRequested: AetherBridge.clearFilesQuickLook()
                            onOpenExternalRequested: function(p) { AetherBridge.requestOpenFileEntry(p) }
                        }
                    }

                    FilesPaneView {
                        id: secondaryPaneView
                        visible: filesWindow.dualPane && !filesWindow.showTrash
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        panePath: filesWindow.secondaryPath
                        parentPath: filesWindow.secondaryParentPath
                        entries: filesWindow.secondaryEntries
                        selectedPaths: filesWindow.secondarySelectedPaths
                        gitStatusMap: filesWindow.secondaryPath === filesWindow.currentPath ? filesWindow.gitStatusMap : ({})
                        activePane: filesWindow.activePane === 1
                        safeAccent: filesWindow.safeAccent
                        rowRadius: filesWindow.rowRadius
                        onActivated: {
                            filesWindow.activePane = 1
                            filesWindow.focusKeyboardRoot()
                        }
                        onNavigateRequested: function(targetPath) {
                            filesWindow.navigateSecondary(targetPath)
                            filesWindow.focusKeyboardRoot()
                        }
                        onSelectionChanged: function(paths) { filesWindow.secondarySelectedPaths = paths }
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
                            const pt = secondaryPaneView.mapToItem(rootCard, px, py)
                            if (entry && entry.path) {
                                const cnt = filesWindow.secondarySelectedPaths.length
                                contextMenu.showAt(pt.x, pt.y, true, cnt === 1, filesWindow.isArchiveEntry(entry), cnt)
                            } else {
                                contextMenu.showAt(pt.x, pt.y, false, false, false, 0)
                            }
                        }
                    }
                    }

                    FilesShelfDrawer {
                        open: filesWindow.shelfOpen
                        paths: filesWindow.shelfPaths
                        safeAccent: filesWindow.safeAccent
                        rowRadius: filesWindow.rowRadius
                        onRemovePath: function(p) { filesWindow.removeShelfPath(p) }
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
                                AetherBridge.requestFilesTrashBatch(filesWindow.shelfPaths)
                            }
                            filesWindow.shelfPaths = []
                        }
                        onClearRequested: filesWindow.shelfPaths = []
                        onCloseRequested: {
                            filesWindow.shelfOpen = false
                            filesWindow.focusKeyboardRoot()
                        }
                    }

                    FilesJobsDrawer {
                        jobs: AetherBridge.filesJobs
                        safeAccent: filesWindow.safeAccent
                        rowRadius: filesWindow.rowRadius
                        onPauseJob: function(jobId) { AetherBridge.requestFilesJobPause(jobId) }
                        onResumeJob: function(jobId) { AetherBridge.requestFilesJobResume(jobId) }
                        onCancelJob: function(jobId) { AetherBridge.requestFilesJobCancel(jobId) }
                        onDismissAll: AetherBridge.requestFilesJobsDismiss(0)
                    }

                    FilesTerminalLogDrawer {
                        open: filesWindow.termLogOpen
                        entries: AetherBridge.filesTerminalHistory
                        safeAccent: filesWindow.safeAccent
                        rowRadius: filesWindow.rowRadius
                        onCloseRequested: {
                            filesWindow.termLogOpen = false
                            filesWindow.focusKeyboardRoot()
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
                                return String(filesWindow.entries.length) + " / " + String(filesWindow.totalEntries) + " " + AetherI18n.t("files_items_label")
                            }
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.features: ({ "tnum": 1 })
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

            FilesContextMenu {
                id: contextMenu
                showHiddenState: filesWindow.showHidden
                openWithApps: AetherBridge.filesOpenWithApps
                openWithMime: AetherBridge.filesOpenWithMime
                onDismissed: filesWindow.focusKeyboardRoot()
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
                onCopyPathSelected: function(asUri) {
                    const entry = filesWindow.activePanePrimaryEntry()
                    if (entry && entry.path) {
                        AetherBridge.requestFilesCopyPath(String(entry.path), asUri)
                    }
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

            FilesConfirmDeleteDialog {
                id: confirmDelete
                targetPaths: filesWindow.pendingDeletePaths
                onCancelled: {
                    filesWindow.pendingDeletePaths = []
                    filesWindow.focusKeyboardRoot()
                }
                onConfirmed: function(paths) {
                    filesWindow.pendingDeletePaths = []
                    AetherBridge.requestFilesDeletePermanent(paths)
                    filesWindow.clearSelection()
                    filesWindow.focusKeyboardRoot()
                }
            }

            FilesArchiveDialog {
                id: archiveDialog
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

            FilesPropertiesDialog {
                id: propsDialog
                properties: AetherBridge.filesProperties
                hashResult: AetherBridge.filesHashResult
                safeAccent: filesWindow.safeAccent
                onClosed: {
                    AetherBridge.clearFilesProperties()
                    AetherBridge.clearFilesHashResult()
                    filesWindow.focusKeyboardRoot()
                }
                onApplyPermissions: function(path, modeOctal) {
                    AetherBridge.requestFilesSetPermissions(path, modeOctal)
                }
                onComputeHashRequested: function(path) {
                    AetherBridge.requestFilesComputeHash(path)
                }
            }

            FilesConflictDialog {
                id: conflictDialog
                activeJob: filesWindow.activeConflictJob
                safeAccent: filesWindow.safeAccent
                onResolved: function(jobId, resolution, applyAll) {
                    AetherBridge.requestFilesJobResolveConflict(jobId, resolution, applyAll)
                }
                onCancelled: function(jobId) {
                    AetherBridge.requestFilesJobCancel(jobId)
                }
            }

            FilesBatchRenameDialog {
                id: batchRenameDialog
                open: filesWindow.batchRenameOpen
                dirPath: filesWindow.activePanePath()
                targetPaths: filesWindow.batchRenamePaths
                preview: AetherBridge.filesBatchRenamePreview
                safeAccent: filesWindow.safeAccent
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

            FilesDryRunDialog {
                id: dryRunDialog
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

            FilesDuplicatesDialog {
                id: dupDialog
                open: filesWindow.dupOpen
                rootDir: filesWindow.activePanePath()
                busy: AetherBridge.filesDuplicatesBusy
                result: AetherBridge.filesDuplicates
                safeAccent: filesWindow.safeAccent
                onStartRequested: function(dir) {
                    filesWindow.lastDupReqId = AetherBridge.requestFilesFindDuplicatesStart(dir, filesWindow.showHidden, 1)
                }
                onCancelRequested: AetherBridge.requestFilesFindDuplicatesCancel(filesWindow.lastDupReqId)
                onQuickLookRequested: function(p) { AetherBridge.requestQuickLook(p) }
                onTrashRequested: function(paths) {
                    if (Array.isArray(paths) && paths.length > 0) {
                        AetherBridge.requestFilesTrashBatch(paths)
                    }
                }
                onClosed: {
                    filesWindow.dupOpen = false
                    AetherBridge.clearFilesDuplicates()
                    filesWindow.focusKeyboardRoot()
                }
            }
        }
    }
}

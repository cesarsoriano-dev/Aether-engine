pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"
import "files"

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
    property bool newFolderOpen: false
    property string renamingPath: ""
    property var pendingDeletePaths: []
    property var pendingArchivePaths: []
    property string statusBanner: ""
    property bool statusIsError: false
    property string homePath: Quickshell.env("HOME") || ""
    property var navHistory: []
    property int navHistoryIndex: -1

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

    readonly property var snapshot: AetherBridge.filesSnapshot
    readonly property string currentPath: snapshot && snapshot.current_path ? String(snapshot.current_path) : homePath
    readonly property string parentPath: snapshot && snapshot.parent_path ? String(snapshot.parent_path) : ""
    readonly property var entries: snapshot && Array.isArray(snapshot.entries) ? snapshot.entries : []
    readonly property int totalEntries: snapshot ? Number(snapshot.total_entries || entries.length) : 0
    readonly property bool hasMore: snapshot ? Boolean(snapshot.has_more) : false
    readonly property int trashCount: snapshot ? Number(snapshot.trash_count || 0) : 0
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
    readonly property bool anyInputFocused: breadcrumbs.editMode || filterInput.activeFocus || newFolderInput.activeFocus || renameInput.activeFocus
    readonly property int selectedTotalBytes: {
        let sum = 0
        for (let i = 0; i < filesWindow.entries.length; i++) {
            const item = filesWindow.entries[i]
            if (item && filesWindow.isPathSelected(String(item.path))) {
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
        if (entry.kind === "directory") {
            return "\uf07b"
        }
        if (entry.kind === "symlink") {
            return "\uf0c1"
        }
        const ext = String(entry.ext || "").toLowerCase()
        if (ext === "png" || ext === "jpg" || ext === "jpeg" || ext === "webp" || ext === "gif") {
            return "\uf03e"
        }
        if (ext === "rs" || ext === "qml" || ext === "js" || ext === "ts" || ext === "py" || ext === "json" || ext === "toml") {
            return "\uf121"
        }
        if (ext === "mp4" || ext === "webm" || ext === "mkv") {
            return "\uf03d"
        }
        if (ext === "mp3" || ext === "flac" || ext === "ogg" || ext === "wav") {
            return "\uf001"
        }
        return "\uf15b"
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
        filesShell.forceActiveFocus()
    }

    function selectAllEntries() {
        const all = []
        for (let i = 0; i < filesWindow.entries.length; i++) {
            if (filesWindow.entries[i] && filesWindow.entries[i].path) {
                all.push(String(filesWindow.entries[i].path))
            }
        }
        filesWindow.selectedPaths = all
    }

    function clearSelection() {
        filesWindow.selectedPaths = []
        filesWindow.anchorIndex = -1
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

    function navigate(pathStr, recordHistory) {
        const clean = String(pathStr || "").trim()
        if (recordHistory !== false && clean.length > 0) {
            filesWindow.pushHistory(clean)
        }
        filesWindow.showTrash = false
        filesWindow.newFolderOpen = false
        filesWindow.renamingPath = ""
        filesWindow.filterQuery = ""
        filesWindow.filterOpen = false
        filterInput.text = ""
        filesWindow.cursorIndex = 0
        filesWindow.clearSelection()
        filesWindow.statusBanner = ""
        filesWindow.statusIsError = false
        breadcrumbs.editMode = false
        AetherBridge.clearFilesQuickLook()
        AetherBridge.requestListFilesDir(clean, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit)
        AetherBridge.requestSetFilesWatch(clean)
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
        filesWindow.newFolderOpen = false
        filesWindow.renamingPath = ""
        filesWindow.filterOpen = false
        filesWindow.clearSelection()
        filesWindow.cursorIndex = 0
        filesWindow.statusBanner = ""
        AetherBridge.clearFilesQuickLook()
        AetherBridge.requestSetFilesWatch("")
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
            return
        }
        const entry = filesWindow.primarySelectedEntry()
        if (entry && entry.path) {
            AetherBridge.requestQuickLook(String(entry.path))
        }
    }

    function activateEntry(entry) {
        if (!entry) {
            return
        }
        if (entry.kind === "directory") {
            filesWindow.navigate(String(entry.path), true)
        } else {
            AetherBridge.requestOpenFileEntry(String(entry.path))
        }
    }

    function beginRenameSelected() {
        const entry = filesWindow.primarySelectedEntry()
        if (entry && entry.path) {
            filesWindow.renamingPath = String(entry.path)
            renameInput.text = String(entry.name || "")
            renameInput.forceActiveFocus()
            renameInput.selectAll()
        }
    }

    function requestTrashSelected() {
        const paths = filesWindow.activeSelectionPaths()
        for (let i = 0; i < paths.length; i++) {
            AetherBridge.requestTrashFileEntry(paths[i])
        }
        filesWindow.clearSelection()
    }

    function requestPermanentDeletePrompt() {
        const paths = filesWindow.activeSelectionPaths()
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
            contextMenu.showAt(px, py, true, count === 1, filesWindow.isArchiveEntry(entry))
        } else {
            contextMenu.showAt(px, py, false, false, false)
        }
    }

    function handleEscape() {
        if (filesWindow.activeConflictJob !== null) {
            AetherBridge.requestFilesJobCancel(Number(filesWindow.activeConflictJob.id))
            return
        }
        if (AetherBridge.filesProperties !== null) {
            AetherBridge.clearFilesProperties()
            filesShell.forceActiveFocus()
            return
        }
        if (filesWindow.pendingArchivePaths.length > 0) {
            filesWindow.pendingArchivePaths = []
            filesShell.forceActiveFocus()
            return
        }
        if (confirmDelete.visible) {
            filesWindow.pendingDeletePaths = []
            filesShell.forceActiveFocus()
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
            filesShell.forceActiveFocus()
            return
        }
        if (filesWindow.filterOpen) {
            filesWindow.filterOpen = false
            filesWindow.filterQuery = ""
            filterInput.text = ""
            filesWindow.requestReload(0)
            filesShell.forceActiveFocus()
            return
        }
        if (filesWindow.newFolderOpen) {
            filesWindow.newFolderOpen = false
            filesShell.forceActiveFocus()
            return
        }
        if (filesWindow.renamingPath.length > 0) {
            filesWindow.renamingPath = ""
            filesShell.forceActiveFocus()
            return
        }
        filesWindow.closeRequested()
    }

    Connections {
        target: AetherBridge
        function onFilesActionRevisionChanged() {
            filesWindow.statusBanner = AetherBridge.filesActionError
            filesWindow.statusIsError = AetherBridge.filesActionError.length > 0
        }
        function onFilesSnapshotChanged() {
            if (filesWindow.homePath.length === 0 && filesWindow.snapshot && filesWindow.snapshot.current_path) {
                filesWindow.homePath = String(filesWindow.snapshot.current_path)
            }
            if (filesWindow.navHistory.length === 0 && filesWindow.currentPath.length > 0) {
                filesWindow.pushHistory(filesWindow.currentPath)
            }
        }
    }

    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "aether:files"
    color: "transparent"

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    Component.onCompleted: {
        AetherBridge.clearFilesQuickLook()
        AetherBridge.clearFilesProperties()
        AetherBridge.requestFilesGetUserDirs()
        AetherBridge.requestFilesArchiveCapabilities()
        AetherBridge.requestFilesListMounts()
        if (filesWindow.homePath.length > 0) {
            filesWindow.pushHistory(filesWindow.homePath)
            AetherBridge.requestSetFilesWatch(filesWindow.homePath)
        }
        AetherBridge.requestListFilesDir(filesWindow.homePath, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending, "", 0, filesWindow.pageLimit)
        AetherBridge.requestListTrash()
        filesShell.forceActiveFocus()
    }

    Component.onDestruction: {
        AetherBridge.clearFilesQuickLook()
        AetherBridge.clearFilesOpenWith()
        AetherBridge.clearFilesProperties()
        AetherBridge.requestSetFilesWatch("")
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

    Item {
        id: filesShell
        width: Math.min(1040, Math.max(660, filesWindow.width - 72))
        height: Math.min(660, Math.max(440, filesWindow.height - 88))
        anchors.centerIn: parent
        focus: true

        Keys.onEscapePressed: filesWindow.handleEscape()
        Keys.onPressed: function(event) {
            if (event.key === Qt.Key_L && (event.modifiers & Qt.ControlModifier) && !filesWindow.showTrash) {
                breadcrumbs.beginEdit()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_F && (event.modifiers & Qt.ControlModifier) && !filesWindow.showTrash) {
                filesWindow.filterOpen = true
                filterInput.forceActiveFocus()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_H && (event.modifiers & Qt.ControlModifier) && !filesWindow.showTrash) {
                filesWindow.showHidden = !filesWindow.showHidden
                filesWindow.requestReload(0)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Left && (event.modifiers & Qt.AltModifier)) {
                filesWindow.goBack()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Right && (event.modifiers & Qt.AltModifier)) {
                filesWindow.goForward()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Up && (event.modifiers & Qt.AltModifier) && !filesWindow.showTrash && filesWindow.parentPath.length > 0) {
                filesWindow.navigate(filesWindow.parentPath, true)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Z && (event.modifiers & Qt.ControlModifier) && !filesWindow.anyInputFocused) {
                AetherBridge.requestFilesUndo()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_Y && (event.modifiers & Qt.ControlModifier) && !filesWindow.anyInputFocused) {
                AetherBridge.requestFilesRedo()
                event.accepted = true
                return
            }
            if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && (event.modifiers & Qt.AltModifier) && !filesWindow.showTrash) {
                const entry = filesWindow.primarySelectedEntry()
                if (entry && entry.path) {
                    AetherBridge.requestFilesGetProperties(String(entry.path))
                }
                event.accepted = true
                return
            }
            if (filesWindow.anyInputFocused || filesWindow.showTrash || contextMenu.open || confirmDelete.visible || archiveDialog.visible || propsDialog.visible || conflictDialog.visible) {
                return
            }
            if (event.key === Qt.Key_A && (event.modifiers & Qt.ControlModifier)) {
                filesWindow.selectAllEntries()
                event.accepted = true
            } else if (event.key === Qt.Key_C && (event.modifiers & Qt.ControlModifier)) {
                AetherBridge.requestFilesClipboardSet(filesWindow.activeSelectionPaths(), false)
                event.accepted = true
            } else if (event.key === Qt.Key_X && (event.modifiers & Qt.ControlModifier)) {
                AetherBridge.requestFilesClipboardSet(filesWindow.activeSelectionPaths(), true)
                event.accepted = true
            } else if (event.key === Qt.Key_V && (event.modifiers & Qt.ControlModifier)) {
                AetherBridge.requestFilesClipboardPaste(filesWindow.currentPath)
                event.accepted = true
            } else if (event.key === Qt.Key_D && (event.modifiers & Qt.ControlModifier)) {
                AetherBridge.requestFilesDuplicate(filesWindow.activeSelectionPaths())
                event.accepted = true
            } else if (event.key === Qt.Key_F2) {
                filesWindow.beginRenameSelected()
                event.accepted = true
            } else if (event.key === Qt.Key_Delete && (event.modifiers & Qt.ShiftModifier)) {
                filesWindow.requestPermanentDeletePrompt()
                event.accepted = true
            } else if (event.key === Qt.Key_Delete) {
                filesWindow.requestTrashSelected()
                event.accepted = true
            } else if (event.key === Qt.Key_Space) {
                filesWindow.triggerQuickLookSelected()
                event.accepted = true
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                filesWindow.activateEntry(filesWindow.primarySelectedEntry())
                event.accepted = true
            } else if (event.key === Qt.Key_Up && filesWindow.cursorIndex > 0) {
                filesWindow.cursorIndex -= 1
                const item = filesWindow.entries[filesWindow.cursorIndex]
                if (item && item.path) {
                    filesWindow.selectedPaths = [String(item.path)]
                    filesWindow.anchorIndex = filesWindow.cursorIndex
                }
                event.accepted = true
            } else if (event.key === Qt.Key_Down && filesWindow.cursorIndex + 1 < filesWindow.entries.length) {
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
            onClicked: {}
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

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 4

                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf060"
                            enabledState: filesWindow.navHistoryIndex > 0
                            onClicked: filesWindow.goBack()
                        }
                        AetherButton {
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf061"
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
                            currentPath: filesWindow.currentPath
                            readOnlyMode: filesWindow.showTrash
                            readOnlyLabel: AetherI18n.t("files_trash")
                            rowRadius: filesWindow.rowRadius
                            onNavigateRequested: function(targetPath) {
                                filesWindow.navigate(targetPath, true)
                                filesShell.forceActiveFocus()
                            }
                            onEditCancelled: filesShell.forceActiveFocus()
                        }

                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 28; implicitHeight: 30; horizontalPadding: 4; variant: "ghost"
                            icon: "\uf002"
                            active: filesWindow.filterOpen || filesWindow.filterQuery.length > 0
                            onClicked: {
                                filesWindow.filterOpen = !filesWindow.filterOpen
                                if (filesWindow.filterOpen) {
                                    filterInput.forceActiveFocus()
                                } else {
                                    filesWindow.filterQuery = ""
                                    filterInput.text = ""
                                    filesWindow.requestReload(0)
                                    filesShell.forceActiveFocus()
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
                            icon: "\uf65e"
                            onClicked: {
                                filesWindow.newFolderOpen = !filesWindow.newFolderOpen
                                if (filesWindow.newFolderOpen) {
                                    newFolderInput.text = ""
                                    newFolderInput.forceActiveFocus()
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

                    RowLayout {
                        visible: filesWindow.filterOpen && !filesWindow.showTrash
                        Layout.fillWidth: true
                        spacing: 6

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 30
                            radius: filesWindow.rowRadius
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: filterInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                            Controls.TextField {
                                id: filterInput
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
                                placeholderText: AetherI18n.t("files_filter_ph")
                                color: AetherBridge.onSurface
                                placeholderTextColor: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                background: null
                                onTextChanged: {
                                    if (!filesWindow.showTrash) {
                                        filesWindow.filterQuery = text
                                        filesWindow.clearSelection()
                                        filesWindow.requestReload(0)
                                    }
                                }
                                Keys.onEscapePressed: filesWindow.handleEscape()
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
                                        AetherBridge.requestCreateFilesDir(filesWindow.currentPath, name)
                                    }
                                    filesWindow.newFolderOpen = false
                                    filesShell.forceActiveFocus()
                                }
                            }
                        }

                        AetherButton {
                            implicitHeight: 30; fontSize: 11; variant: "primary"
                            text: AetherI18n.t("files_new_folder")
                            onClicked: {
                                const name = newFolderInput.text.trim()
                                if (name.length > 0) {
                                    AetherBridge.requestCreateFilesDir(filesWindow.currentPath, name)
                                }
                                filesWindow.newFolderOpen = false
                                filesShell.forceActiveFocus()
                            }
                        }
                    }

                    RowLayout {
                        visible: filesWindow.renamingPath.length > 0 && !filesWindow.showTrash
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
                                id: renameInput
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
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
                                    filesShell.forceActiveFocus()
                                }
                            }
                        }

                        AetherButton {
                            implicitHeight: 30; fontSize: 11; variant: "ghost"; icon: "\uf00d"
                            onClicked: {
                                filesWindow.renamingPath = ""
                                filesShell.forceActiveFocus()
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
                        id: contentPane
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: filesWindow.rowRadius
                        color: AetherBridge.surfaceContainer
                        border.width: 1
                        border.color: AetherBridge.outline
                        clip: true

                        MouseArea {
                            anchors.fill: parent
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: function(mouse) {
                                if (mouse.button === Qt.RightButton && !filesWindow.showTrash) {
                                    const pt = contentPane.mapToItem(rootCard, mouse.x, mouse.y)
                                    filesWindow.handleContextMenu(pt.x, pt.y, -1, null)
                                } else {
                                    filesWindow.clearSelection()
                                    filesShell.forceActiveFocus()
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

                        AetherGlassCard {
                            visible: filesWindow.quickLook !== null
                            anchors.fill: parent
                            anchors.margins: 18
                            cardRadius: filesWindow.cardRadius
                            padding: 14
                            popoverSurface: true
                            showGlow: true

                            ColumnLayout {
                                anchors.fill: parent
                                spacing: 10

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8

                                    AetherIconLabel {
                                        icon: "\uf06e"
                                        text: filesWindow.quickLook
                                            ? String(filesWindow.quickLook.name || AetherI18n.t("files_quicklook"))
                                            : AetherI18n.t("files_quicklook")
                                        iconColor: filesWindow.safeAccent
                                        textColor: AetherBridge.onSurface
                                        fontSize: 13
                                        bold: true
                                        fillText: true
                                        Layout.fillWidth: true
                                    }

                                    AetherButton {
                                        implicitHeight: 28; horizontalPadding: 10; fontSize: 11; variant: "primary"
                                        icon: "\uf08e"; text: AetherI18n.t("files_open")
                                        onClicked: {
                                            if (filesWindow.quickLook && filesWindow.quickLook.path) {
                                                AetherBridge.requestOpenFileEntry(String(filesWindow.quickLook.path))
                                            }
                                        }
                                    }

                                    AetherButton {
                                        implicitWidth: 28; implicitHeight: 28; horizontalPadding: 4; variant: "ghost"
                                        icon: "\uf00d"
                                        onClicked: AetherBridge.clearFilesQuickLook()
                                    }
                                }

                                Text {
                                    visible: filesWindow.quickLook !== null
                                    text: filesWindow.quickLook
                                        ? (String(filesWindow.quickLook.mime_hint || "")
                                            + "  ·  " + filesWindow.formatSize(filesWindow.quickLook.size_bytes)
                                            + "  ·  " + String(filesWindow.quickLook.permissions_octal || ""))
                                        : ""
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 10
                                    font.features: ({ "tnum": 1 })
                                }

                                Image {
                                    visible: filesWindow.quickLook !== null && filesWindow.quickLook.kind === "image"
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    source: filesWindow.quickLook && filesWindow.quickLook.kind === "image"
                                        ? ("file://" + String(filesWindow.quickLook.thumbnail_path || filesWindow.quickLook.path))
                                        : ""
                                    fillMode: Image.PreserveAspectFit
                                    asynchronous: true
                                    smooth: !AetherBridge.isPixelArtTheme
                                    sourceSize: Qt.size(640, 480)
                                }

                                Controls.ScrollView {
                                    visible: filesWindow.quickLook !== null && filesWindow.quickLook.kind === "text"
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    clip: true

                                    Controls.TextArea {
                                        readOnly: true
                                        wrapMode: Text.NoWrap
                                        text: filesWindow.quickLook && filesWindow.quickLook.text_preview
                                            ? String(filesWindow.quickLook.text_preview)
                                            : ""
                                        color: AetherBridge.onSurface
                                        font.family: "monospace"
                                        font.pixelSize: 11
                                        background: Rectangle {
                                            radius: filesWindow.rowRadius
                                            color: AetherBridge.surfaceContainer
                                            border.width: 1
                                            border.color: AetherBridge.outline
                                        }
                                    }
                                }

                                Text {
                                    visible: filesWindow.quickLook !== null
                                        && (filesWindow.quickLook.kind === "binary" || filesWindow.quickLook.kind === "directory")
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                    text: AetherI18n.t("files_binary_preview")
                                    color: AetherBridge.onSurfaceMuted
                                    font.pixelSize: 12
                                }
                            }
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
                                const sel = filesWindow.selectedPaths.length
                                if (sel > 0) {
                                    return String(sel) + " " + AetherI18n.t("files_selected_label")
                                        + " · " + filesWindow.formatSize(filesWindow.selectedTotalBytes)
                                        + " · " + String(filesWindow.totalEntries) + " " + AetherI18n.t("files_items_label")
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
                onDismissed: filesShell.forceActiveFocus()
                onOpenSelected: filesWindow.activateEntry(filesWindow.primarySelectedEntry())
                onOpenWithRequested: {
                    const entry = filesWindow.primarySelectedEntry()
                    if (entry && entry.path) {
                        AetherBridge.requestFilesOpenWithList(String(entry.path))
                    }
                }
                onOpenWithAppChosen: function(desktopId) {
                    const entry = filesWindow.primarySelectedEntry()
                    if (entry && entry.path) {
                        AetherBridge.requestFilesOpenWithApp(String(entry.path), desktopId)
                    }
                }
                onQuickLookSelected: filesWindow.triggerQuickLookSelected()
                onCutSelected: AetherBridge.requestFilesClipboardSet(filesWindow.activeSelectionPaths(), true)
                onCopySelected: AetherBridge.requestFilesClipboardSet(filesWindow.activeSelectionPaths(), false)
                onPasteSelected: AetherBridge.requestFilesClipboardPaste(filesWindow.currentPath)
                onDuplicateSelected: AetherBridge.requestFilesDuplicate(filesWindow.activeSelectionPaths())
                onRenameSelected: filesWindow.beginRenameSelected()
                onCopyPathSelected: function(asUri) {
                    const entry = filesWindow.primarySelectedEntry()
                    if (entry && entry.path) {
                        AetherBridge.requestFilesCopyPath(String(entry.path), asUri)
                    }
                }
                onCompressSelected: {
                    const paths = filesWindow.activeSelectionPaths()
                    if (paths.length > 0) {
                        filesWindow.pendingArchivePaths = paths
                    }
                }
                onExtractSelected: {
                    const entry = filesWindow.primarySelectedEntry()
                    if (entry && entry.path) {
                        AetherBridge.requestFilesExtractArchive(String(entry.path), filesWindow.currentPath)
                    }
                }
                onPropertiesSelected: {
                    const entry = filesWindow.primarySelectedEntry()
                    if (entry && entry.path) {
                        AetherBridge.requestFilesGetProperties(String(entry.path))
                    }
                }
                onTrashSelected: filesWindow.requestTrashSelected()
                onDeletePermanentSelected: filesWindow.requestPermanentDeletePrompt()
                onNewFolderSelected: {
                    filesWindow.newFolderOpen = true
                    newFolderInput.text = ""
                    newFolderInput.forceActiveFocus()
                }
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
                    filesShell.forceActiveFocus()
                }
                onConfirmed: function(paths) {
                    filesWindow.pendingDeletePaths = []
                    AetherBridge.requestFilesDeletePermanent(paths)
                    filesWindow.clearSelection()
                    filesShell.forceActiveFocus()
                }
            }

            FilesArchiveDialog {
                id: archiveDialog
                targetPaths: filesWindow.pendingArchivePaths
                capabilities: AetherBridge.filesArchiveCaps
                safeAccent: filesWindow.safeAccent
                onCancelled: {
                    filesWindow.pendingArchivePaths = []
                    filesShell.forceActiveFocus()
                }
                onCreateRequested: function(sources, archiveName, format) {
                    filesWindow.pendingArchivePaths = []
                    AetherBridge.requestFilesCreateArchive(sources, filesWindow.currentPath, archiveName, format)
                    filesShell.forceActiveFocus()
                }
            }

            FilesPropertiesDialog {
                id: propsDialog
                properties: AetherBridge.filesProperties
                safeAccent: filesWindow.safeAccent
                onClosed: {
                    AetherBridge.clearFilesProperties()
                    filesShell.forceActiveFocus()
                }
                onApplyPermissions: function(path, modeOctal) {
                    AetherBridge.requestFilesSetPermissions(path, modeOctal)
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
        }
    }
}

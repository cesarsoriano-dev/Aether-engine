pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"

PanelWindow {
    id: filesWindow

    signal closeRequested()

    property bool showTrash: false
    property bool showHidden: false
    property string sortBy: "name"
    property bool descending: false
    property int selectedIndex: 0
    property bool newFolderOpen: false
    property string renamingPath: ""
    property string statusBanner: ""
    property string homePath: Quickshell.env("HOME") || ""

    readonly property var snapshot: AetherBridge.filesSnapshot
    readonly property string currentPath: snapshot && snapshot.current_path ? String(snapshot.current_path) : homePath
    readonly property string parentPath: snapshot && snapshot.parent_path ? String(snapshot.parent_path) : ""
    readonly property var entries: snapshot && Array.isArray(snapshot.entries) ? snapshot.entries : []
    readonly property int trashCount: snapshot ? Number(snapshot.trash_count || 0) : 0
    readonly property var trashEntries: Array.isArray(AetherBridge.filesTrashEntries) ? AetherBridge.filesTrashEntries : []
    readonly property var quickLook: AetherBridge.filesQuickLook
    readonly property int cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(12, AetherBridge.geometryRounding)
    readonly property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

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

    function navigate(pathStr) {
        filesWindow.showTrash = false
        filesWindow.newFolderOpen = false
        filesWindow.renamingPath = ""
        filesWindow.selectedIndex = 0
        filesWindow.statusBanner = ""
        AetherBridge.clearFilesQuickLook()
        AetherBridge.requestListFilesDir(pathStr, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending)
        AetherBridge.requestSetFilesWatch(pathStr)
    }

    function openTrashView() {
        filesWindow.showTrash = true
        filesWindow.newFolderOpen = false
        filesWindow.renamingPath = ""
        filesWindow.selectedIndex = 0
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
        if (!filesWindow.showTrash) {
            AetherBridge.requestListFilesDir(filesWindow.currentPath, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending)
        }
    }

    function toggleSortOrder() {
        filesWindow.descending = !filesWindow.descending
        if (!filesWindow.showTrash) {
            AetherBridge.requestListFilesDir(filesWindow.currentPath, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending)
        }
    }

    function triggerQuickLookSelected() {
        if (filesWindow.showTrash) {
            return
        }
        if (filesWindow.quickLook) {
            AetherBridge.clearFilesQuickLook()
            return
        }
        if (filesWindow.selectedIndex >= 0 && filesWindow.selectedIndex < filesWindow.entries.length) {
            const item = filesWindow.entries[filesWindow.selectedIndex]
            if (item && item.path) {
                AetherBridge.requestQuickLook(String(item.path))
            }
        }
    }

    function activateEntry(entry) {
        if (!entry) {
            return
        }
        if (entry.kind === "directory") {
            filesWindow.navigate(String(entry.path))
        } else {
            AetherBridge.requestOpenFileEntry(String(entry.path))
        }
    }

    function handleEscape() {
        if (filesWindow.quickLook) {
            AetherBridge.clearFilesQuickLook()
            return
        }
        if (filesWindow.newFolderOpen) {
            filesWindow.newFolderOpen = false
            return
        }
        if (filesWindow.renamingPath.length > 0) {
            filesWindow.renamingPath = ""
            return
        }
        filesWindow.closeRequested()
    }

    Connections {
        target: AetherBridge
        function onFilesActionRevisionChanged() {
            filesWindow.statusBanner = AetherBridge.filesActionError
        }
        function onFilesSnapshotChanged() {
            if (filesWindow.homePath.length === 0 && filesWindow.snapshot && filesWindow.snapshot.current_path) {
                filesWindow.homePath = String(filesWindow.snapshot.current_path)
            }
            if (!pathInput.activeFocus && filesWindow.currentPath.length > 0) {
                pathInput.text = filesWindow.currentPath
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
        AetherBridge.requestListFilesDir(filesWindow.homePath, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending)
        if (filesWindow.homePath.length > 0) {
            AetherBridge.requestSetFilesWatch(filesWindow.homePath)
        }
        AetherBridge.requestListTrash()
        filesShell.forceActiveFocus()
    }

    Component.onDestruction: {
        AetherBridge.clearFilesQuickLook()
        AetherBridge.requestSetFilesWatch("")
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0.02, 0.03, 0.06, 0.42)

        MouseArea {
            anchors.fill: parent
            onClicked: filesWindow.handleEscape()
        }
    }

    Item {
        id: filesShell
        width: Math.min(980, Math.max(640, filesWindow.width - 80))
        height: Math.min(620, Math.max(420, filesWindow.height - 96))
        anchors.centerIn: parent
        focus: true

        Keys.onEscapePressed: filesWindow.handleEscape()
        Keys.onSpacePressed: function(event) {
            if (!pathInput.activeFocus && !newFolderInput.activeFocus && !renameInput.activeFocus) {
                filesWindow.triggerQuickLookSelected()
                event.accepted = true
            }
        }
        Keys.onUpPressed: function(event) {
            if (!pathInput.activeFocus && !newFolderInput.activeFocus && !renameInput.activeFocus && filesWindow.selectedIndex > 0) {
                filesWindow.selectedIndex -= 1
                event.accepted = true
            }
        }
        Keys.onDownPressed: function(event) {
            const count = filesWindow.showTrash ? filesWindow.trashEntries.length : filesWindow.entries.length
            if (!pathInput.activeFocus && !newFolderInput.activeFocus && !renameInput.activeFocus && filesWindow.selectedIndex + 1 < count) {
                filesWindow.selectedIndex += 1
                event.accepted = true
            }
        }
        Keys.onReturnPressed: function(event) {
            if (!pathInput.activeFocus && !newFolderInput.activeFocus && !renameInput.activeFocus && !filesWindow.showTrash) {
                if (filesWindow.selectedIndex >= 0 && filesWindow.selectedIndex < filesWindow.entries.length) {
                    filesWindow.activateEntry(filesWindow.entries[filesWindow.selectedIndex])
                    event.accepted = true
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
        }

        AetherGlassCard {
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
                            iconColor: AetherBridge.primary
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
                            model: [
                                { icon: "\uf015", key: "files_home", suffix: "" },
                                { icon: "\uf108", key: "files_desktop", suffix: "/Desktop" },
                                { icon: "\uf019", key: "files_downloads", suffix: "/Downloads" },
                                { icon: "\uf15c", key: "files_documents", suffix: "/Documents" },
                                { icon: "\uf03e", key: "files_pictures", suffix: "/Pictures" },
                                { icon: "\uf121", key: "files_repo", suffix: "/aether-engine" }
                            ]

                            AetherButton {
                                id: placeBtn
                                required property var modelData
                                readonly property string targetDir: filesWindow.homePath + String(placeBtn.modelData.suffix)
                                Layout.fillWidth: true
                                implicitHeight: 30
                                fontSize: 11
                                variant: "ghost"
                                icon: String(placeBtn.modelData.icon)
                                text: placeBtn.modelData.key === "files_repo"
                                    ? "aether-engine"
                                    : AetherI18n.t(String(placeBtn.modelData.key))
                                active: !filesWindow.showTrash && filesWindow.currentPath === placeBtn.targetDir
                                onClicked: {
                                    if (filesWindow.homePath.length > 0) {
                                        filesWindow.navigate(placeBtn.targetDir)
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
                            implicitHeight: 30
                            fontSize: 11
                            variant: "ghost"
                            icon: "\uf1f8"
                            text: AetherI18n.t("files_trash") + (filesWindow.trashCount > 0 ? (" (" + filesWindow.trashCount + ")") : "")
                            active: filesWindow.showTrash
                            onClicked: filesWindow.openTrashView()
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
                        spacing: 6

                        AetherButton {
                            implicitWidth: 32
                            implicitHeight: 30
                            horizontalPadding: 6
                            variant: "ghost"
                            icon: "\uf062"
                            enabledState: !filesWindow.showTrash && filesWindow.parentPath.length > 0
                            onClicked: {
                                if (filesWindow.parentPath.length > 0) {
                                    filesWindow.navigate(filesWindow.parentPath)
                                }
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 30
                            radius: filesWindow.rowRadius
                            color: AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: pathInput.activeFocus ? AetherBridge.primary : AetherBridge.outline

                            Controls.TextField {
                                id: pathInput
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 8
                                text: filesWindow.showTrash ? AetherI18n.t("files_trash") : filesWindow.currentPath
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                background: null
                                readOnly: filesWindow.showTrash
                                onAccepted: {
                                    const clean = text.trim()
                                    if (clean.length > 0) {
                                        filesWindow.navigate(clean)
                                    }
                                    filesShell.forceActiveFocus()
                                }
                            }
                        }

                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitHeight: 30
                            horizontalPadding: 8
                            fontSize: 10
                            variant: "ghost"
                            icon: "\uf06e"
                            text: AetherI18n.t("files_hidden_toggle")
                            active: filesWindow.showHidden
                            onClicked: {
                                filesWindow.showHidden = !filesWindow.showHidden
                                AetherBridge.requestListFilesDir(filesWindow.currentPath, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending)
                            }
                        }

                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitHeight: 30
                            horizontalPadding: 8
                            fontSize: 10
                            variant: "ghost"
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
                            implicitWidth: 30
                            implicitHeight: 30
                            horizontalPadding: 6
                            fontSize: 10
                            variant: "ghost"
                            icon: filesWindow.descending ? "\uf063" : "\uf062"
                            onClicked: filesWindow.toggleSortOrder()
                        }

                        AetherButton {
                            visible: !filesWindow.showTrash
                            implicitWidth: 30
                            implicitHeight: 30
                            horizontalPadding: 6
                            variant: "ghost"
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
                            implicitHeight: 30
                            horizontalPadding: 10
                            fontSize: 10
                            variant: "danger"
                            icon: "\uf1f8"
                            text: AetherI18n.t("files_empty_trash")
                            onClicked: AetherBridge.requestEmptyTrash()
                        }

                        AetherButton {
                            implicitWidth: 30
                            implicitHeight: 30
                            horizontalPadding: 6
                            variant: "ghost"
                            icon: "\uf021"
                            onClicked: {
                                if (filesWindow.showTrash) {
                                    AetherBridge.requestListTrash()
                                } else {
                                    AetherBridge.requestListFilesDir(filesWindow.currentPath, filesWindow.showHidden, filesWindow.sortBy, filesWindow.descending)
                                }
                            }
                        }

                        AetherButton {
                            implicitWidth: 30
                            implicitHeight: 30
                            horizontalPadding: 6
                            variant: "ghost"
                            icon: "\uf00d"
                            onClicked: filesWindow.closeRequested()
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
                            implicitHeight: 30
                            fontSize: 11
                            variant: "primary"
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
                            implicitHeight: 30
                            fontSize: 11
                            variant: "ghost"
                            icon: "\uf00d"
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
                        color: Qt.rgba(0.94, 0.27, 0.27, 0.18)
                        border.width: 1
                        border.color: Qt.rgba(0.94, 0.27, 0.27, 0.55)

                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            text: filesWindow.statusBanner
                            color: "#fca5a5"
                            font.pixelSize: 11
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: filesWindow.rowRadius
                        color: AetherBridge.surfaceContainer
                        border.width: 1
                        border.color: AetherBridge.outline
                        clip: true

                        ListView {
                            id: filesList
                            visible: !filesWindow.showTrash && filesWindow.entries.length > 0
                            anchors.fill: parent
                            anchors.margins: 6
                            spacing: 4
                            model: filesWindow.entries
                            currentIndex: filesWindow.selectedIndex

                            delegate: Rectangle {
                                id: fileRow
                                required property var modelData
                                required property int index
                                width: filesList.width
                                height: 42
                                radius: filesWindow.rowRadius
                                color: fileRow.index === filesWindow.selectedIndex
                                    ? AetherBridge.primarySubtle
                                    : (rowMouse.containsMouse ? Qt.rgba(1, 1, 1, 0.05) : "transparent")
                                border.width: fileRow.index === filesWindow.selectedIndex ? 1 : 0
                                border.color: AetherBridge.primary

                                MouseArea {
                                    id: rowMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: {
                                        filesWindow.selectedIndex = fileRow.index
                                        filesShell.forceActiveFocus()
                                    }
                                    onDoubleClicked: filesWindow.activateEntry(fileRow.modelData)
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
                                        color: AetherBridge.primarySubtle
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
                                                ? AetherBridge.primary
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
                                        implicitWidth: 26
                                        implicitHeight: 24
                                        horizontalPadding: 4
                                        fontSize: 10
                                        variant: "ghost"
                                        icon: "\uf06e"
                                        onClicked: AetherBridge.requestQuickLook(String(fileRow.modelData.path))
                                    }

                                    AetherButton {
                                        implicitWidth: 26
                                        implicitHeight: 24
                                        horizontalPadding: 4
                                        fontSize: 10
                                        variant: "ghost"
                                        icon: "\uf304"
                                        onClicked: {
                                            filesWindow.renamingPath = String(fileRow.modelData.path)
                                            renameInput.text = String(fileRow.modelData.name || "")
                                            renameInput.forceActiveFocus()
                                        }
                                    }

                                    AetherButton {
                                        implicitWidth: 26
                                        implicitHeight: 24
                                        horizontalPadding: 4
                                        fontSize: 10
                                        variant: "danger"
                                        icon: "\uf1f8"
                                        onClicked: AetherBridge.requestTrashFileEntry(String(fileRow.modelData.path))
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
                                color: Qt.rgba(1, 1, 1, 0.03)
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
                                        implicitHeight: 26
                                        horizontalPadding: 8
                                        fontSize: 10
                                        variant: "ghost"
                                        icon: "\uf0e2"
                                        text: AetherI18n.t("files_restore")
                                        onClicked: AetherBridge.requestRestoreTrashEntry(String(trashRow.modelData.trash_id))
                                    }

                                    AetherButton {
                                        implicitWidth: 28
                                        implicitHeight: 26
                                        horizontalPadding: 4
                                        fontSize: 10
                                        variant: "danger"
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
                                        iconColor: AetherBridge.primary
                                        textColor: AetherBridge.onSurface
                                        fontSize: 13
                                        bold: true
                                        fillText: true
                                        Layout.fillWidth: true
                                    }

                                    AetherButton {
                                        implicitHeight: 28
                                        horizontalPadding: 10
                                        fontSize: 11
                                        variant: "primary"
                                        icon: "\uf08e"
                                        text: AetherI18n.t("files_open")
                                        onClicked: {
                                            if (filesWindow.quickLook && filesWindow.quickLook.path) {
                                                AetherBridge.requestOpenFileEntry(String(filesWindow.quickLook.path))
                                            }
                                        }
                                    }

                                    AetherButton {
                                        implicitWidth: 28
                                        implicitHeight: 28
                                        horizontalPadding: 4
                                        variant: "ghost"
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

                    Text {
                        visible: !filesWindow.showTrash && filesWindow.snapshot && Boolean(filesWindow.snapshot.truncated)
                        text: AetherI18n.t("files_truncated")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }
            }
        }
    }
}

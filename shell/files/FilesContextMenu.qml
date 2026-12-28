pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: menuLayer

    property bool open: false
    property bool onEntry: false
    property bool singleEntry: false
    property int selectedCount: 0
    property bool isArchiveEntry: false
    property bool showHiddenState: false
    property bool openWithVisible: false
    property bool copyAsExpanded: false
    property real anchorX: 0
    property real anchorY: 0
    property real menuX: 0
    property real menuY: 0
    property int focusedItemIndex: -1
    property var openWithApps: []
    property string openWithMime: ""
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(8, AetherBridge.effectiveRounding - 2)

    readonly property int edgeMargin: 8
    readonly property int cardPadding: 8
    readonly property int menuWidth: 232
    readonly property int rowHeight: 26
    readonly property real availableHeight: Math.max(120, menuLayer.height - menuLayer.edgeMargin * 2)
    readonly property real desiredHeight: menuCol.implicitHeight + menuLayer.cardPadding * 2
    readonly property real effectiveMenuHeight: Math.min(menuLayer.desiredHeight, menuLayer.availableHeight)
    readonly property bool canScrollUp: menuFlick.contentY > 2
    readonly property bool canScrollDown: (menuFlick.contentY + menuFlick.height) < (menuFlick.contentHeight - 2)

    signal dismissed()
    signal openSelected()
    signal openWithRequested()
    signal openWithAppChosen(string desktopId)
    signal quickLookSelected()
    signal cutSelected()
    signal copySelected()
    signal pasteSelected()
    signal duplicateSelected()
    signal renameSelected()
    signal batchRenameSelected()
    signal addToShelfSelected()
    signal simulateTransferSelected()
    signal findDuplicatesSelected()
    signal openTerminalSelected()
    signal copyTextRequested(string mode)
    signal compressSelected()
    signal extractSelected()
    signal propertiesSelected()
    signal trashSelected()
    signal deletePermanentSelected()
    signal newFileSelected()
    signal newFolderSelected()
    signal toggleHiddenSelected()
    signal refreshSelected()

    function repositionMenu() {
        const w = menuLayer.width
        const h = menuLayer.height
        const m = menuLayer.edgeMargin
        const mw = menuLayer.menuWidth
        const mh = menuLayer.effectiveMenuHeight

        const rawX = AetherBridge.isRtl ? (menuLayer.anchorX - mw) : menuLayer.anchorX
        let nextX = rawX
        if ((nextX + mw + m) > w) {
            nextX = AetherBridge.isRtl ? menuLayer.anchorX : (menuLayer.anchorX - mw)
        }
        menuLayer.menuX = Math.max(m, Math.min(nextX, Math.max(m, w - mw - m)))

        let nextY = menuLayer.anchorY
        if ((menuLayer.anchorY + mh + m) > h && (menuLayer.anchorY - mh) >= m) {
            nextY = menuLayer.anchorY - mh
        }
        menuLayer.menuY = Math.max(m, Math.min(nextY, Math.max(m, h - mh - m)))
    }

    function showAt(px, py, isEntry, isSingle, isArchive, count) {
        menuLayer.onEntry = Boolean(isEntry)
        menuLayer.singleEntry = Boolean(isSingle)
        menuLayer.selectedCount = Math.max(0, Math.round(Number(count || (isSingle ? 1 : 0))))
        menuLayer.isArchiveEntry = Boolean(isArchive)
        menuLayer.openWithVisible = false
        menuLayer.copyAsExpanded = false
        menuLayer.focusedItemIndex = -1
        menuLayer.anchorX = px
        menuLayer.anchorY = py
        menuFlick.contentY = 0
        menuLayer.open = true
        menuLayer.repositionMenu()
        menuLayer.forceActiveFocus()
    }

    function hideMenu() {
        menuLayer.open = false
        menuLayer.openWithVisible = false
        menuLayer.copyAsExpanded = false
        menuLayer.focusedItemIndex = -1
        menuLayer.dismissed()
    }

    function clampFlickY(nextY) {
        const maxY = Math.max(0, menuFlick.contentHeight - menuFlick.height)
        return Math.max(0, Math.min(maxY, nextY))
    }

    function handleMenuWheel(wheelEvent) {
        let deltaY = 0
        if (wheelEvent.pixelDelta && wheelEvent.pixelDelta.y !== 0) {
            deltaY = -wheelEvent.pixelDelta.y
        } else if (wheelEvent.angleDelta && wheelEvent.angleDelta.y !== 0) {
            deltaY = -(wheelEvent.angleDelta.y / 120.0) * 78.0
        }
        if (deltaY !== 0 && menuFlick.contentHeight > menuFlick.height) {
            menuFlick.contentY = menuLayer.clampFlickY(menuFlick.contentY + deltaY)
        }
        wheelEvent.accepted = true
    }

    function actionItemsList() {
        const out = []
        const kids = menuCol.children
        for (let i = 0; i < kids.length; i++) {
            const it = kids[i]
            if (it && it.visible && typeof it.clicked === "function") {
                out.push(it)
            }
        }
        return out
    }

    function ensureFocusedVisible() {
        const items = menuLayer.actionItemsList()
        if (menuLayer.focusedItemIndex < 0 || menuLayer.focusedItemIndex >= items.length) {
            return
        }
        const it = items[menuLayer.focusedItemIndex]
        const top = it.y
        const bot = it.y + it.height
        if (top < menuFlick.contentY) {
            menuFlick.contentY = menuLayer.clampFlickY(top)
        } else if (bot > (menuFlick.contentY + menuFlick.height)) {
            menuFlick.contentY = menuLayer.clampFlickY(bot - menuFlick.height)
        }
    }

    function moveFocus(delta) {
        const items = menuLayer.actionItemsList()
        if (items.length === 0) {
            menuLayer.focusedItemIndex = -1
            return
        }
        if (menuLayer.focusedItemIndex < 0) {
            menuLayer.focusedItemIndex = delta >= 0 ? 0 : (items.length - 1)
        } else {
            menuLayer.focusedItemIndex = (menuLayer.focusedItemIndex + delta + items.length) % items.length
        }
        menuLayer.ensureFocusedVisible()
    }

    function triggerFocused() {
        const items = menuLayer.actionItemsList()
        if (menuLayer.focusedItemIndex >= 0 && menuLayer.focusedItemIndex < items.length) {
            items[menuLayer.focusedItemIndex].clicked()
        }
    }

    function isItemFocused(itemRef) {
        const items = menuLayer.actionItemsList()
        return menuLayer.focusedItemIndex >= 0
            && menuLayer.focusedItemIndex < items.length
            && items[menuLayer.focusedItemIndex] === itemRef
    }

    onWidthChanged: if (menuLayer.open) menuLayer.repositionMenu()
    onHeightChanged: if (menuLayer.open) menuLayer.repositionMenu()
    onEffectiveMenuHeightChanged: if (menuLayer.open) menuLayer.repositionMenu()
    onOpenWithVisibleChanged: {
        menuFlick.contentY = 0
        menuLayer.focusedItemIndex = -1
        if (menuLayer.open) menuLayer.repositionMenu()
    }
    onCopyAsExpandedChanged: {
        menuLayer.focusedItemIndex = -1
        if (menuLayer.open) menuLayer.repositionMenu()
    }

    visible: menuLayer.open
    anchors.fill: parent
    z: 40
    focus: menuLayer.open
    Keys.onEscapePressed: {
        if (menuLayer.openWithVisible) {
            menuLayer.openWithVisible = false
        } else if (menuLayer.copyAsExpanded) {
            menuLayer.copyAsExpanded = false
        } else {
            menuLayer.hideMenu()
        }
    }
    Keys.onUpPressed: menuLayer.moveFocus(-1)
    Keys.onDownPressed: menuLayer.moveFocus(1)
    Keys.onReturnPressed: menuLayer.triggerFocused()
    Keys.onEnterPressed: menuLayer.triggerFocused()

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onClicked: menuLayer.hideMenu()
        onWheel: function(wheel) { wheel.accepted = true }
    }

    AetherGlassCard {
        id: menuCard
        x: menuLayer.menuX
        y: menuLayer.menuY
        width: menuLayer.menuWidth
        height: menuLayer.effectiveMenuHeight
        implicitHeight: menuLayer.effectiveMenuHeight
        cardRadius: menuLayer.cardRadius
        padding: menuLayer.cardPadding
        popoverSurface: true
        showGlow: true

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
            onWheel: function(wheel) { menuLayer.handleMenuWheel(wheel) }
        }

        Flickable {
            id: menuFlick
            anchors.fill: parent
            contentWidth: width
            contentHeight: menuCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick
            interactive: menuFlick.contentHeight > menuFlick.height

            Controls.ScrollBar.vertical: Controls.ScrollBar {
                policy: Controls.ScrollBar.AsNeeded
                width: 6
                contentItem: Rectangle {
                    implicitWidth: 4
                    radius: 2
                    color: Qt.rgba(AetherBridge.onSurfaceMuted.r, AetherBridge.onSurfaceMuted.g, AetherBridge.onSurfaceMuted.b, 0.55)
                }
                background: Item {}
            }

            ColumnLayout {
                id: menuCol
                width: menuFlick.width
                spacing: 2

                AetherButton {
                    id: btnOpen
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnOpen)
                    icon: "\uf08e"; text: AetherI18n.t("files_open")
                    onClicked: { menuLayer.hideMenu(); menuLayer.openSelected() }
                }
                AetherButton {
                    id: btnOpenWith
                    visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnOpenWith)
                    icon: "\uf0ad"; text: AetherI18n.t("files_open_with")
                    onClicked: {
                        menuLayer.openWithVisible = true
                        menuLayer.openWithRequested()
                    }
                }
                AetherButton {
                    id: btnQuickLook
                    visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnQuickLook)
                    icon: "\uf06e"; text: AetherI18n.t("files_quicklook")
                    onClicked: { menuLayer.hideMenu(); menuLayer.quickLookSelected() }
                }

                Rectangle {
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline
                }

                AetherButton {
                    id: btnCut
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnCut)
                    icon: "\uf0c4"; text: AetherI18n.t("files_cut")
                    onClicked: { menuLayer.hideMenu(); menuLayer.cutSelected() }
                }
                AetherButton {
                    id: btnCopy
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnCopy)
                    icon: "\uf0c5"; text: AetherI18n.t("files_copy")
                    onClicked: { menuLayer.hideMenu(); menuLayer.copySelected() }
                }
                AetherButton {
                    id: btnDup
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnDup)
                    icon: "\uf24d"; text: AetherI18n.t("files_duplicate")
                    onClicked: { menuLayer.hideMenu(); menuLayer.duplicateSelected() }
                }
                AetherButton {
                    id: btnRename
                    visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnRename)
                    icon: "\uf304"; text: AetherI18n.t("files_rename")
                    onClicked: { menuLayer.hideMenu(); menuLayer.renameSelected() }
                }
                AetherButton {
                    id: btnBatchRename
                    visible: menuLayer.onEntry && menuLayer.selectedCount >= 2 && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnBatchRename)
                    icon: "\uf304"; text: AetherI18n.t("files_batch_rename")
                    onClicked: { menuLayer.hideMenu(); menuLayer.batchRenameSelected() }
                }
                AetherButton {
                    id: btnShelf
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnShelf)
                    icon: "\uf291"; text: AetherI18n.t("files_shelf_add")
                    onClicked: { menuLayer.hideMenu(); menuLayer.addToShelfSelected() }
                }
                AetherButton {
                    id: btnDryRun
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnDryRun)
                    icon: "\uf0e7"; text: AetherI18n.t("files_dryrun_menu")
                    onClicked: { menuLayer.hideMenu(); menuLayer.simulateTransferSelected() }
                }
                AetherButton {
                    id: btnDupFind
                    visible: !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnDupFind)
                    icon: "\uf24d"; text: AetherI18n.t("files_dup_menu")
                    onClicked: { menuLayer.hideMenu(); menuLayer.findDuplicatesSelected() }
                }
                AetherButton {
                    id: btnTerm
                    visible: !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnTerm)
                    icon: "\uf120"; text: AetherI18n.t("files_open_terminal")
                    onClicked: { menuLayer.hideMenu(); menuLayer.openTerminalSelected() }
                }
                AetherButton {
                    id: btnCopyAs
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.copyAsExpanded || menuLayer.isItemFocused(btnCopyAs)
                    icon: "\uf0c1"
                    text: AetherI18n.t("files_copy_as") + (menuLayer.copyAsExpanded ? " ▾" : " ▸")
                    onClicked: menuLayer.copyAsExpanded = !menuLayer.copyAsExpanded
                }
                AetherButton {
                    id: btnCopyPath
                    visible: menuLayer.onEntry && menuLayer.copyAsExpanded && !menuLayer.openWithVisible
                    Layout.fillWidth: true; Layout.leftMargin: 12; implicitHeight: 24; fontSize: 10; variant: "ghost"
                    active: menuLayer.isItemFocused(btnCopyPath)
                    icon: "\uf0c1"
                    text: menuLayer.singleEntry ? AetherI18n.t("files_copy_path") : AetherI18n.t("files_batch_copy_path")
                    onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("absolute") }
                }
                AetherButton {
                    id: btnCopyName
                    visible: menuLayer.onEntry && menuLayer.copyAsExpanded && !menuLayer.openWithVisible
                    Layout.fillWidth: true; Layout.leftMargin: 12; implicitHeight: 24; fontSize: 10; variant: "ghost"
                    active: menuLayer.isItemFocused(btnCopyName)
                    icon: "\uf15b"
                    text: menuLayer.singleEntry ? AetherI18n.t("files_copy_name") : AetherI18n.t("files_batch_copy_name")
                    onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("name") }
                }
                AetherButton {
                    id: btnCopyRel
                    visible: menuLayer.onEntry && menuLayer.copyAsExpanded && !menuLayer.openWithVisible
                    Layout.fillWidth: true; Layout.leftMargin: 12; implicitHeight: 24; fontSize: 10; variant: "ghost"
                    active: menuLayer.isItemFocused(btnCopyRel)
                    icon: "\uf2d2"
                    text: menuLayer.singleEntry ? AetherI18n.t("files_copy_relative") : AetherI18n.t("files_batch_copy_relative")
                    onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("relative") }
                }
                AetherButton {
                    id: btnCopyUri
                    visible: menuLayer.onEntry && menuLayer.copyAsExpanded && !menuLayer.openWithVisible
                    Layout.fillWidth: true; Layout.leftMargin: 12; implicitHeight: 24; fontSize: 10; variant: "ghost"
                    active: menuLayer.isItemFocused(btnCopyUri)
                    icon: "\uf0ac"
                    text: menuLayer.singleEntry ? AetherI18n.t("files_copy_uri") : AetherI18n.t("files_batch_copy_uri")
                    onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("uri") }
                }
                AetherButton {
                    id: btnCompress
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnCompress)
                    icon: "\uf1c6"; text: AetherI18n.t("files_compress")
                    onClicked: { menuLayer.hideMenu(); menuLayer.compressSelected() }
                }
                AetherButton {
                    id: btnExtract
                    visible: menuLayer.onEntry && menuLayer.singleEntry && menuLayer.isArchiveEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnExtract)
                    icon: "\uf56e"; text: AetherI18n.t("files_extract_here")
                    onClicked: { menuLayer.hideMenu(); menuLayer.extractSelected() }
                }
                AetherButton {
                    id: btnProps
                    visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnProps)
                    icon: "\uf05a"; text: AetherI18n.t("files_properties")
                    onClicked: { menuLayer.hideMenu(); menuLayer.propertiesSelected() }
                }

                Rectangle {
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline
                }

                AetherButton {
                    id: btnTrash
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnTrash)
                    icon: "\uf1f8"; text: AetherI18n.t("files_move_trash")
                    onClicked: { menuLayer.hideMenu(); menuLayer.trashSelected() }
                }
                AetherButton {
                    id: btnDeletePerm
                    visible: menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "danger"
                    active: menuLayer.isItemFocused(btnDeletePerm)
                    icon: "\uf12d"; text: AetherI18n.t("files_delete_perm")
                    onClicked: { menuLayer.hideMenu(); menuLayer.deletePermanentSelected() }
                }

                AetherButton {
                    id: btnPaste
                    visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnPaste)
                    icon: "\uf0ea"; text: AetherI18n.t("files_paste")
                    onClicked: { menuLayer.hideMenu(); menuLayer.pasteSelected() }
                }
                AetherButton {
                    id: btnNewFile
                    visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnNewFile)
                    icon: "\uf15b"; text: AetherI18n.t("files_new_file")
                    onClicked: { menuLayer.hideMenu(); menuLayer.newFileSelected() }
                }
                AetherButton {
                    id: btnNewFolder
                    visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnNewFolder)
                    icon: "\uf65e"; text: AetherI18n.t("files_new_folder")
                    onClicked: { menuLayer.hideMenu(); menuLayer.newFolderSelected() }
                }
                AetherButton {
                    id: btnToggleHidden
                    visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.showHiddenState || menuLayer.isItemFocused(btnToggleHidden)
                    icon: "\uf06e"; text: AetherI18n.t("files_hidden_toggle")
                    onClicked: { menuLayer.hideMenu(); menuLayer.toggleHiddenSelected() }
                }
                AetherButton {
                    id: btnRefresh
                    visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                    Layout.fillWidth: true; implicitHeight: menuLayer.rowHeight; fontSize: 11; variant: "ghost"
                    active: menuLayer.isItemFocused(btnRefresh)
                    icon: "\uf021"; text: AetherI18n.t("files_refresh")
                    onClicked: { menuLayer.hideMenu(); menuLayer.refreshSelected() }
                }

                RowLayout {
                    visible: menuLayer.openWithVisible
                    Layout.fillWidth: true
                    spacing: 4

                    AetherButton {
                        implicitWidth: 26; implicitHeight: 24; horizontalPadding: 4; fontSize: 10; variant: "ghost"
                        icon: "\uf060"
                        onClicked: menuLayer.openWithVisible = false
                    }
                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: menuLayer.openWithMime.length > 0 ? menuLayer.openWithMime : AetherI18n.t("files_open_with")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                    }
                }

                Text {
                    visible: menuLayer.openWithVisible && menuLayer.openWithApps.length === 0
                    Layout.fillWidth: true
                    text: AetherI18n.t("files_open_with_empty")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    horizontalAlignment: Text.AlignHCenter
                    topPadding: 6
                    bottomPadding: 6
                }

                Repeater {
                    model: menuLayer.openWithVisible ? menuLayer.openWithApps : []

                    AetherButton {
                        id: appChoice
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: menuLayer.rowHeight
                        fontSize: 11
                        variant: appChoice.modelData.is_default ? "primary" : "ghost"
                        icon: "\uf2d0"
                        text: String(appChoice.modelData.name || appChoice.modelData.desktop_id || "")
                        onClicked: {
                            const did = String(appChoice.modelData.desktop_id || "")
                            menuLayer.hideMenu()
                            menuLayer.openWithAppChosen(did)
                        }
                    }
                }
            }
        }

        WheelHandler {
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            blocking: true
            onWheel: function(event) {
                menuLayer.handleMenuWheel(event)
            }
        }

        Rectangle {
            visible: menuLayer.canScrollUp
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            height: 16
            enabled: false
            color: Qt.rgba(AetherBridge.surfaceContainerColor.r, AetherBridge.surfaceContainerColor.g, AetherBridge.surfaceContainerColor.b, 0.88)
            Text {
                anchors.centerIn: parent
                text: "\uf077"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 8
            }
        }

        Rectangle {
            visible: menuLayer.canScrollDown
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            height: 16
            enabled: false
            color: Qt.rgba(AetherBridge.surfaceContainerColor.r, AetherBridge.surfaceContainerColor.g, AetherBridge.surfaceContainerColor.b, 0.88)
            Text {
                anchors.centerIn: parent
                text: "\uf078"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 8
            }
        }
    }
}

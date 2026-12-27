pragma ComponentBehavior: Bound

import QtQuick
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
    property real menuX: 0
    property real menuY: 0
    property var openWithApps: []
    property string openWithMime: ""
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(8, AetherBridge.effectiveRounding - 2)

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

    function showAt(px, py, isEntry, isSingle, isArchive, count) {
        menuLayer.onEntry = Boolean(isEntry)
        menuLayer.singleEntry = Boolean(isSingle)
        menuLayer.selectedCount = Math.max(0, Math.round(Number(count || (isSingle ? 1 : 0))))
        menuLayer.isArchiveEntry = Boolean(isArchive)
        menuLayer.openWithVisible = false
        const maxW = Math.max(0, menuLayer.width - menuCard.width - 12)
        const maxH = Math.max(0, menuLayer.height - Math.max(220, menuCard.implicitHeight) - 12)
        menuLayer.menuX = Math.max(8, Math.min(px, maxW))
        menuLayer.menuY = Math.max(8, Math.min(py, maxH))
        menuLayer.open = true
        menuLayer.forceActiveFocus()
    }

    function hideMenu() {
        menuLayer.open = false
        menuLayer.openWithVisible = false
        menuLayer.dismissed()
    }

    visible: menuLayer.open
    anchors.fill: parent
    z: 40
    focus: menuLayer.open
    Keys.onEscapePressed: menuLayer.hideMenu()

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onClicked: menuLayer.hideMenu()
    }

    AetherGlassCard {
        id: menuCard
        x: menuLayer.menuX
        y: menuLayer.menuY
        width: 224
        implicitHeight: menuCol.implicitHeight + 16
        cardRadius: menuLayer.cardRadius
        padding: 8
        popoverSurface: true
        showGlow: true

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
        }

        ColumnLayout {
            id: menuCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 2

            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf08e"; text: AetherI18n.t("files_open")
                onClicked: { menuLayer.hideMenu(); menuLayer.openSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf0ad"; text: AetherI18n.t("files_open_with")
                onClicked: {
                    menuLayer.openWithVisible = true
                    menuLayer.openWithRequested()
                }
            }
            AetherButton {
                visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf06e"; text: AetherI18n.t("files_quicklook")
                onClicked: { menuLayer.hideMenu(); menuLayer.quickLookSelected() }
            }

            Rectangle {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline
            }

            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf0c4"; text: AetherI18n.t("files_cut")
                onClicked: { menuLayer.hideMenu(); menuLayer.cutSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf0c5"; text: AetherI18n.t("files_copy")
                onClicked: { menuLayer.hideMenu(); menuLayer.copySelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf24d"; text: AetherI18n.t("files_duplicate")
                onClicked: { menuLayer.hideMenu(); menuLayer.duplicateSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf304"; text: AetherI18n.t("files_rename")
                onClicked: { menuLayer.hideMenu(); menuLayer.renameSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && menuLayer.selectedCount >= 2 && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf304"; text: AetherI18n.t("files_batch_rename")
                onClicked: { menuLayer.hideMenu(); menuLayer.batchRenameSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf291"; text: AetherI18n.t("files_shelf_add")
                onClicked: { menuLayer.hideMenu(); menuLayer.addToShelfSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf0e7"; text: AetherI18n.t("files_dryrun_menu")
                onClicked: { menuLayer.hideMenu(); menuLayer.simulateTransferSelected() }
            }
            AetherButton {
                visible: !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf24d"; text: AetherI18n.t("files_dup_menu")
                onClicked: { menuLayer.hideMenu(); menuLayer.findDuplicatesSelected() }
            }
            AetherButton {
                visible: !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf120"; text: AetherI18n.t("files_open_terminal")
                onClicked: { menuLayer.hideMenu(); menuLayer.openTerminalSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf0c1"
                text: menuLayer.singleEntry ? AetherI18n.t("files_copy_path") : AetherI18n.t("files_batch_copy_path")
                onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("absolute") }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf15b"
                text: menuLayer.singleEntry ? AetherI18n.t("files_copy_name") : AetherI18n.t("files_batch_copy_name")
                onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("name") }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf2d2"
                text: menuLayer.singleEntry ? AetherI18n.t("files_copy_relative") : AetherI18n.t("files_batch_copy_relative")
                onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("relative") }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf0ac"
                text: menuLayer.singleEntry ? AetherI18n.t("files_copy_uri") : AetherI18n.t("files_batch_copy_uri")
                onClicked: { menuLayer.hideMenu(); menuLayer.copyTextRequested("uri") }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf1c6"; text: AetherI18n.t("files_compress")
                onClicked: { menuLayer.hideMenu(); menuLayer.compressSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && menuLayer.singleEntry && menuLayer.isArchiveEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf56e"; text: AetherI18n.t("files_extract_here")
                onClicked: { menuLayer.hideMenu(); menuLayer.extractSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && menuLayer.singleEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf05a"; text: AetherI18n.t("files_properties")
                onClicked: { menuLayer.hideMenu(); menuLayer.propertiesSelected() }
            }

            Rectangle {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 1; color: AetherBridge.outline
            }

            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf1f8"; text: AetherI18n.t("files_move_trash")
                onClicked: { menuLayer.hideMenu(); menuLayer.trashSelected() }
            }
            AetherButton {
                visible: menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "danger"
                icon: "\uf12d"; text: AetherI18n.t("files_delete_perm")
                onClicked: { menuLayer.hideMenu(); menuLayer.deletePermanentSelected() }
            }

            AetherButton {
                visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf0ea"; text: AetherI18n.t("files_paste")
                onClicked: { menuLayer.hideMenu(); menuLayer.pasteSelected() }
            }
            AetherButton {
                visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf15b"; text: AetherI18n.t("files_new_file")
                onClicked: { menuLayer.hideMenu(); menuLayer.newFileSelected() }
            }
            AetherButton {
                visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf65e"; text: AetherI18n.t("files_new_folder")
                onClicked: { menuLayer.hideMenu(); menuLayer.newFolderSelected() }
            }
            AetherButton {
                visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
                icon: "\uf06e"; text: AetherI18n.t("files_hidden_toggle")
                active: menuLayer.showHiddenState
                onClicked: { menuLayer.hideMenu(); menuLayer.toggleHiddenSelected() }
            }
            AetherButton {
                visible: !menuLayer.onEntry && !menuLayer.openWithVisible
                Layout.fillWidth: true; implicitHeight: 28; fontSize: 11; variant: "ghost"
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
                    implicitHeight: 28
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
}

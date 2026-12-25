pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import "bridge"
import "components"

PanelWindow {
    id: storeWindow

    signal closeRequested()

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    color: Qt.rgba(0, 0, 0, 0)
    WlrLayershell.namespace: "aether-store"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    exclusionMode: ExclusionMode.Ignore

    property string searchQuery: ""
    property string filterInstalled: "all"
    property string filterMode: "all"
    property string filterSource: "all"
    property int currentPage: 0
    property string confirmDeleteId: ""

    readonly property int cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(12, AetherBridge.geometryRounding)
    readonly property int innerRadius: AetherBridge.isPixelArtTheme
        ? 3
        : Math.max(8, Math.round(storeWindow.cardRadius * 0.65))
    readonly property int pageSize: 24
    readonly property int totalPages: Math.max(1, Math.ceil(Math.max(1, AetherBridge.storeTotalMatching) / storeWindow.pageSize))

    function formatSize(bytesVal) {
        const b = Number(bytesVal || 0)
        if (b <= 0) return ""
        if (b >= 1024 * 1024 * 1024) return (b / (1024 * 1024 * 1024)).toFixed(2) + " GiB"
        if (b >= 1024 * 1024) return (b / (1024 * 1024)).toFixed(1) + " MiB"
        if (b >= 1024) return Math.round(b / 1024) + " KiB"
        return b + " B"
    }

    function refreshCatalog(pageIdx) {
        const targetPage = Math.max(0, pageIdx)
        storeWindow.currentPage = targetPage
        AetherBridge.requestGetStoreCatalog(
            targetPage,
            storeWindow.pageSize,
            storeWindow.filterMode,
            storeWindow.filterInstalled,
            storeWindow.filterSource,
            storeWindow.searchQuery
        )
    }

    function handleEscape() {
        if (storeWindow.confirmDeleteId.length > 0) {
            storeWindow.confirmDeleteId = ""
            return
        }
        if (storeWindow.searchQuery.length > 0) {
            storeWindow.searchQuery = ""
            searchInput.text = ""
            storeWindow.refreshCatalog(0)
            return
        }
        storeWindow.closeRequested()
    }

    Component.onCompleted: {
        storeWindow.refreshCatalog(0)
        searchInput.forceActiveFocus()
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.56)

        MouseArea {
            anchors.fill: parent
            onClicked: storeWindow.closeRequested()
        }
    }

    Rectangle {
        id: panelFrame
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.centerIn: parent
        width: Math.min(1120, Math.max(680, storeWindow.width - 72))
        height: Math.min(760, Math.max(480, storeWindow.height - 72))
        radius: storeWindow.cardRadius
        color: AetherBridge.surfaceColor
        border.width: 1
        border.color: AetherBridge.outline
        clip: true

        MouseArea {
            anchors.fill: parent
        }

        Keys.onEscapePressed: storeWindow.handleEscape()

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 18
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Rectangle {
                    implicitWidth: 36
                    implicitHeight: 36
                    radius: storeWindow.innerRadius
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.safeAccent

                    Text {
                        anchors.centerIn: parent
                        text: "\uf53f"
                        color: AetherBridge.safeAccent
                        font.pixelSize: 15
                    }
                }

                ColumnLayout {
                    spacing: 2

                    Text {
                        text: AetherI18n.t("store_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 17
                        font.weight: Font.Bold
                        elide: Text.ElideRight
                    }

                    Text {
                        text: "\u2066" + AetherBridge.storeInstalledCount + " / " + AetherBridge.storeTotalCatalog + "\u2069 " + AetherI18n.t("store_installed_suffix")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.features: ({ "tnum": 1 })
                    }
                }

                Item {
                    Layout.fillWidth: true
                }

                Rectangle {
                    implicitWidth: 32
                    implicitHeight: 32
                    radius: storeWindow.innerRadius
                    color: closeMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: closeMouse.containsMouse ? AetherBridge.safeAccent : AetherBridge.outline

                    Text {
                        anchors.centerIn: parent
                        text: "\uf00d"
                        color: closeMouse.containsMouse ? AetherBridge.safeAccent : AetherBridge.onSurface
                        font.pixelSize: 13
                    }

                    MouseArea {
                        id: closeMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: storeWindow.closeRequested()
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 200
                    implicitHeight: 34
                    radius: storeWindow.innerRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: searchInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 6

                        Text {
                            text: "\uf002"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                        }

                        Controls.TextField {
                            id: searchInput
                            Layout.fillWidth: true
                            background: Item {}
                            color: AetherBridge.onSurface
                            placeholderText: AetherI18n.t("store_search_placeholder")
                            placeholderTextColor: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12
                            selectByMouse: true
                            onTextEdited: {
                                storeWindow.searchQuery = text
                                storeWindow.confirmDeleteId = ""
                                storeWindow.refreshCatalog(0)
                            }
                            Keys.onEscapePressed: storeWindow.handleEscape()
                        }

                        Text {
                            visible: searchInput.text.length > 0
                            text: "\uf057"
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 12

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    searchInput.text = ""
                                    storeWindow.searchQuery = ""
                                    storeWindow.refreshCatalog(0)
                                }
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.alignment: Qt.AlignVCenter
                    spacing: 5

                    Repeater {
                        model: [
                            { group: "installed", val: "all", key: "store_filter_all" },
                            { group: "installed", val: "installed", key: "store_filter_installed" },
                            { group: "installed", val: "available", key: "store_filter_available" },
                            { group: "mode", val: "dark", key: "store_filter_dark" },
                            { group: "mode", val: "light", key: "store_filter_light" },
                            { group: "source", val: "official", key: "store_filter_official" },
                            { group: "source", val: "community", key: "store_filter_community" }
                        ]

                        Rectangle {
                            id: chipRoot
                            required property var modelData
                            readonly property bool isActive: {
                                if (chipRoot.modelData.group === "installed") return storeWindow.filterInstalled === chipRoot.modelData.val
                                if (chipRoot.modelData.group === "mode") return storeWindow.filterMode === chipRoot.modelData.val
                                return storeWindow.filterSource === chipRoot.modelData.val
                            }
                            implicitWidth: chipText.implicitWidth + 16
                            implicitHeight: 28
                            radius: storeWindow.innerRadius
                            color: chipRoot.isActive ? AetherBridge.safeAccent : AetherBridge.surfaceContainer
                            border.width: 1
                            border.color: chipRoot.isActive ? AetherBridge.safeAccent : AetherBridge.outline

                            Text {
                                id: chipText
                                anchors.centerIn: parent
                                text: AetherI18n.t(chipRoot.modelData.key)
                                color: chipRoot.isActive ? AetherBridge.safeAccentText : AetherBridge.onSurface
                                font.pixelSize: 11
                                font.weight: chipRoot.isActive ? Font.DemiBold : Font.Normal
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    const g = chipRoot.modelData.group
                                    const v = chipRoot.modelData.val
                                    if (g === "installed") {
                                        storeWindow.filterInstalled = v
                                        if (v === "all") {
                                            storeWindow.filterMode = "all"
                                            storeWindow.filterSource = "all"
                                        }
                                    } else if (g === "mode") {
                                        storeWindow.filterMode = (storeWindow.filterMode === v) ? "all" : v
                                    } else {
                                        storeWindow.filterSource = (storeWindow.filterSource === v) ? "all" : v
                                    }
                                    storeWindow.confirmDeleteId = ""
                                    storeWindow.refreshCatalog(0)
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                visible: AetherBridge.storeMessage.length > 0
                Layout.fillWidth: true
                implicitHeight: 32
                radius: storeWindow.innerRadius
                color: AetherBridge.storeMessageIsError ? AetherBridge.surfaceContainer : AetherBridge.primarySubtle
                border.width: 1
                border.color: AetherBridge.storeMessageIsError ? AetherBridge.dangerColor : AetherBridge.safeAccent

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: AetherBridge.storeMessage
                        color: AetherBridge.storeMessageIsError ? AetherBridge.dangerColor : AetherBridge.safeAccent
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }

                    Text {
                        text: "\uf00d"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: AetherBridge.clearStoreMessage()
                        }
                    }
                }
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                GridView {
                    id: catalogGrid
                    anchors.fill: parent
                    visible: AetherBridge.storeCatalog.length > 0
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    readonly property int cols: Math.max(2, Math.floor(width / 252))
                    cellWidth: Math.floor(width / cols)
                    cellHeight: 226
                    model: AetherBridge.storeCatalog

                    Controls.ScrollBar.vertical: Controls.ScrollBar {
                        policy: Controls.ScrollBar.AsNeeded
                    }

                    delegate: Item {
                        id: cardCell
                        required property var modelData
                        width: catalogGrid.cellWidth
                        height: catalogGrid.cellHeight

                        readonly property bool isActiveTheme: String(cardCell.modelData.id) === String(AetherBridge.activeTheme)
                        readonly property bool isInstalled: Boolean(cardCell.modelData.installed)
                        readonly property bool confirmingDelete: storeWindow.confirmDeleteId === String(cardCell.modelData.id)
                        readonly property string thumbPath: cardCell.modelData.thumbnail_path ? String(cardCell.modelData.thumbnail_path) : ""
                        readonly property string sizeText: storeWindow.formatSize(cardCell.isInstalled ? cardCell.modelData.installed_bytes : cardCell.modelData.bundle_bytes)

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: 6
                            radius: storeWindow.innerRadius + 2
                            color: AetherBridge.surfaceContainer
                            border.width: cardCell.isActiveTheme ? 2 : 1
                            border.color: cardCell.isActiveTheme ? AetherBridge.safeAccent : AetherBridge.outline

                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 9
                                spacing: 7

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 112
                                    radius: storeWindow.innerRadius
                                    color: AetherBridge.surfaceColor
                                    clip: true

                                    Rectangle {
                                        anchors.fill: parent
                                        visible: previewImg.status !== Image.Ready
                                        gradient: Gradient {
                                            orientation: Gradient.Horizontal
                                            GradientStop { position: 0.0; color: cardCell.modelData.primary_color || AetherBridge.surfaceContainer }
                                            GradientStop { position: 0.55; color: cardCell.modelData.secondary_color || AetherBridge.surfaceColor }
                                            GradientStop { position: 1.0; color: cardCell.modelData.tertiary_color || AetherBridge.outline }
                                        }
                                    }

                                    Image {
                                        id: previewImg
                                        anchors.fill: parent
                                        visible: cardCell.thumbPath.length > 0 && status === Image.Ready
                                        source: cardCell.thumbPath.length > 0 ? ("file://" + cardCell.thumbPath) : ""
                                        sourceSize: Qt.size(280, 160)
                                        fillMode: Image.PreserveAspectCrop
                                        asynchronous: true
                                        cache: true
                                        smooth: !AetherBridge.isPixelArtTheme
                                    }

                                    Rectangle {
                                        anchors.top: parent.top
                                        anchors.left: parent.left
                                        anchors.margins: 6
                                        implicitWidth: modeBadge.implicitWidth + 10
                                        implicitHeight: 18
                                        radius: 5
                                        color: Qt.rgba(0, 0, 0, 0.62)

                                        Text {
                                            id: modeBadge
                                            anchors.centerIn: parent
                                            text: String(cardCell.modelData.mode) === "light" ? AetherI18n.t("store_badge_light") : AetherI18n.t("store_badge_dark")
                                            color: Qt.rgba(1, 1, 1, 0.94)
                                            font.pixelSize: 9
                                            font.weight: Font.DemiBold
                                        }
                                    }

                                    Rectangle {
                                        anchors.top: parent.top
                                        anchors.right: parent.right
                                        anchors.margins: 6
                                        visible: cardCell.isActiveTheme || cardCell.isInstalled
                                        implicitWidth: statusBadge.implicitWidth + 10
                                        implicitHeight: 18
                                        radius: 5
                                        color: cardCell.isActiveTheme ? AetherBridge.safeAccent : Qt.rgba(0, 0, 0, 0.62)

                                        Text {
                                            id: statusBadge
                                            anchors.centerIn: parent
                                            text: cardCell.isActiveTheme ? AetherI18n.t("store_badge_active") : AetherI18n.t("store_badge_installed")
                                            color: cardCell.isActiveTheme ? AetherBridge.safeAccentText : Qt.rgba(1, 1, 1, 0.94)
                                            font.pixelSize: 9
                                            font.weight: Font.DemiBold
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 1

                                        Text {
                                            Layout.fillWidth: true
                                            text: "\u2066" + String(cardCell.modelData.name || cardCell.modelData.id) + "\u2069"
                                            color: AetherBridge.onSurface
                                            font.pixelSize: 12
                                            font.weight: Font.DemiBold
                                            elide: Text.ElideRight
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: cardCell.sizeText.length > 0
                                                ? (String(cardCell.modelData.author || "") + " · " + cardCell.sizeText)
                                                : String(cardCell.modelData.author || "")
                                            color: AetherBridge.onSurfaceMuted
                                            font.pixelSize: 10
                                            elide: Text.ElideRight
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Rectangle {
                                        visible: cardCell.isInstalled && !cardCell.confirmingDelete
                                        Layout.fillWidth: true
                                        implicitHeight: 28
                                        radius: storeWindow.innerRadius - 1
                                        color: cardCell.isActiveTheme ? AetherBridge.primarySubtle : AetherBridge.safeAccent
                                        border.width: cardCell.isActiveTheme ? 1 : 0
                                        border.color: AetherBridge.safeAccent

                                        Text {
                                            anchors.centerIn: parent
                                            text: cardCell.isActiveTheme ? AetherI18n.t("store_action_applied") : AetherI18n.t("store_action_apply")
                                            color: cardCell.isActiveTheme ? AetherBridge.safeAccent : AetherBridge.safeAccentText
                                            font.pixelSize: 11
                                            font.weight: Font.DemiBold
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            enabled: !cardCell.isActiveTheme
                                            cursorShape: cardCell.isActiveTheme ? Qt.ArrowCursor : Qt.PointingHandCursor
                                            onClicked: AetherBridge.requestApplyTheme(String(cardCell.modelData.id))
                                        }
                                    }

                                    Rectangle {
                                        visible: cardCell.isInstalled && !cardCell.confirmingDelete
                                        implicitWidth: 30
                                        implicitHeight: 28
                                        radius: storeWindow.innerRadius - 1
                                        color: cardCell.isActiveTheme ? AetherBridge.surfaceColor : AetherBridge.glassPillBg
                                        border.width: 1
                                        border.color: cardCell.isActiveTheme ? AetherBridge.outline : AetherBridge.outlineHover
                                        opacity: cardCell.isActiveTheme ? 0.45 : 1.0

                                        Text {
                                            anchors.centerIn: parent
                                            text: "\uf1f8"
                                            color: cardCell.isActiveTheme ? AetherBridge.onSurfaceMuted : AetherBridge.dangerColor
                                            font.pixelSize: 11
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            enabled: !cardCell.isActiveTheme
                                            cursorShape: cardCell.isActiveTheme ? Qt.ArrowCursor : Qt.PointingHandCursor
                                            onClicked: storeWindow.confirmDeleteId = String(cardCell.modelData.id)
                                        }
                                    }

                                    Rectangle {
                                        visible: cardCell.confirmingDelete
                                        Layout.fillWidth: true
                                        implicitHeight: 28
                                        radius: storeWindow.innerRadius - 1
                                        color: AetherBridge.dangerColor

                                        Text {
                                            anchors.centerIn: parent
                                            text: AetherI18n.t("store_action_confirm_delete")
                                            color: Qt.rgba(1, 1, 1, 0.96)
                                            font.pixelSize: 10
                                            font.weight: Font.DemiBold
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                const id = String(cardCell.modelData.id)
                                                storeWindow.confirmDeleteId = ""
                                                AetherBridge.requestRemoveStoreTheme(id)
                                            }
                                        }
                                    }

                                    Rectangle {
                                        visible: cardCell.confirmingDelete
                                        implicitWidth: 52
                                        implicitHeight: 28
                                        radius: storeWindow.innerRadius - 1
                                        color: AetherBridge.surfaceColor
                                        border.width: 1
                                        border.color: AetherBridge.outline

                                        Text {
                                            anchors.centerIn: parent
                                            text: AetherI18n.t("store_action_cancel")
                                            color: AetherBridge.onSurface
                                            font.pixelSize: 10
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: storeWindow.confirmDeleteId = ""
                                        }
                                    }

                                    Rectangle {
                                        visible: !cardCell.isInstalled
                                        Layout.fillWidth: true
                                        implicitHeight: 28
                                        radius: storeWindow.innerRadius - 1
                                        color: AetherBridge.safeAccent

                                        Text {
                                            anchors.centerIn: parent
                                            text: AetherBridge.storeBusy ? AetherI18n.t("store_action_installing") : AetherI18n.t("store_action_install")
                                            color: AetherBridge.safeAccentText
                                            font.pixelSize: 11
                                            font.weight: Font.DemiBold
                                        }

                                        MouseArea {
                                            anchors.fill: parent
                                            enabled: !AetherBridge.storeBusy
                                            cursorShape: AetherBridge.storeBusy ? Qt.ArrowCursor : Qt.PointingHandCursor
                                            onClicked: AetherBridge.requestInstallStoreTheme(String(cardCell.modelData.id))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    visible: AetherBridge.storeCatalog.length === 0
                    spacing: 8

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: "\uf53f"
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 28
                    }

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: AetherBridge.storeBusy ? AetherI18n.t("store_loading") : AetherI18n.t("store_empty")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 13
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                visible: storeWindow.totalPages > 1
                spacing: 8

                Item { Layout.fillWidth: true }

                Rectangle {
                    implicitWidth: 32
                    implicitHeight: 28
                    radius: storeWindow.innerRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline
                    opacity: storeWindow.currentPage > 0 ? 1.0 : 0.4

                    Text {
                        id: prevPageIcon
                        anchors.centerIn: parent
                        text: "\uf053"
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        transform: Scale {
                            origin.x: prevPageIcon.width / 2
                            xScale: AetherBridge.isRtl ? -1 : 1
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: storeWindow.currentPage > 0
                        cursorShape: storeWindow.currentPage > 0 ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: storeWindow.refreshCatalog(storeWindow.currentPage - 1)
                    }
                }

                Text {
                    text: "\u2066" + (storeWindow.currentPage + 1) + " / " + storeWindow.totalPages + "\u2069"
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.features: ({ "tnum": 1 })
                }

                Rectangle {
                    implicitWidth: 32
                    implicitHeight: 28
                    radius: storeWindow.innerRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline
                    opacity: (storeWindow.currentPage + 1) < storeWindow.totalPages ? 1.0 : 0.4

                    Text {
                        id: nextPageIcon
                        anchors.centerIn: parent
                        text: "\uf054"
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        transform: Scale {
                            origin.x: nextPageIcon.width / 2
                            xScale: AetherBridge.isRtl ? -1 : 1
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: (storeWindow.currentPage + 1) < storeWindow.totalPages
                        cursorShape: (storeWindow.currentPage + 1) < storeWindow.totalPages ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: storeWindow.refreshCatalog(storeWindow.currentPage + 1)
                    }
                }

                Item { Layout.fillWidth: true }
            }
        }
    }
}

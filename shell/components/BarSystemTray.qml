pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Effects
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Widgets
import "../bridge"

Rectangle {
    id: trayRoot

    property bool vertical: false
    property bool compact: false
    property var parentWindow: null
    property int maxVisibleItems: 6
    property bool expanded: false
    property bool hideNativeNetBtDuplicates: true

    function isNativeNetBtDuplicate(item) {
        if (!trayRoot.hideNativeNetBtDuplicates || !item) {
            return false
        }
        const raw = [
            String(item.id || ""),
            String(item.title || ""),
            String(item.tooltipTitle || "")
        ].join(" ").toLowerCase()
        return raw.indexOf("nm-applet") !== -1
            || raw.indexOf("nm_applet") !== -1
            || raw.indexOf("blueman") !== -1
    }

    readonly property var rawTrayItems: SystemTray.items.values
    readonly property var visibleTrayItems: {
        const raw = trayRoot.rawTrayItems
        const out = []
        if (!raw) {
            return out
        }
        for (let i = 0; i < raw.length; i++) {
            const it = raw[i]
            if (it && !trayRoot.isNativeNetBtDuplicate(it)) {
                out.push(it)
            }
        }
        return out
    }
    readonly property int itemCount: visibleTrayItems.length
    readonly property bool hasOverflow: trayRoot.itemCount > trayRoot.maxVisibleItems
    readonly property int visibleSlotCount: trayRoot.hasOverflow && !trayRoot.expanded
        ? Math.max(1, trayRoot.maxVisibleItems - 1)
        : trayRoot.itemCount
    readonly property int hiddenCount: Math.max(0, trayRoot.itemCount - trayRoot.visibleSlotCount)
    readonly property int slotSize: trayRoot.compact ? 20 : 22

    function visibleSlotIndex(item) {
        if (!item) {
            return -1
        }
        const list = trayRoot.visibleTrayItems
        for (let i = 0; i < list.length; i++) {
            if (list[i] === item) {
                return i
            }
        }
        return -1
    }

    visible: trayRoot.itemCount > 0
    implicitWidth: trayRoot.itemCount === 0
        ? 0
        : (trayRoot.vertical ? (trayRoot.compact ? 28 : 30) : (trayGrid.implicitWidth + (trayRoot.compact ? 6 : 10)))
    implicitHeight: trayRoot.itemCount === 0
        ? 0
        : (trayRoot.vertical ? (trayGrid.implicitHeight + (trayRoot.compact ? 6 : 10)) : (trayRoot.compact ? 22 : 26))
    radius: trayRoot.vertical ? 8 : Math.max(6, Math.min(13, AetherBridge.geometryRounding - 5))
    color: trayRoot.compact ? "transparent" : AetherBridge.glassPillBg
    border.width: trayRoot.compact ? 0 : 1
    border.color: AetherBridge.outline

    function tooltipLabel(item) {
        if (!item) {
            return ""
        }
        const title = String(item.tooltipTitle || "").trim()
        const desc = String(item.tooltipDescription || "").trim()
        if (title.length > 0 && desc.length > 0 && desc !== title) {
            return title + "\n" + desc
        }
        if (title.length > 0) {
            return title
        }
        const fallback = String(item.title || item.id || "").trim()
        return fallback
    }

    GridLayout {
        id: trayGrid
        anchors.centerIn: parent
        columns: trayRoot.vertical ? 1 : (Math.max(1, trayRoot.rawTrayItems ? trayRoot.rawTrayItems.length : 1) + 1)
        rows: trayRoot.vertical ? (Math.max(1, trayRoot.rawTrayItems ? trayRoot.rawTrayItems.length : 1) + 1) : 1
        columnSpacing: trayRoot.compact ? 2 : 4
        rowSpacing: trayRoot.compact ? 2 : 4

        Repeater {
            id: trayRepeater
            model: SystemTray.items

            Item {
                id: traySlot
                required property int index
                required property SystemTrayItem modelData

                readonly property int filteredIdx: trayRoot.visibleSlotIndex(traySlot.modelData)
                readonly property bool isPassive: modelData !== null && modelData.status === Status.Passive
                readonly property bool needsAttention: modelData !== null && modelData.status === Status.NeedsAttention
                readonly property bool collapsedByOverflow: trayRoot.hasOverflow
                    && !trayRoot.expanded
                    && traySlot.filteredIdx >= trayRoot.visibleSlotCount

                visible: traySlot.filteredIdx >= 0
                    && !traySlot.collapsedByOverflow
                    && traySlot.modelData !== null
                implicitWidth: visible ? trayRoot.slotSize : 0
                implicitHeight: visible ? trayRoot.slotSize : 0

                Rectangle {
                    id: iconBg
                    anchors.fill: parent
                    radius: 5
                    color: btnMouse.containsMouse ? AetherBridge.primarySubtle : "transparent"
                    border.width: traySlot.needsAttention ? 1 : 0
                    border.color: AetherBridge.warningColor
                    opacity: traySlot.isPassive ? 0.65 : 1.0

                    Behavior on color {
                        ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                    }

                    readonly property bool tintForLightTheme: AetherBridge.themeMode === "light"
                        && trayIcon.status === Image.Ready

                    IconImage {
                        id: trayIcon
                        anchors.centerIn: parent
                        width: trayRoot.compact ? 14 : 16
                        height: trayRoot.compact ? 14 : 16
                        implicitSize: trayRoot.compact ? 14 : 16
                        visible: !iconBg.tintForLightTheme
                        source: traySlot.modelData ? String(traySlot.modelData.icon || "") : ""
                    }

                    MultiEffect {
                        anchors.fill: trayIcon
                        visible: iconBg.tintForLightTheme
                        source: iconBg.tintForLightTheme ? trayIcon : null
                        colorization: 0.92
                        colorizationColor: AetherBridge.onSurface
                    }

                    Text {
                        anchors.centerIn: parent
                        visible: trayIcon.status !== Image.Ready
                        text: "\uf2d0"
                        color: traySlot.needsAttention ? AetherBridge.warningColor : AetherBridge.onSurfaceMuted
                        font.pixelSize: trayRoot.compact ? 10 : 11
                    }

                    Rectangle {
                        visible: traySlot.needsAttention
                        width: 5
                        height: 5
                        radius: 3
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 1
                        color: AetherBridge.warningColor
                    }
                }

                QsMenuAnchor {
                    id: menuAnchor
                    menu: traySlot.modelData ? traySlot.modelData.menu : null
                    anchor.window: trayRoot.parentWindow
                    anchor.item: traySlot
                    anchor.edges: trayRoot.vertical
                        ? (AetherBridge.barPosition === "left" ? Edges.Right : Edges.Left)
                        : Edges.Bottom
                    anchor.gravity: trayRoot.vertical
                        ? (AetherBridge.barPosition === "left" ? Edges.Right : Edges.Left)
                        : Edges.Bottom
                }

                MouseArea {
                    id: btnMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor

                    onClicked: function (mouse) {
                        const item = traySlot.modelData
                        if (!item) {
                            return
                        }
                        if (mouse.button === Qt.MiddleButton) {
                            item.secondaryActivate()
                            return
                        }
                        if (mouse.button === Qt.RightButton || item.onlyMenu) {
                            if (item.hasMenu && item.menu) {
                                menuAnchor.open()
                            } else if (item.hasMenu && trayRoot.parentWindow) {
                                const mapped = traySlot.mapToItem(null, Math.round(traySlot.width / 2), Math.round(traySlot.height / 2))
                                item.display(trayRoot.parentWindow, Math.round(mapped.x), Math.round(mapped.y))
                            } else {
                                item.activate()
                            }
                            return
                        }
                        item.activate()
                    }

                    onWheel: function (wheel) {
                        const item = traySlot.modelData
                        if (!item) {
                            return
                        }
                        if (wheel.angleDelta.y !== 0) {
                            item.scroll(wheel.angleDelta.y, false)
                        } else if (wheel.angleDelta.x !== 0) {
                            item.scroll(wheel.angleDelta.x, true)
                        }
                    }
                }

                Controls.ToolTip.visible: btnMouse.containsMouse && trayRoot.tooltipLabel(traySlot.modelData).length > 0
                Controls.ToolTip.delay: 350
                Controls.ToolTip.text: trayRoot.tooltipLabel(traySlot.modelData)
            }
        }

        Rectangle {
            id: overflowToggle
            visible: trayRoot.hasOverflow
            implicitWidth: visible ? trayRoot.slotSize : 0
            implicitHeight: visible ? trayRoot.slotSize : 0
            radius: 5
            color: overflowMouse.containsMouse || trayRoot.expanded ? AetherBridge.primarySubtle : "transparent"

            Text {
                anchors.centerIn: parent
                text: trayRoot.expanded
                    ? (trayRoot.vertical ? "\uf077" : "\uf053")
                    : ("+" + trayRoot.hiddenCount)
                color: overflowMouse.containsMouse || trayRoot.expanded ? AetherBridge.primary : AetherBridge.onSurfaceMuted
                font.pixelSize: trayRoot.compact ? 8 : 9
                font.bold: true
            }

            MouseArea {
                id: overflowMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: trayRoot.expanded = !trayRoot.expanded
            }

            Controls.ToolTip.visible: overflowMouse.containsMouse
            Controls.ToolTip.delay: 300
            Controls.ToolTip.text: trayRoot.expanded
                ? AetherI18n.t("tray_collapse")
                : AetherI18n.t("tray_expand")
        }
    }
}

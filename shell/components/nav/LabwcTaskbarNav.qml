pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"

Item {
    id: taskbarRoot

    property bool isVertical: false
    property string barStyle: "full_glass"
    property string barEdge: "top"
    property int islandRadius: 12
    property bool compact: false
    property bool wrappedInCapsule: false
    property var workspaceRange: [1, 2, 3, 4]

    readonly property var taskbarData: AetherBridge.labwcTaskbar || ({
        windows: [],
        desktopCount: 1,
        activeDesktop: 1,
        desktopNames: []
    })
    readonly property int desktopCount: Math.max(1, Number(taskbarRoot.taskbarData.desktopCount || 1))
    readonly property int activeDesktop: Math.max(1, Math.min(taskbarRoot.desktopCount, Number(taskbarRoot.taskbarData.activeDesktop || 1)))
    readonly property var allWindows: Array.isArray(taskbarRoot.taskbarData.windows)
        ? taskbarRoot.taskbarData.windows
        : []
    readonly property var visibleWindows: taskbarRoot.allWindows.slice(0, taskbarRoot.isVertical ? 6 : 8)
    readonly property int fadeMs: (AetherBridge.ecoMode || AetherBridge.edition.isCrispInstantMotion || AetherBridge.edition.resolvedMotionDurationMs <= 0)
        ? 0
        : 140
    readonly property bool useCapsule: !taskbarRoot.isVertical && taskbarRoot.wrappedInCapsule
    readonly property int hPad: taskbarRoot.useCapsule ? 10 : 0

    property string menuHandleId: ""
    property bool menuWindowMinimized: false

    implicitWidth: taskbarRoot.isVertical
        ? vCol.implicitWidth
        : (hRow.implicitWidth + taskbarRoot.hPad)
    implicitHeight: taskbarRoot.isVertical
        ? vCol.implicitHeight
        : (taskbarRoot.useCapsule ? 28 : 24)

    function stepDesktop(delta) {
        if (taskbarRoot.desktopCount <= 1) {
            return
        }
        const zeroIdx = taskbarRoot.activeDesktop - 1
        const nextIdx = (zeroIdx + delta + taskbarRoot.desktopCount) % taskbarRoot.desktopCount
        AetherBridge.dispatchLabwcAction("switch_desktop", { index: nextIdx + 1 })
    }

    function displayTitle(item) {
        if (!item) {
            return ""
        }
        const title = String(item.title || "").trim()
        if (title.length > 0) {
            return title
        }
        return String(item.app_id || "").trim()
    }

    function shortGlyph(item) {
        const label = taskbarRoot.displayTitle(item)
        if (label.length === 0) {
            return "W"
        }
        return label.charAt(0).toUpperCase()
    }

    function handleWindowClick(item, button) {
        const handleId = item ? String(item.handle_id || "") : ""
        if (handleId.length === 0) {
            return
        }
        if (button === Qt.MiddleButton) {
            AetherBridge.dispatchLabwcAction("close", { handle_id: handleId })
            return
        }
        if (button === Qt.RightButton) {
            taskbarRoot.menuHandleId = handleId
            taskbarRoot.menuWindowMinimized = Boolean(item.is_minimized)
            windowMenu.popup()
            return
        }
        if (Boolean(item.is_active) && !Boolean(item.is_minimized)) {
            AetherBridge.dispatchLabwcAction("toggle_minimize", { handle_id: handleId })
        } else {
            AetherBridge.dispatchLabwcAction("focus", { handle_id: handleId })
        }
    }

    Rectangle {
        visible: taskbarRoot.useCapsule
        anchors.fill: parent
        radius: Math.max(6, taskbarRoot.islandRadius - 5)
        color: AetherBridge.glassPillBg
        border.width: 1
        border.color: AetherBridge.outline
    }

    Controls.Menu {
        id: windowMenu

        background: Rectangle {
            implicitWidth: 152
            radius: Math.max(6, taskbarRoot.islandRadius - 4)
            color: AetherBridge.surfaceColor
            border.width: 1
            border.color: AetherBridge.outline
        }

        Controls.MenuItem {
            text: AetherI18n.t("labwc_window_focus")
            onTriggered: {
                if (taskbarRoot.menuHandleId.length > 0) {
                    AetherBridge.dispatchLabwcAction("focus", { handle_id: taskbarRoot.menuHandleId })
                }
            }
        }

        Controls.MenuItem {
            text: taskbarRoot.menuWindowMinimized
                ? AetherI18n.t("labwc_window_restore")
                : AetherI18n.t("labwc_window_minimize")
            onTriggered: {
                if (taskbarRoot.menuHandleId.length > 0) {
                    AetherBridge.dispatchLabwcAction("toggle_minimize", { handle_id: taskbarRoot.menuHandleId })
                }
            }
        }

        Controls.MenuItem {
            text: AetherI18n.t("labwc_window_maximize")
            onTriggered: {
                if (taskbarRoot.menuHandleId.length > 0) {
                    AetherBridge.dispatchLabwcAction("toggle_maximize", { handle_id: taskbarRoot.menuHandleId })
                }
            }
        }

        Controls.MenuItem {
            text: AetherI18n.t("labwc_window_close")
            onTriggered: {
                if (taskbarRoot.menuHandleId.length > 0) {
                    AetherBridge.dispatchLabwcAction("close", { handle_id: taskbarRoot.menuHandleId })
                }
            }
        }
    }

    RowLayout {
        id: hRow
        visible: !taskbarRoot.isVertical
        anchors.centerIn: parent
        spacing: 6

        Rectangle {
            id: hDesktopPill
            implicitWidth: Math.max(36, hDesktopLabel.implicitWidth + 12)
            implicitHeight: 22
            radius: 6
            color: hDesktopMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                id: hDesktopLabel
                anchors.centerIn: parent
                text: String(taskbarRoot.activeDesktop) + " / " + String(taskbarRoot.desktopCount)
                color: AetherBridge.onSurface
                font.pixelSize: 10
                font.bold: true
            }

            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function (wheel) {
                    if (wheel.angleDelta.y > 0 || wheel.angleDelta.x > 0) {
                        taskbarRoot.stepDesktop(-1)
                    } else if (wheel.angleDelta.y < 0 || wheel.angleDelta.x < 0) {
                        taskbarRoot.stepDesktop(1)
                    }
                }
            }

            Controls.ToolTip.visible: hDesktopMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("labwc_desktop_tooltip")

            MouseArea {
                id: hDesktopMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: taskbarRoot.stepDesktop(1)
            }
        }

        Repeater {
            model: taskbarRoot.isVertical ? [] : taskbarRoot.visibleWindows

            Rectangle {
                id: hWinBtn
                required property var modelData
                readonly property bool isActive: Boolean(hWinBtn.modelData.is_active)
                readonly property bool isMinimized: Boolean(hWinBtn.modelData.is_minimized)
                readonly property string label: taskbarRoot.displayTitle(hWinBtn.modelData)

                implicitWidth: Math.min(168, Math.max(72, hWinText.implicitWidth + 18))
                implicitHeight: 22
                radius: 6
                opacity: hWinBtn.isMinimized ? 0.55 : 1.0
                color: hWinBtn.isActive
                    ? AetherBridge.primarySubtle
                    : (hWinMouse.containsMouse ? AetherBridge.glassPillBg : "transparent")
                border.width: 1
                border.color: hWinBtn.isActive ? AetherBridge.safeAccent : AetherBridge.outline

                Behavior on opacity {
                    enabled: taskbarRoot.fadeMs > 0
                    NumberAnimation {
                        duration: taskbarRoot.fadeMs
                        easing.type: Easing.OutCubic
                    }
                }

                Text {
                    id: hWinText
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    text: hWinBtn.label
                    elide: Text.ElideRight
                    color: hWinBtn.isActive ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: hWinBtn.isActive
                }

                Rectangle {
                    visible: hWinBtn.isMinimized
                    anchors.bottom: parent.bottom
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottomMargin: 2
                    width: Math.max(12, parent.width - 20)
                    height: 2
                    radius: 1
                    color: AetherBridge.onSurfaceMuted
                }

                Controls.ToolTip.visible: hWinMouse.containsMouse && hWinBtn.label.length > 0
                Controls.ToolTip.text: hWinBtn.label

                MouseArea {
                    id: hWinMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        taskbarRoot.handleWindowClick(hWinBtn.modelData, mouse.button)
                    }
                }
            }
        }

        Text {
            visible: taskbarRoot.visibleWindows.length === 0
            text: AetherI18n.t("labwc_taskbar_empty")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
        }
    }

    ColumnLayout {
        id: vCol
        visible: taskbarRoot.isVertical
        anchors.centerIn: parent
        spacing: 4

        Rectangle {
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 26
            implicitHeight: 22
            radius: 6
            color: vDesktopMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: String(taskbarRoot.activeDesktop)
                color: AetherBridge.onSurface
                font.pixelSize: 10
                font.bold: true
            }

            MouseArea {
                id: vDesktopMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: taskbarRoot.stepDesktop(1)
            }
        }

        Repeater {
            model: taskbarRoot.isVertical ? taskbarRoot.visibleWindows : []

            Rectangle {
                id: vWinBtn
                required property var modelData
                readonly property bool isActive: Boolean(vWinBtn.modelData.is_active)
                readonly property bool isMinimized: Boolean(vWinBtn.modelData.is_minimized)
                readonly property string label: taskbarRoot.displayTitle(vWinBtn.modelData)

                Layout.alignment: Qt.AlignHCenter
                implicitWidth: 26
                implicitHeight: 22
                radius: 6
                opacity: vWinBtn.isMinimized ? 0.55 : 1.0
                color: vWinBtn.isActive
                    ? AetherBridge.primarySubtle
                    : (vWinMouse.containsMouse ? AetherBridge.glassPillBg : "transparent")
                border.width: 1
                border.color: vWinBtn.isActive ? AetherBridge.safeAccent : AetherBridge.outline

                Text {
                    anchors.centerIn: parent
                    text: taskbarRoot.shortGlyph(vWinBtn.modelData)
                    color: vWinBtn.isActive ? AetherBridge.safeAccent : AetherBridge.onSurface
                    font.pixelSize: 10
                    font.bold: vWinBtn.isActive
                }

                Rectangle {
                    visible: vWinBtn.isMinimized
                    anchors.bottom: parent.bottom
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottomMargin: 2
                    width: 12
                    height: 2
                    radius: 1
                    color: AetherBridge.onSurfaceMuted
                }

                Controls.ToolTip.visible: vWinMouse.containsMouse && vWinBtn.label.length > 0
                Controls.ToolTip.text: vWinBtn.label

                MouseArea {
                    id: vWinMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: function (mouse) {
                        taskbarRoot.handleWindowClick(vWinBtn.modelData, mouse.button)
                    }
                }
            }
        }
    }
}

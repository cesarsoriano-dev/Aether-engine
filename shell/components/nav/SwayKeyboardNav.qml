pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../../bridge"
import "../../popovers"

Item {
    id: swayRoot

    signal scratchpadListRequested()

    property bool scratchpadPopoverOpen: false
    property bool isVertical: false
    property string barStyle: "minimal_pill"
    property string barEdge: "top"
    property int islandRadius: 12
    property bool compact: false
    property bool wrappedInCapsule: false
    property var workspaceRange: [1, 2, 3, 4, 5]

    readonly property var swayData: AetherBridge.swayState || ({
        bindingMode: "default",
        focusedLayout: "unknown",
        focusedMarks: [],
        workspaces: [],
        scratchpadCount: 0,
        isSwayfx: false
    })
    readonly property string bindingMode: String(swayRoot.swayData.bindingMode || "default")
    readonly property bool nonDefaultMode: swayRoot.bindingMode.length > 0 && swayRoot.bindingMode !== "default"
    readonly property string layoutToken: swayRoot.formatLayoutToken(String(swayRoot.swayData.focusedLayout || "unknown"))
    readonly property int scratchpadCount: Number(swayRoot.swayData.scratchpadCount || 0)
    readonly property var focusedMarks: Array.isArray(swayRoot.swayData.focusedMarks)
        ? swayRoot.swayData.focusedMarks
        : []
    readonly property string primaryMarkLabel: swayRoot.focusedMarks.length > 0
        ? ("[" + String(swayRoot.focusedMarks[0]) + (swayRoot.focusedMarks.length > 1 ? "+" + String(swayRoot.focusedMarks.length - 1) : "") + "]")
        : ""
    readonly property var wsList: (Array.isArray(swayRoot.swayData.workspaces) && swayRoot.swayData.workspaces.length > 0)
        ? swayRoot.swayData.workspaces
        : swayRoot.fallbackWorkspaces()
    readonly property bool useCapsule: !swayRoot.isVertical && swayRoot.wrappedInCapsule
    readonly property int hPad: swayRoot.useCapsule ? 10 : 0

    implicitWidth: swayRoot.isVertical
        ? vCol.implicitWidth
        : (hRow.implicitWidth + swayRoot.hPad)
    implicitHeight: swayRoot.isVertical
        ? vCol.implicitHeight
        : (swayRoot.useCapsule ? 26 : 20)

    function formatLayoutToken(raw) {
        switch (raw) {
        case "split_h":
        case "splith":
            return "H"
        case "split_v":
        case "splitv":
            return "V"
        case "tabbed":
            return "TAB"
        case "stacked":
            return "STK"
        default:
            return "H"
        }
    }

    function fallbackWorkspaces() {
        const list = Array.isArray(swayRoot.workspaceRange) ? swayRoot.workspaceRange : [1, 2, 3, 4, 5]
        const out = []
        for (let i = 0; i < list.length; i++) {
            const n = Number(list[i])
            out.push({
                num: n,
                name: String(n),
                focused: n === AetherBridge.activeWorkspace,
                visible: n === AetherBridge.activeWorkspace,
                urgent: false
            })
        }
        return out
    }

    function stepWorkspace(delta) {
        const items = swayRoot.wsList
        if (!Array.isArray(items) || items.length < 2) {
            return
        }
        let idx = 0
        for (let i = 0; i < items.length; i++) {
            if (Boolean(items[i].focused)) {
                idx = i
                break
            }
        }
        const nextIdx = (idx + delta + items.length) % items.length
        const target = items[nextIdx]
        if (target && target.name) {
            AetherBridge.dispatchSwayAction("switch_workspace_by_name", { name: String(target.name) })
        }
    }

    function handleLayoutClick(button) {
        if (button === Qt.RightButton) {
            AetherBridge.dispatchSwayAction("set_layout", { target: "tabbed" })
        } else if (button === Qt.MiddleButton) {
            AetherBridge.dispatchSwayAction("set_layout", { target: "stacking" })
        } else {
            AetherBridge.dispatchSwayAction("set_layout", { target: "toggle_split" })
        }
    }

    Rectangle {
        visible: swayRoot.useCapsule
        anchors.fill: parent
        radius: Math.max(6, swayRoot.islandRadius - 5)
        color: AetherBridge.glassPillBg
        border.width: 1
        border.color: AetherBridge.outline
    }

    RowLayout {
        id: hRow
        visible: !swayRoot.isVertical
        anchors.centerIn: parent
        spacing: 5

        RowLayout {
            id: hWsStrip
            spacing: 3

            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function (wheel) {
                    if (wheel.angleDelta.y > 0 || wheel.angleDelta.x > 0) {
                        swayRoot.stepWorkspace(-1)
                    } else if (wheel.angleDelta.y < 0 || wheel.angleDelta.x < 0) {
                        swayRoot.stepWorkspace(1)
                    }
                }
            }

            Repeater {
                model: swayRoot.isVertical ? [] : swayRoot.wsList

                Rectangle {
                    id: hWsPill
                    required property var modelData
                    readonly property string wsName: String(hWsPill.modelData.name || hWsPill.modelData.num || "1")
                    readonly property bool isFocused: Boolean(hWsPill.modelData.focused)
                    readonly property bool isUrgent: Boolean(hWsPill.modelData.urgent)
                    readonly property bool isVisible: Boolean(hWsPill.modelData.visible)

                    implicitWidth: Math.max(18, hWsLabel.implicitWidth + 8)
                    implicitHeight: 18
                    radius: 5
                    color: hWsPill.isUrgent
                        ? AetherBridge.dangerColor
                        : (hWsPill.isFocused
                            ? AetherBridge.safeAccent
                            : (hWsMouse.containsMouse ? AetherBridge.primarySubtle : (hWsPill.isVisible ? AetherBridge.glassPillBg : "transparent")))
                    border.width: 1
                    border.color: hWsPill.isUrgent
                        ? AetherBridge.dangerColor
                        : (hWsPill.isFocused ? AetherBridge.safeAccent : AetherBridge.outline)

                    Text {
                        id: hWsLabel
                        anchors.centerIn: parent
                        text: hWsPill.wsName
                        color: (hWsPill.isUrgent || hWsPill.isFocused)
                            ? AetherBridge.surfaceColor
                            : AetherBridge.onSurface
                        font.pixelSize: 10
                        font.bold: hWsPill.isFocused || hWsPill.isUrgent
                    }

                    Controls.ToolTip.visible: hWsMouse.containsMouse
                    Controls.ToolTip.text: AetherI18n.t("sway_workspace_tooltip")

                    MouseArea {
                        id: hWsMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.dispatchSwayAction("switch_workspace_by_name", { name: hWsPill.wsName })
                    }
                }
            }
        }

        Rectangle {
            id: hModeBadge
            visible: swayRoot.nonDefaultMode
            implicitWidth: hModeText.implicitWidth + 10
            implicitHeight: 18
            radius: 5
            color: AetherBridge.warningColor
            border.width: 1
            border.color: AetherBridge.warningColor

            Text {
                id: hModeText
                anchors.centerIn: parent
                text: swayRoot.bindingMode.toUpperCase()
                color: AetherBridge.surfaceColor
                font.pixelSize: 9
                font.bold: true
            }

            Controls.ToolTip.visible: hModeMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_mode_tooltip")

            MouseArea {
                id: hModeMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: AetherBridge.dispatchSwayAction("exit_binding_mode", null)
            }
        }

        Rectangle {
            id: hLayoutPill
            implicitWidth: Math.max(20, hLayoutText.implicitWidth + 8)
            implicitHeight: 18
            radius: 5
            color: hLayoutMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
            border.width: 1
            border.color: hLayoutMouse.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

            Text {
                id: hLayoutText
                anchors.centerIn: parent
                text: swayRoot.layoutToken
                color: AetherBridge.onSurface
                font.pixelSize: 9
                font.bold: true
                font.family: "monospace"
            }

            Controls.ToolTip.visible: hLayoutMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_layout_tooltip")

            MouseArea {
                id: hLayoutMouse
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: function (mouse) { swayRoot.handleLayoutClick(mouse.button) }
            }
        }

        Rectangle {
            id: hScratchPill
            visible: swayRoot.scratchpadCount > 0
            implicitWidth: hScratchText.implicitWidth + 10
            implicitHeight: 18
            radius: 5
            color: hScratchMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.safeAccent

            Text {
                id: hScratchText
                anchors.centerIn: parent
                text: "\u25a3 " + String(swayRoot.scratchpadCount)
                color: AetherBridge.onSurface
                font.pixelSize: 9
                font.bold: true
            }

            Controls.ToolTip.visible: hScratchMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_scratchpad_tooltip")

            MouseArea {
                id: hScratchMouse
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: function (mouse) {
                    if (mouse.button === Qt.RightButton || (mouse.modifiers & Qt.ShiftModifier)) {
                        swayRoot.scratchpadPopoverOpen = !swayRoot.scratchpadPopoverOpen
                        swayRoot.scratchpadListRequested()
                    } else {
                        AetherBridge.dispatchSwayAction("scratchpad_show_any", null)
                    }
                }
            }
        }

        Rectangle {
            id: hMarkChip
            visible: swayRoot.primaryMarkLabel.length > 0
            implicitWidth: hMarkText.implicitWidth + 8
            implicitHeight: 16
            radius: 4
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                id: hMarkText
                anchors.centerIn: parent
                text: swayRoot.primaryMarkLabel
                color: AetherBridge.safeAccent
                font.pixelSize: 9
                font.family: "monospace"
            }

            Controls.ToolTip.visible: hMarkMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_marks_tooltip")

            MouseArea {
                id: hMarkMouse
                anchors.fill: parent
                hoverEnabled: true
            }
        }
    }

    ColumnLayout {
        id: vCol
        visible: swayRoot.isVertical
        anchors.centerIn: parent
        spacing: 4

        ColumnLayout {
            Layout.alignment: Qt.AlignHCenter
            spacing: 3

            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: function (wheel) {
                    if (wheel.angleDelta.y > 0) {
                        swayRoot.stepWorkspace(-1)
                    } else if (wheel.angleDelta.y < 0) {
                        swayRoot.stepWorkspace(1)
                    }
                }
            }

            Repeater {
                model: swayRoot.isVertical ? swayRoot.wsList : []

                Rectangle {
                    id: vWsPill
                    required property var modelData
                    readonly property string wsName: String(vWsPill.modelData.name || vWsPill.modelData.num || "1")
                    readonly property bool isFocused: Boolean(vWsPill.modelData.focused)
                    readonly property bool isUrgent: Boolean(vWsPill.modelData.urgent)

                    Layout.alignment: Qt.AlignHCenter
                    implicitWidth: 24
                    implicitHeight: 18
                    radius: 5
                    color: vWsPill.isUrgent
                        ? AetherBridge.dangerColor
                        : (vWsPill.isFocused ? AetherBridge.safeAccent : AetherBridge.glassPillBg)
                    border.width: 1
                    border.color: vWsPill.isUrgent
                        ? AetherBridge.dangerColor
                        : (vWsPill.isFocused ? AetherBridge.safeAccent : AetherBridge.outline)

                    Text {
                        anchors.centerIn: parent
                        text: vWsPill.wsName.length > 3 ? vWsPill.wsName.slice(0, 3) : vWsPill.wsName
                        color: (vWsPill.isUrgent || vWsPill.isFocused)
                            ? AetherBridge.surfaceColor
                            : AetherBridge.onSurface
                        font.pixelSize: 9
                        font.bold: vWsPill.isFocused || vWsPill.isUrgent
                    }

                    Controls.ToolTip.visible: vWsMouse.containsMouse
                    Controls.ToolTip.text: AetherI18n.t("sway_workspace_tooltip")

                    MouseArea {
                        id: vWsMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: AetherBridge.dispatchSwayAction("switch_workspace_by_name", { name: vWsPill.wsName })
                    }
                }
            }
        }

        Rectangle {
            visible: swayRoot.nonDefaultMode
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 24
            implicitHeight: 16
            radius: 5
            color: AetherBridge.warningColor

            Text {
                anchors.centerIn: parent
                text: swayRoot.bindingMode.slice(0, 3).toUpperCase()
                color: AetherBridge.surfaceColor
                font.pixelSize: 8
                font.bold: true
            }

            Controls.ToolTip.visible: vModeMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_mode_tooltip")

            MouseArea {
                id: vModeMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: AetherBridge.dispatchSwayAction("exit_binding_mode", null)
            }
        }

        Rectangle {
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 24
            implicitHeight: 18
            radius: 5
            color: vLayoutMouse.containsMouse ? AetherBridge.primarySubtle : AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: swayRoot.layoutToken
                color: AetherBridge.onSurface
                font.pixelSize: 9
                font.bold: true
                font.family: "monospace"
            }

            Controls.ToolTip.visible: vLayoutMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_layout_tooltip")

            MouseArea {
                id: vLayoutMouse
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: function (mouse) { swayRoot.handleLayoutClick(mouse.button) }
            }
        }

        Rectangle {
            visible: swayRoot.scratchpadCount > 0
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 24
            implicitHeight: 16
            radius: 5
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.safeAccent

            Text {
                anchors.centerIn: parent
                text: String(swayRoot.scratchpadCount)
                color: AetherBridge.onSurface
                font.pixelSize: 9
                font.bold: true
            }

            Controls.ToolTip.visible: vScratchMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_scratchpad_tooltip")

            MouseArea {
                id: vScratchMouse
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: function (mouse) {
                    if (mouse.button === Qt.RightButton || (mouse.modifiers & Qt.ShiftModifier)) {
                        swayRoot.scratchpadPopoverOpen = !swayRoot.scratchpadPopoverOpen
                        swayRoot.scratchpadListRequested()
                    } else {
                        AetherBridge.dispatchSwayAction("scratchpad_show_any", null)
                    }
                }
            }
        }

        Rectangle {
            id: vMarkChip
            visible: swayRoot.primaryMarkLabel.length > 0
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 24
            implicitHeight: 16
            radius: 4
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                anchors.centerIn: parent
                text: swayRoot.primaryMarkLabel.length > 4 ? swayRoot.primaryMarkLabel.slice(0, 4) : swayRoot.primaryMarkLabel
                color: AetherBridge.safeAccent
                font.pixelSize: 8
                font.family: "monospace"
            }

            Controls.ToolTip.visible: vMarkMouse.containsMouse
            Controls.ToolTip.text: AetherI18n.t("sway_marks_tooltip")

            MouseArea {
                id: vMarkMouse
                anchors.fill: parent
                hoverEnabled: true
            }
        }
    }

    Loader {
        id: scratchpadPopoverLoader
        active: swayRoot.scratchpadPopoverOpen
        sourceComponent: SwayScratchpadPopover {
            entered: true
            onCloseRequested: swayRoot.scratchpadPopoverOpen = false
        }
    }
}

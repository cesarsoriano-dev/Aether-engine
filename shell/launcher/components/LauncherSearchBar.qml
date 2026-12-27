pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

RowLayout {
    id: bar

    property string text: ""
    property string placeholderText: AetherI18n.t("launcher_search")
    property string shortcutLabel: AetherBridge.launcherShortcutLabel
    property bool showShortcutChip: true
    property bool clearOnEscape: true
    readonly property bool inputActiveFocus: field.inputActiveFocus

    signal queryEdited(string newText)
    signal accepted()
    signal escapePressed()
    signal navigationKeyPressed(int key)
    signal shiftNavigationKeyPressed(int key)

    function focusInput() {
        field.focusInput()
    }

    function blurInput() {
        field.blurInput()
    }

    spacing: 10

    AetherSearchField {
        id: field
        Layout.fillWidth: true
        implicitHeight: 38
        text: bar.text
        placeholderText: bar.placeholderText
        onQueryEdited: function (newText) {
            bar.queryEdited(newText)
        }
        onAccepted: bar.accepted()
        onEscapePressed: {
            if (bar.clearOnEscape && bar.text.length > 0) {
                bar.queryEdited("")
            } else {
                bar.escapePressed()
            }
        }
        onNavigationKeyPressed: function (key) {
            bar.navigationKeyPressed(key)
        }
        onShiftNavigationKeyPressed: function (key) {
            bar.shiftNavigationKeyPressed(key)
        }
    }

    Rectangle {
        visible: bar.showShortcutChip && bar.shortcutLabel.length > 0
        implicitWidth: shortcutRow.implicitWidth + 20
        implicitHeight: 30
        radius: 15
        color: AetherBridge.primarySubtle
        border.width: 1
        border.color: AetherBridge.outline

        RowLayout {
            id: shortcutRow
            anchors.centerIn: parent
            spacing: 6

            Text {
                text: "\uf11c"
                color: AetherBridge.safeAccent
                font.pixelSize: 11
            }

            Text {
                text: bar.shortcutLabel
                color: AetherBridge.onSurface
                font.pixelSize: 11
                font.bold: true
            }
        }
    }
}

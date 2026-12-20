pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

// Dark pill search input with Nerd Font magnifying-glass icon, primary focus ring, and clear button.
Rectangle {
    id: searchBox

    property string text: ""
    property string placeholderText: ""
    readonly property bool inputActiveFocus: input.activeFocus

    signal queryEdited(string newText)
    signal accepted()
    signal escapePressed()
    signal navigationKeyPressed(int key)
    signal shiftNavigationKeyPressed(int key)

    function focusInput() {
        input.forceActiveFocus()
    }

    function blurInput() {
        input.focus = false
    }

    implicitWidth: 320
    implicitHeight: 36
    radius: height / 2
    color: AetherBridge.glassPillBg
    border.width: 1
    border.color: input.activeFocus ? AetherBridge.primary : AetherBridge.outline

    Behavior on border.color {
        ColorAnimation { duration: 160 }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 10
        spacing: 8

        Text {
            text: "\uf002"
            color: input.activeFocus ? AetherBridge.primary : AetherBridge.onSurfaceMuted
            font.pixelSize: 13
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            Text {
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left
                anchors.right: parent.right
                visible: input.text.length === 0
                text: searchBox.placeholderText
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 12
                elide: Text.ElideRight
            }

            TextInput {
                id: input
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left
                anchors.right: parent.right
                text: searchBox.text
                color: AetherBridge.onSurface
                selectionColor: AetherBridge.primary
                selectedTextColor: AetherBridge.surfaceColor
                font.pixelSize: 12
                clip: true

                onTextChanged: {
                    if (text !== searchBox.text) {
                        searchBox.queryEdited(text)
                    }
                }
                onAccepted: searchBox.accepted()
                Keys.onEscapePressed: searchBox.escapePressed()
                Keys.onUpPressed: function (event) {
                    event.accepted = true
                    if (event.modifiers & Qt.ShiftModifier) {
                        searchBox.shiftNavigationKeyPressed(Qt.Key_Up)
                    } else {
                        searchBox.navigationKeyPressed(Qt.Key_Up)
                    }
                }
                Keys.onDownPressed: function (event) {
                    event.accepted = true
                    if (event.modifiers & Qt.ShiftModifier) {
                        searchBox.shiftNavigationKeyPressed(Qt.Key_Down)
                    } else {
                        searchBox.navigationKeyPressed(Qt.Key_Down)
                    }
                }
                Keys.onLeftPressed: function (event) {
                    if (event.modifiers & Qt.ShiftModifier && input.text.length === 0) {
                        event.accepted = true
                        searchBox.shiftNavigationKeyPressed(Qt.Key_Left)
                    } else if (input.text.length === 0) {
                        event.accepted = true
                        searchBox.navigationKeyPressed(Qt.Key_Left)
                    } else {
                        event.accepted = false
                    }
                }
                Keys.onRightPressed: function (event) {
                    if (event.modifiers & Qt.ShiftModifier && input.text.length === 0) {
                        event.accepted = true
                        searchBox.shiftNavigationKeyPressed(Qt.Key_Right)
                    } else if (input.text.length === 0) {
                        event.accepted = true
                        searchBox.navigationKeyPressed(Qt.Key_Right)
                    } else {
                        event.accepted = false
                    }
                }
                Keys.onTabPressed: function (event) {
                    event.accepted = true
                    searchBox.navigationKeyPressed(Qt.Key_Tab)
                }
                Keys.onBacktabPressed: function (event) {
                    event.accepted = true
                    searchBox.shiftNavigationKeyPressed(Qt.Key_Backtab)
                }
                Keys.onDeletePressed: function (event) {
                    if (input.text.length === 0 || input.cursorPosition >= input.text.length) {
                        event.accepted = true
                        searchBox.navigationKeyPressed(Qt.Key_Delete)
                    } else {
                        event.accepted = false
                    }
                }
            }
        }

        Rectangle {
            visible: searchBox.text.length > 0
            implicitWidth: 20
            implicitHeight: 20
            radius: 10
            color: clearArea.containsMouse ? AetherBridge.primarySubtle : "transparent"

            Text {
                anchors.centerIn: parent
                text: "\uf00d"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
            }

            MouseArea {
                id: clearArea
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    searchBox.queryEdited("")
                    input.forceActiveFocus()
                }
            }
        }
    }
}

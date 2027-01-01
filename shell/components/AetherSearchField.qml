pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"

Rectangle {
    id: searchBox

    property string text: ""
    property string placeholderText: ""
    property int debounceMs: 45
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

    function flushPendingQuery() {
        if (queryDebounceTimer.running) {
            queryDebounceTimer.stop()
            if (input.text !== searchBox.text) {
                searchBox.queryEdited(input.text)
            }
        }
    }

    onTextChanged: {
        if (!queryDebounceTimer.running && input.text !== searchBox.text) {
            input.text = searchBox.text
        }
    }

    Component.onCompleted: {
        if (input.text !== searchBox.text) {
            input.text = searchBox.text
        }
    }

    Component.onDestruction: {
        queryDebounceTimer.stop()
    }

    Timer {
        id: queryDebounceTimer
        interval: Math.max(0, searchBox.debounceMs)
        repeat: false
        running: false
        onTriggered: {
            if (input.text !== searchBox.text) {
                searchBox.queryEdited(input.text)
            }
        }
    }

    implicitWidth: 320
    implicitHeight: 36
    radius: height / 2
    color: "transparent"
    border.width: 0

    AetherGlassCard {
        anchors.fill: parent
        cardRadius: Math.max(6, Math.round(searchBox.height / 2))
        padding: 0
        glowIntensity: "none"
        focusHighlightActive: input.activeFocus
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
                color: AetherBridge.onSurface
                selectionColor: AetherBridge.primary
                selectedTextColor: AetherBridge.surfaceColor
                font.pixelSize: 12
                clip: true

                onTextChanged: {
                    if (text === searchBox.text) {
                        queryDebounceTimer.stop()
                        return
                    }
                    if (text.length === 0 || searchBox.debounceMs <= 0) {
                        queryDebounceTimer.stop()
                        searchBox.queryEdited(text)
                    } else {
                        queryDebounceTimer.restart()
                    }
                }
                onAccepted: {
                    searchBox.flushPendingQuery()
                    searchBox.accepted()
                }
                Keys.onEscapePressed: {
                    queryDebounceTimer.stop()
                    searchBox.escapePressed()
                }
                Keys.onUpPressed: function (event) {
                    event.accepted = true
                    searchBox.flushPendingQuery()
                    if (event.modifiers & Qt.ShiftModifier) {
                        searchBox.shiftNavigationKeyPressed(Qt.Key_Up)
                    } else {
                        searchBox.navigationKeyPressed(Qt.Key_Up)
                    }
                }
                Keys.onDownPressed: function (event) {
                    event.accepted = true
                    searchBox.flushPendingQuery()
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
                    searchBox.flushPendingQuery()
                    searchBox.navigationKeyPressed(Qt.Key_Tab)
                }
                Keys.onBacktabPressed: function (event) {
                    event.accepted = true
                    searchBox.flushPendingQuery()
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
            visible: input.text.length > 0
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
                    queryDebounceTimer.stop()
                    input.text = ""
                    searchBox.queryEdited("")
                    input.forceActiveFocus()
                }
            }
        }
    }
}

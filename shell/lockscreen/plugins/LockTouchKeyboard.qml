pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

Rectangle {
    id: touchKb

    signal characterTyped(string ch)
    signal backspacePressed()
    signal submitPressed()

    required property color glassTop
    required property color glassBottom
    required property color glassBorder
    required property color surfaceText
    required property color primary
    required property int cardRadius

    property bool shiftActive: false
    property bool symbolsActive: false

    readonly property var alphaRows: [
        ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        ["a", "s", "d", "f", "g", "h", "j", "k", "l", "-"],
        ["z", "x", "c", "v", "b", "n", "m", ".", "_", "@"]
    ]
    readonly property var symbolRows: [
        ["!", "@", "#", "$", "%", "^", "&", "*", "(", ")"],
        ["+", "=", "[", "]", "{", "}", "|", "\\", "/", "?"],
        [":", ";", "\"", "'", "<", ">", ",", ".", "~", "`"],
        ["-", "_", "!", "?", "@", "#", "$", "%", "&", "*"]
    ]
    readonly property var activeRows: touchKb.symbolsActive ? touchKb.symbolRows : touchKb.alphaRows

    implicitWidth: 468
    implicitHeight: kbCol.implicitHeight + 22
    radius: Math.min(20, Math.max(12, touchKb.cardRadius))
    border.width: 1
    border.color: touchKb.glassBorder

    gradient: Gradient {
        GradientStop { position: 0.0; color: touchKb.glassTop }
        GradientStop { position: 1.0; color: touchKb.glassBottom }
    }

    ColumnLayout {
        id: kbCol
        anchors.fill: parent
        anchors.margins: 11
        spacing: 6

        Repeater {
            model: touchKb.activeRows

            RowLayout {
                id: keyRow
                required property var modelData
                Layout.fillWidth: true
                spacing: 5

                Repeater {
                    model: keyRow.modelData

                    Rectangle {
                        id: keyBtn
                        required property string modelData
                        readonly property string displayChar: (!touchKb.symbolsActive && touchKb.shiftActive)
                            ? keyBtn.modelData.toUpperCase()
                            : keyBtn.modelData

                        Layout.fillWidth: true
                        implicitHeight: 34
                        radius: 8
                        color: keyMa.pressed
                            ? Qt.rgba(touchKb.primary.r, touchKb.primary.g, touchKb.primary.b, 0.34)
                            : (keyMa.containsMouse
                                ? Qt.rgba(touchKb.primary.r, touchKb.primary.g, touchKb.primary.b, 0.16)
                                : Qt.rgba(touchKb.surfaceText.r, touchKb.surfaceText.g, touchKb.surfaceText.b, 0.08))
                        border.width: 1
                        border.color: touchKb.glassBorder

                        Text {
                            anchors.centerIn: parent
                            text: keyBtn.displayChar
                            color: touchKb.surfaceText
                            font.pixelSize: 13
                            font.weight: Font.Medium
                        }

                        MouseArea {
                            id: keyMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: touchKb.characterTyped(keyBtn.displayChar)
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Rectangle {
                Layout.preferredWidth: 74
                implicitHeight: 34
                radius: 8
                color: touchKb.shiftActive
                    ? Qt.rgba(touchKb.primary.r, touchKb.primary.g, touchKb.primary.b, 0.28)
                    : Qt.rgba(touchKb.surfaceText.r, touchKb.surfaceText.g, touchKb.surfaceText.b, 0.08)
                border.width: 1
                border.color: touchKb.shiftActive ? touchKb.primary : touchKb.glassBorder

                Text {
                    anchors.centerIn: parent
                    text: "SHIFT"
                    color: touchKb.surfaceText
                    font.pixelSize: 11
                    font.weight: Font.Bold
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: touchKb.shiftActive = !touchKb.shiftActive
                }
            }

            Rectangle {
                Layout.preferredWidth: 64
                implicitHeight: 34
                radius: 8
                color: touchKb.symbolsActive
                    ? Qt.rgba(touchKb.primary.r, touchKb.primary.g, touchKb.primary.b, 0.28)
                    : Qt.rgba(touchKb.surfaceText.r, touchKb.surfaceText.g, touchKb.surfaceText.b, 0.08)
                border.width: 1
                border.color: touchKb.symbolsActive ? touchKb.primary : touchKb.glassBorder

                Text {
                    anchors.centerIn: parent
                    text: touchKb.symbolsActive ? "ABC" : "#+="
                    color: touchKb.surfaceText
                    font.pixelSize: 11
                    font.weight: Font.Bold
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: touchKb.symbolsActive = !touchKb.symbolsActive
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 34
                radius: 8
                color: Qt.rgba(touchKb.surfaceText.r, touchKb.surfaceText.g, touchKb.surfaceText.b, 0.08)
                border.width: 1
                border.color: touchKb.glassBorder

                Text {
                    anchors.centerIn: parent
                    text: "SPACE"
                    color: touchKb.surfaceText
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: touchKb.characterTyped(" ")
                }
            }

            Rectangle {
                Layout.preferredWidth: 66
                implicitHeight: 34
                radius: 8
                color: Qt.rgba(touchKb.surfaceText.r, touchKb.surfaceText.g, touchKb.surfaceText.b, 0.08)
                border.width: 1
                border.color: touchKb.glassBorder

                Text {
                    anchors.centerIn: parent
                    text: "\uf55a"
                    color: touchKb.surfaceText
                    font.pixelSize: 13
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: touchKb.backspacePressed()
                }
            }

            Rectangle {
                Layout.preferredWidth: 74
                implicitHeight: 34
                radius: 8
                color: Qt.rgba(touchKb.primary.r, touchKb.primary.g, touchKb.primary.b, 0.28)
                border.width: 1
                border.color: touchKb.primary

                Text {
                    anchors.centerIn: parent
                    text: "\uf061"
                    color: touchKb.surfaceText
                    font.pixelSize: 13
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: touchKb.submitPressed()
                }
            }
        }
    }
}

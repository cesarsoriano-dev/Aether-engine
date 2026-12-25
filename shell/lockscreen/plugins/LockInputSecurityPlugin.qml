pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

RowLayout {
    id: inputSecRoot

    signal cycleLayoutRequested()
    signal toggleTouchKeyboardRequested()

    required property string keyboardLayout
    required property bool capsLockOn
    required property bool numLockOn
    required property int failedAttempts
    required property string failedAttemptsText
    required property bool touchKeyboardOpen
    property bool fingerprintAvailable: false
    property bool fido2Available: false
    property string fingerprintLabel: ""
    property string fido2Label: ""
    required property color pillBg
    required property color glassBorder
    required property color surfaceText
    required property color mutedText
    required property color primary
    required property color warningColor
    required property color dangerColor

    spacing: 8

    Rectangle {
        visible: inputSecRoot.fingerprintAvailable
        implicitWidth: fpRow.implicitWidth + 18
        implicitHeight: 34
        radius: 17
        color: inputSecRoot.pillBg
        border.width: 1
        border.color: Qt.rgba(inputSecRoot.primary.r, inputSecRoot.primary.g, inputSecRoot.primary.b, 0.45)

        RowLayout {
            id: fpRow
            anchors.centerIn: parent
            spacing: 6

            Text {
                text: "\uf577"
                color: inputSecRoot.primary
                font.pixelSize: 12
            }

            Text {
                visible: inputSecRoot.fingerprintLabel.length > 0
                text: inputSecRoot.fingerprintLabel
                color: inputSecRoot.surfaceText
                font.pixelSize: 10
                font.weight: Font.DemiBold
            }
        }
    }

    Rectangle {
        visible: inputSecRoot.fido2Available
        implicitWidth: fidoRow.implicitWidth + 18
        implicitHeight: 34
        radius: 17
        color: inputSecRoot.pillBg
        border.width: 1
        border.color: Qt.rgba(inputSecRoot.primary.r, inputSecRoot.primary.g, inputSecRoot.primary.b, 0.45)

        RowLayout {
            id: fidoRow
            anchors.centerIn: parent
            spacing: 6

            Text {
                text: "\uf084"
                color: inputSecRoot.primary
                font.pixelSize: 11
            }

            Text {
                visible: inputSecRoot.fido2Label.length > 0
                text: inputSecRoot.fido2Label
                color: inputSecRoot.surfaceText
                font.pixelSize: 10
                font.weight: Font.DemiBold
            }
        }
    }

    Rectangle {
        visible: inputSecRoot.failedAttempts > 0
        implicitWidth: failRow.implicitWidth + 20
        implicitHeight: 34
        radius: 17
        color: Qt.rgba(inputSecRoot.dangerColor.r, inputSecRoot.dangerColor.g, inputSecRoot.dangerColor.b, 0.16)
        border.width: 1
        border.color: Qt.rgba(inputSecRoot.dangerColor.r, inputSecRoot.dangerColor.g, inputSecRoot.dangerColor.b, 0.52)

        RowLayout {
            id: failRow
            anchors.centerIn: parent
            spacing: 6

            Text {
                text: "\uf071"
                color: inputSecRoot.dangerColor
                font.pixelSize: 11
            }

            Text {
                text: inputSecRoot.failedAttemptsText
                color: inputSecRoot.surfaceText
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }
    }

    Rectangle {
        visible: inputSecRoot.capsLockOn
        implicitWidth: capsLabel.implicitWidth + 18
        implicitHeight: 34
        radius: 17
        color: Qt.rgba(inputSecRoot.warningColor.r, inputSecRoot.warningColor.g, inputSecRoot.warningColor.b, 0.18)
        border.width: 1
        border.color: Qt.rgba(inputSecRoot.warningColor.r, inputSecRoot.warningColor.g, inputSecRoot.warningColor.b, 0.58)

        Text {
            id: capsLabel
            anchors.centerIn: parent
            text: "CAPS"
            color: inputSecRoot.warningColor
            font.pixelSize: 11
            font.weight: Font.Bold
            font.letterSpacing: 1.0
        }
    }

    Rectangle {
        visible: inputSecRoot.numLockOn
        implicitWidth: numLabel.implicitWidth + 16
        implicitHeight: 34
        radius: 17
        color: inputSecRoot.pillBg
        border.width: 1
        border.color: inputSecRoot.glassBorder

        Text {
            id: numLabel
            anchors.centerIn: parent
            text: "NUM"
            color: inputSecRoot.mutedText
            font.pixelSize: 10
            font.weight: Font.DemiBold
            font.letterSpacing: 0.8
        }
    }

    Rectangle {
        implicitWidth: layoutRow.implicitWidth + 22
        implicitHeight: 34
        radius: 17
        color: layoutMa.containsMouse
            ? Qt.rgba(inputSecRoot.primary.r, inputSecRoot.primary.g, inputSecRoot.primary.b, 0.22)
            : inputSecRoot.pillBg
        border.width: 1
        border.color: layoutMa.containsMouse ? inputSecRoot.primary : inputSecRoot.glassBorder

        RowLayout {
            id: layoutRow
            anchors.centerIn: parent
            spacing: 6

            Text {
                text: "\uf11c"
                color: inputSecRoot.primary
                font.pixelSize: 12
            }

            Text {
                text: String(inputSecRoot.keyboardLayout || "us").toUpperCase()
                color: inputSecRoot.surfaceText
                font.pixelSize: 11
                font.weight: Font.Bold
                font.letterSpacing: 0.8
            }
        }

        MouseArea {
            id: layoutMa
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: inputSecRoot.cycleLayoutRequested()
        }
    }

    Rectangle {
        implicitWidth: 34
        implicitHeight: 34
        radius: 17
        color: inputSecRoot.touchKeyboardOpen || kbMa.containsMouse
            ? Qt.rgba(inputSecRoot.primary.r, inputSecRoot.primary.g, inputSecRoot.primary.b, 0.24)
            : inputSecRoot.pillBg
        border.width: 1
        border.color: inputSecRoot.touchKeyboardOpen ? inputSecRoot.primary : inputSecRoot.glassBorder

        Text {
            anchors.centerIn: parent
            text: "\uf11c"
            color: inputSecRoot.touchKeyboardOpen ? inputSecRoot.primary : inputSecRoot.surfaceText
            font.pixelSize: 13
        }

        MouseArea {
            id: kbMa
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: inputSecRoot.toggleTouchKeyboardRequested()
        }
    }
}

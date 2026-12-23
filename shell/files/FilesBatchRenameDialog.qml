pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

Item {
    id: renameLayer

    property bool open: false
    property string dirPath: ""
    property var targetPaths: []
    property var preview: null
    property bool caseSensitive: false
    property color safeAccent: AetherBridge.accentLabel
    property int cardRadius: AetherBridge.isPixelArtTheme ? 4 : Math.max(10, AetherBridge.effectiveRounding)
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 7

    readonly property real primaryLum: 0.2126 * AetherBridge.primary.r + 0.7152 * AetherBridge.primary.g + 0.0722 * AetherBridge.primary.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property real textLum: 0.2126 * AetherBridge.onSurface.r + 0.7152 * AetherBridge.onSurface.g + 0.0722 * AetherBridge.onSurface.b
    readonly property color checkBg: Math.abs(renameLayer.primaryLum - renameLayer.surfaceLum) < 0.24 ? AetherBridge.onSurface : AetherBridge.primary
    readonly property real checkBgLum: 0.2126 * renameLayer.checkBg.r + 0.7152 * renameLayer.checkBg.g + 0.0722 * renameLayer.checkBg.b
    readonly property color checkFg: Math.abs(renameLayer.checkBgLum - renameLayer.textLum) >= Math.abs(renameLayer.checkBgLum - renameLayer.surfaceLum) ? AetherBridge.onSurface : AetherBridge.surfaceColor

    signal previewRequested(var spec)
    signal applyRequested(var spec)
    signal closed()

    function currentSpec() {
        return {
            dir: renameLayer.dirPath,
            paths: renameLayer.targetPaths,
            find: findField.text,
            replace: replaceField.text,
            prefix: prefixField.text,
            suffix: suffixField.text,
            start_index: Math.max(0, Math.round(Number(startIdxField.text || 1))),
            pad_width: Math.max(0, Math.min(8, Math.round(Number(padField.text || 0)))),
            case_sensitive: renameLayer.caseSensitive
        }
    }

    function requestPreviewNow() {
        if (renameLayer.open && renameLayer.targetPaths.length > 0) {
            renameLayer.previewRequested(renameLayer.currentSpec())
        }
    }

    visible: renameLayer.open
    anchors.fill: parent
    z: 54
    focus: renameLayer.open
    Keys.onEscapePressed: renameLayer.closed()

    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(
            AetherBridge.surfaceContainerColor.r,
            AetherBridge.surfaceContainerColor.g,
            AetherBridge.surfaceContainerColor.b,
            0.56
        )
        MouseArea {
            anchors.fill: parent
            onClicked: renameLayer.closed()
        }
    }

    AetherGlassCard {
        width: Math.min(620, Math.max(380, renameLayer.width - 48))
        implicitHeight: Math.min(renameLayer.height - 48, col.implicitHeight + 28)
        anchors.centerIn: parent
        cardRadius: renameLayer.cardRadius
        padding: 14
        popoverSurface: true
        showGlow: true

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: {}
        }

        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                AetherIconLabel {
                    icon: "\uf304"
                    text: AetherI18n.t("files_batch_rename_title") + " (" + String(renameLayer.targetPaths.length) + ")"
                    iconColor: renameLayer.safeAccent
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }
                AetherButton {
                    implicitWidth: 26; implicitHeight: 26; horizontalPadding: 3; variant: "ghost"
                    icon: "\uf00d"
                    onClicked: renameLayer.closed()
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 8
                rowSpacing: 6

                Rectangle {
                    Layout.fillWidth: true; implicitHeight: 30; radius: renameLayer.rowRadius
                    color: AetherBridge.surfaceContainer; border.width: 1
                    border.color: findField.activeFocus ? renameLayer.safeAccent : AetherBridge.outline
                    Controls.TextField {
                        id: findField; anchors.fill: parent; anchors.leftMargin: 8; anchors.rightMargin: 8
                        placeholderText: AetherI18n.t("files_br_find_ph")
                        color: AetherBridge.onSurface; placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11; background: null
                        onTextChanged: renameLayer.requestPreviewNow()
                    }
                }
                Rectangle {
                    Layout.fillWidth: true; implicitHeight: 30; radius: renameLayer.rowRadius
                    color: AetherBridge.surfaceContainer; border.width: 1
                    border.color: replaceField.activeFocus ? renameLayer.safeAccent : AetherBridge.outline
                    Controls.TextField {
                        id: replaceField; anchors.fill: parent; anchors.leftMargin: 8; anchors.rightMargin: 8
                        placeholderText: AetherI18n.t("files_br_replace_ph")
                        color: AetherBridge.onSurface; placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11; background: null
                        onTextChanged: renameLayer.requestPreviewNow()
                    }
                }
                Rectangle {
                    Layout.fillWidth: true; implicitHeight: 30; radius: renameLayer.rowRadius
                    color: AetherBridge.surfaceContainer; border.width: 1
                    border.color: prefixField.activeFocus ? renameLayer.safeAccent : AetherBridge.outline
                    Controls.TextField {
                        id: prefixField; anchors.fill: parent; anchors.leftMargin: 8; anchors.rightMargin: 8
                        placeholderText: AetherI18n.t("files_br_prefix_ph")
                        color: AetherBridge.onSurface; placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11; background: null
                        onTextChanged: renameLayer.requestPreviewNow()
                    }
                }
                Rectangle {
                    Layout.fillWidth: true; implicitHeight: 30; radius: renameLayer.rowRadius
                    color: AetherBridge.surfaceContainer; border.width: 1
                    border.color: suffixField.activeFocus ? renameLayer.safeAccent : AetherBridge.outline
                    Controls.TextField {
                        id: suffixField; anchors.fill: parent; anchors.leftMargin: 8; anchors.rightMargin: 8
                        placeholderText: AetherI18n.t("files_br_suffix_ph")
                        color: AetherBridge.onSurface; placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11; background: null
                        onTextChanged: renameLayer.requestPreviewNow()
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text { text: AetherI18n.t("files_br_start"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                Rectangle {
                    Layout.preferredWidth: 56; implicitHeight: 28; radius: renameLayer.rowRadius
                    color: AetherBridge.surfaceContainer; border.width: 1; border.color: AetherBridge.outline
                    Controls.TextField {
                        id: startIdxField; anchors.fill: parent; anchors.leftMargin: 6; anchors.rightMargin: 6
                        text: "1"; color: AetherBridge.onSurface; font.pixelSize: 11; background: null
                        onTextChanged: renameLayer.requestPreviewNow()
                    }
                }

                Text { text: AetherI18n.t("files_br_pad"); color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                Rectangle {
                    Layout.preferredWidth: 56; implicitHeight: 28; radius: renameLayer.rowRadius
                    color: AetherBridge.surfaceContainer; border.width: 1; border.color: AetherBridge.outline
                    Controls.TextField {
                        id: padField; anchors.fill: parent; anchors.leftMargin: 6; anchors.rightMargin: 6
                        text: "0"; color: AetherBridge.onSurface; font.pixelSize: 11; background: null
                        onTextChanged: renameLayer.requestPreviewNow()
                    }
                }

                Item { Layout.fillWidth: true }

                Item {
                    implicitWidth: caseRow.implicitWidth + 4
                    implicitHeight: 26
                    RowLayout {
                        id: caseRow
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6
                        Rectangle {
                            implicitWidth: 15; implicitHeight: 15
                            radius: AetherBridge.isPixelArtTheme ? 2 : 4
                            color: renameLayer.caseSensitive ? renameLayer.checkBg : Qt.rgba(0, 0, 0, 0)
                            border.width: 1
                            border.color: renameLayer.caseSensitive
                                ? renameLayer.checkBg
                                : Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.55)
                            Text {
                                anchors.centerIn: parent
                                visible: renameLayer.caseSensitive
                                text: "\uf00c"
                                font.pixelSize: 9
                                color: renameLayer.checkFg
                            }
                        }
                        Text { text: AetherI18n.t("files_br_case"); color: AetherBridge.onSurface; font.pixelSize: 10 }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            renameLayer.caseSensitive = !renameLayer.caseSensitive
                            renameLayer.requestPreviewNow()
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 180
                radius: renameLayer.rowRadius
                color: AetherBridge.surfaceContainer
                border.width: 1
                border.color: AetherBridge.outline
                clip: true

                ListView {
                    anchors.fill: parent
                    anchors.margins: 6
                    spacing: 3
                    model: renameLayer.preview && Array.isArray(renameLayer.preview.entries) ? renameLayer.preview.entries : []

                    delegate: RowLayout {
                        id: pRow
                        required property var modelData
                        width: ListView.view.width
                        height: 24
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideMiddle
                            text: String(pRow.modelData.old_name || "")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                        }
                        Text { text: "→"; color: AetherBridge.onSurfaceMuted; font.pixelSize: 10 }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideMiddle
                            text: pRow.modelData.error
                                ? (String(pRow.modelData.new_name || "") + " (" + String(pRow.modelData.error) + ")")
                                : String(pRow.modelData.new_name || "")
                            color: pRow.modelData.has_conflict ? AetherBridge.dangerColor : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: pRow.modelData.new_name !== pRow.modelData.old_name
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                AetherButton {
                    implicitHeight: 30; fontSize: 11; variant: "ghost"
                    text: AetherI18n.t("files_cancel")
                    onClicked: renameLayer.closed()
                }
                AetherButton {
                    implicitHeight: 30; fontSize: 11; variant: "primary"
                    text: AetherI18n.t("files_apply")
                    enabledState: Boolean(renameLayer.preview && renameLayer.preview.can_apply)
                    onClicked: renameLayer.applyRequested(renameLayer.currentSpec())
                }
            }
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: appsStep

    property var selectedFileManager: ({ kind: "aether_files" })
    property var selectedTerminal: ({ kind: "auto" })
    property bool registerXdgMime: false
    property color safeAccent: AetherBridge.accentLabel
    property color safeAccentSubtle: Qt.rgba(AetherBridge.accentLabel.r, AetherBridge.accentLabel.g, AetherBridge.accentLabel.b, 0.14)
    property color accentBadgeBg: AetherBridge.primary
    property color accentBadgeFg: AetherBridge.surfaceColor
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8

    signal fileManagerChanged(var fmObj)
    signal terminalChanged(var termObj)
    signal registerMimeToggled(bool checked)

    readonly property bool isNativeSelected: !appsStep.selectedFileManager || appsStep.selectedFileManager.kind === "aether_files"
    readonly property string selectedExtId: (appsStep.selectedFileManager && appsStep.selectedFileManager.kind === "external")
        ? String(appsStep.selectedFileManager.desktop_id || "")
        : ""
    readonly property var detectedFileManagers: (AetherBridge.welcomeCapabilities && AetherBridge.welcomeCapabilities.file_managers)
        ? AetherBridge.welcomeCapabilities.file_managers
        : []
    readonly property var detectedTerminals: (AetherBridge.welcomeCapabilities && AetherBridge.welcomeCapabilities.terminals)
        ? AetherBridge.welcomeCapabilities.terminals
        : []
    readonly property string selectedTermCmd: (appsStep.selectedTerminal && appsStep.selectedTerminal.kind === "command")
        ? String(appsStep.selectedTerminal.command || "")
        : ""

    spacing: 12

    Text {
        Layout.fillWidth: true
        text: AetherI18n.t("welcome.apps_heading")
        font.pixelSize: 17
        font.bold: true
        color: AetherBridge.onSurface
    }

    Text {
        Layout.fillWidth: true
        text: AetherI18n.t("welcome.apps_subtitle")
        font.pixelSize: 12
        color: AetherBridge.onSurfaceMuted
        wrapMode: Text.WordWrap
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 10

        AetherGlassCard {
            Layout.fillWidth: true
            Layout.fillHeight: true
            implicitHeight: nativeCol.implicitHeight + 24
            interactive: true
            active: appsStep.isNativeSelected
            cardRadius: appsStep.rowRadius
            padding: 12
            onClicked: appsStep.fileManagerChanged({ kind: "aether_files" })

            ColumnLayout {
                id: nativeCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: "\uf07c"
                        color: appsStep.safeAccent
                        font.pixelSize: 14
                    }

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("welcome.fm_native_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                        elide: Text.ElideRight
                    }

                    Rectangle {
                        implicitHeight: 20
                        implicitWidth: recTxt.implicitWidth + 10
                        radius: Math.max(2, appsStep.rowRadius - 3)
                        color: appsStep.accentBadgeBg
                        Text {
                            id: recTxt
                            anchors.centerIn: parent
                            text: AetherI18n.t("welcome.recommended_tag")
                            color: appsStep.accentBadgeFg
                            font.pixelSize: 9
                            font.bold: true
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.fm_native_desc")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.fm_native_features")
                    color: AetherBridge.onSurface
                    font.pixelSize: 10
                    wrapMode: Text.WordWrap
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            Layout.fillHeight: true
            implicitHeight: extCol.implicitHeight + 24
            active: !appsStep.isNativeSelected
            cardRadius: appsStep.rowRadius
            padding: 12

            ColumnLayout {
                id: extCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: "\uf08e"
                        color: appsStep.safeAccent
                        font.pixelSize: 14
                    }

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("welcome.fm_external_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 13
                        font.bold: true
                        elide: Text.ElideRight
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: appsStep.detectedFileManagers.length > 0
                        ? AetherI18n.t("welcome.fm_external_desc")
                        : AetherI18n.t("welcome.fm_external_none")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: appsStep.detectedFileManagers

                        delegate: AetherButton {
                            id: extBtn
                            required property var modelData
                            readonly property string did: String(modelData && modelData.desktop_id ? modelData.desktop_id : "")
                            readonly property string dname: String(modelData && modelData.name ? modelData.name : did)
                            implicitHeight: 28
                            fontSize: 11
                            icon: "\uf07b"
                            text: extBtn.dname
                            active: !appsStep.isNativeSelected && appsStep.selectedExtId === extBtn.did
                            onClicked: appsStep.fileManagerChanged({
                                kind: "external",
                                desktop_id: extBtn.did,
                                name: extBtn.dname
                            })
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        visible: appsStep.isNativeSelected
        Layout.fillWidth: true
        implicitHeight: mimeRow.implicitHeight + 14
        radius: appsStep.rowRadius
        color: AetherBridge.surfaceContainer
        border.width: 1
        border.color: appsStep.registerXdgMime ? appsStep.safeAccent : AetherBridge.outline

        RowLayout {
            id: mimeRow
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 10
            anchors.rightMargin: 10
            spacing: 10

            Item {
                implicitWidth: 18
                implicitHeight: 18

                Rectangle {
                    anchors.centerIn: parent
                    implicitWidth: 16
                    implicitHeight: 16
                    radius: AetherBridge.isPixelArtTheme ? 2 : 4
                    color: appsStep.registerXdgMime ? appsStep.accentBadgeBg : Qt.rgba(0, 0, 0, 0)
                    border.width: 1
                    border.color: appsStep.registerXdgMime ? appsStep.accentBadgeBg : AetherBridge.onSurfaceMuted

                    Text {
                        anchors.centerIn: parent
                        visible: appsStep.registerXdgMime
                        text: "\uf00c"
                        font.pixelSize: 9
                        color: appsStep.accentBadgeFg
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: appsStep.registerMimeToggled(!appsStep.registerXdgMime)
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.xdg_mime_optin")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                    wrapMode: Text.WordWrap
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.xdg_mime_note")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    wrapMode: Text.WordWrap
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: termCol.implicitHeight + 22
        cardRadius: appsStep.rowRadius
        padding: 12

        ColumnLayout {
            id: termCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 8

            AetherIconLabel {
                icon: "\uf120"
                text: AetherI18n.t("welcome.terminal_heading")
                iconColor: appsStep.safeAccent
                textColor: AetherBridge.onSurface
                iconSize: 12
                fontSize: 12
                bold: true
            }

            Flow {
                Layout.fillWidth: true
                spacing: 6

                AetherButton {
                    implicitHeight: 28
                    fontSize: 11
                    text: AetherI18n.t("regional_auto")
                    active: appsStep.selectedTermCmd.length === 0
                    onClicked: appsStep.terminalChanged({ kind: "auto" })
                }

                Repeater {
                    model: appsStep.detectedTerminals

                    delegate: AetherButton {
                        id: termChip
                        required property var modelData
                        readonly property string cmd: String(modelData || "")
                        implicitHeight: 28
                        fontSize: 11
                        icon: "\uf120"
                        text: termChip.cmd
                        active: appsStep.selectedTermCmd === termChip.cmd
                        onClicked: appsStep.terminalChanged({ kind: "command", command: termChip.cmd })
                    }
                }
            }
        }
    }

    Text {
        Layout.fillWidth: true
        text: AetherI18n.t("welcome.fm_reassurance")
        color: AetherBridge.onSurfaceMuted
        font.pixelSize: 10
        wrapMode: Text.WordWrap
    }
}

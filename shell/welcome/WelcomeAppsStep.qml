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
    property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 10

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

    spacing: 16

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.apps_heading")
            font.pixelSize: 18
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
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 12

        AetherGlassCard {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 158
            implicitHeight: nativeCol.implicitHeight + 30
            interactive: true
            active: appsStep.isNativeSelected
            cardRadius: appsStep.rowRadius
            padding: 15
            onClicked: appsStep.fileManagerChanged({ kind: "aether_files" })

            ColumnLayout {
                id: nativeCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 34
                        radius: Math.max(4, appsStep.rowRadius - 2)
                        color: appsStep.isNativeSelected ? appsStep.accentBadgeBg : appsStep.safeAccentSubtle

                        Text {
                            anchors.centerIn: parent
                            text: "\uf07c"
                            color: appsStep.isNativeSelected ? appsStep.accentBadgeFg : appsStep.safeAccent
                            font.pixelSize: 15
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("welcome.fm_native_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 14
                        font.bold: true
                        elide: Text.ElideRight
                    }

                    Rectangle {
                        implicitHeight: 22
                        implicitWidth: recTxt.implicitWidth + 12
                        radius: Math.max(3, appsStep.rowRadius - 3)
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
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.fm_native_features")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 158
            implicitHeight: extCol.implicitHeight + 30
            active: !appsStep.isNativeSelected
            cardRadius: appsStep.rowRadius
            padding: 15

            ColumnLayout {
                id: extCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 34
                        radius: Math.max(4, appsStep.rowRadius - 2)
                        color: !appsStep.isNativeSelected ? appsStep.accentBadgeBg : appsStep.safeAccentSubtle

                        Text {
                            anchors.centerIn: parent
                            text: "\uf08e"
                            color: !appsStep.isNativeSelected ? appsStep.accentBadgeFg : appsStep.safeAccent
                            font.pixelSize: 14
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("welcome.fm_external_title")
                        color: AetherBridge.onSurface
                        font.pixelSize: 14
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
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: 8

                    Repeater {
                        model: appsStep.detectedFileManagers

                        delegate: AetherButton {
                            id: extBtn
                            required property var modelData
                            readonly property string did: String(modelData && modelData.desktop_id ? modelData.desktop_id : "")
                            readonly property string dname: String(modelData && modelData.name ? modelData.name : did)
                            implicitHeight: 32
                            horizontalPadding: 12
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
        implicitHeight: mimeRow.implicitHeight + 20
        radius: appsStep.rowRadius
        color: AetherBridge.surfaceContainer
        border.width: 1
        border.color: appsStep.registerXdgMime ? appsStep.safeAccent : AetherBridge.outline

        RowLayout {
            id: mimeRow
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            anchors.leftMargin: 14
            anchors.rightMargin: 14
            spacing: 12

            Item {
                implicitWidth: 20
                implicitHeight: 20

                Rectangle {
                    anchors.centerIn: parent
                    implicitWidth: 18
                    implicitHeight: 18
                    radius: AetherBridge.isPixelArtTheme ? 2 : 5
                    color: appsStep.registerXdgMime ? appsStep.accentBadgeBg : Qt.rgba(0, 0, 0, 0)
                    border.width: 1
                    border.color: appsStep.registerXdgMime ? appsStep.accentBadgeBg : AetherBridge.onSurfaceMuted

                    Text {
                        anchors.centerIn: parent
                        visible: appsStep.registerXdgMime
                        text: "\uf00c"
                        font.pixelSize: 10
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
                    font.pixelSize: 12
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
        implicitHeight: termCol.implicitHeight + 28
        cardRadius: appsStep.rowRadius
        padding: 14

        ColumnLayout {
            id: termCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf120"
                text: AetherI18n.t("welcome.terminal_heading")
                iconColor: appsStep.safeAccent
                textColor: AetherBridge.onSurface
                iconSize: 13
                fontSize: 13
                bold: true
            }

            Flow {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    implicitHeight: 32
                    horizontalPadding: 14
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
                        implicitHeight: 32
                        horizontalPadding: 14
                        fontSize: 11
                        icon: "\uf120"
                        text: termChip.cmd
                        active: appsStep.selectedTermCmd === termChip.cmd
                        onClicked: appsStep.terminalChanged({ kind: "command", command: termChip.cmd })
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: Qt.rgba(AetherBridge.outline.r, AetherBridge.outline.g, AetherBridge.outline.b, 0.5)
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Component.onCompleted: AetherBridge.requestGetTerminalFetchHookStatus()

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("terminal_fetch.welcome_optin")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("terminal_fetch.welcome_hint")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        wrapMode: Text.WordWrap
                    }
                }

                AetherSwitch {
                    checked: Boolean(AetherBridge.terminalFetchHookStatus && AetherBridge.terminalFetchHookStatus.active_installed)
                    enabledState: !AetherBridge.terminalFetchHookBusy
                    onToggled: function (nextVal) {
                        AetherBridge.requestSetTerminalFetchHook(nextVal, "auto")
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Text {
            text: "\uf05a"
            color: appsStep.safeAccent
            font.pixelSize: 11
        }

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("welcome.fm_reassurance")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 11
            wrapMode: Text.WordWrap
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import "../bridge"
import "../components"

Window {
    id: inspectorWindow

    signal closeRequested()

    width: 500
    height: 356
    visible: true
    title: "Aether Dev Inspector"
    color: AetherBridge.surfaceColor

    onClosing: {
        inspectorWindow.releaseResources()
        inspectorWindow.closeRequested()
    }

    ColumnLayout {
        LayoutMirroring.enabled: AetherBridge.isRtl
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        anchors.margins: 18
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            AetherLogo { size: 30 }

            Text {
                text: "Aether Engine v2.1 — Live Inspector"
                color: AetherBridge.onSurface
                font.pixelSize: 16
                font.bold: true
            }
        }

        AetherGlassCard {
            Layout.fillWidth: true
            implicitHeight: 204

            ColumnLayout {
                anchors.fill: parent
                spacing: 8

                Text {
                    text: "IPC Connected: " + (AetherBridge.connected ? "Yes" : "Disconnected")
                    color: AetherBridge.primary
                    font.bold: true
                    font.pixelSize: 12
                }

                Text {
                    text: "Active Theme: " + AetherBridge.activeTheme + " (" + AetherBridge.themeMode + ")"
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                }

                Text {
                    text: "State Revision: " + AetherBridge.stateRevision
                        + "  ·  Workspace: " + AetherBridge.activeWorkspace
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                }

                Text {
                    text: "Active Window: " + (AetherBridge.activeWindowClass || "(none)")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 12
                }

                Text {
                    text: "UI Language: " + AetherBridge.uiLanguage.toUpperCase()
                        + "  ·  External Widgets: " + Object.keys(AetherBridge.externalWidgets).length
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                }
            }
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.fillWidth: true

            AetherButton {
                icon: "\uf021"
                text: "Refresh Snapshot"
                variant: "primary"
                onClicked: AetherBridge.requestFullSnapshot()
            }

            Item { Layout.fillWidth: true }

            AetherButton {
                text: AetherI18n.t("close")
                onClicked: inspectorWindow.close()
            }
        }
    }
}

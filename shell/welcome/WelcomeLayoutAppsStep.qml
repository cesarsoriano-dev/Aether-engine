pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: layoutStep

    spacing: 14

    property bool syncTriggered: false

    readonly property int linkedCount: {
        const list = AetherBridge.appIntegrations || []
        let linked = 0
        for (let i = 0; i < list.length; i++) {
            if (list[i] && String(list[i].status || "") === "installed_and_linked") {
                linked += 1
            }
        }
        return linked
    }

    readonly property int totalIntegrations: (AetherBridge.appIntegrations || []).length

    Text {
        Layout.fillWidth: true
        text: AetherI18n.t("welcome.layout_heading")
        font.pixelSize: 18
        font.bold: true
        color: AetherBridge.onSurface
    }

    Text {
        Layout.fillWidth: true
        text: AetherI18n.t("welcome.layout_subtitle")
        font.pixelSize: 13
        color: AetherBridge.onSurfaceMuted
        wrapMode: Text.WordWrap
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 96
        padding: 14

        ColumnLayout {
            anchors.fill: parent
            spacing: 8

            Text {
                text: AetherI18n.t("welcome.bar_position_label")
                font.pixelSize: 13
                font.bold: true
                color: AetherBridge.onSurface
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.bar_top")
                    active: AetherBridge.barPosition === "top"
                    onClicked: AetherBridge.requestSetBarPosition("top")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.bar_left")
                    active: AetherBridge.barPosition === "left"
                    onClicked: AetherBridge.requestSetBarPosition("left")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.bar_right")
                    active: AetherBridge.barPosition === "right"
                    onClicked: AetherBridge.requestSetBarPosition("right")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 96
        padding: 14

        ColumnLayout {
            anchors.fill: parent
            spacing: 8

            Text {
                text: AetherI18n.t("welcome.dock_mode_label")
                font.pixelSize: 13
                font.bold: true
                color: AetherBridge.onSurface
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.dock_always")
                    active: AetherBridge.dockMode === "always_visible"
                    onClicked: AetherBridge.requestSetDockMode("always_visible")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.dock_intellihide")
                    active: AetherBridge.dockMode === "intelli_hide"
                    onClicked: AetherBridge.requestSetDockMode("intelli_hide")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.dock_disabled")
                    active: AetherBridge.dockMode === "disabled"
                    onClicked: AetherBridge.requestSetDockMode("disabled")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 112
        padding: 14

        RowLayout {
            anchors.fill: parent
            spacing: 14

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Text {
                    text: AetherI18n.t("welcome.apps_sync_title")
                    font.pixelSize: 13
                    font.bold: true
                    color: AetherBridge.onSurface
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("welcome.apps_sync_backup_note")
                    font.pixelSize: 12
                    color: AetherBridge.onSurfaceMuted
                    wrapMode: Text.WordWrap
                }

                Text {
                    text: layoutStep.linkedCount + " / " + layoutStep.totalIntegrations + " " + AetherI18n.t("welcome.apps_linked_suffix")
                    font.pixelSize: 11
                    color: AetherBridge.primary
                }
            }

            AetherButton {
                variant: "primary"
                text: layoutStep.syncTriggered
                    ? AetherI18n.t("welcome.apps_sync_done")
                    : AetherI18n.t("welcome.apps_sync_action")
                onClicked: {
                    layoutStep.syncTriggered = true
                    AetherBridge.requestSyncAppIntegrations()
                }
            }
        }
    }

    Item {
        Layout.fillHeight: true
    }
}

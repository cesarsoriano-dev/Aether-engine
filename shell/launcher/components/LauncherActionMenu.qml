pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

Rectangle {
    id: menu

    property var targetEntry: null
    property bool isFavorite: false
    property bool showExpandAction: false
    property bool menuOpen: false

    signal launchRequested(var entry)
    signal toggleFavoriteRequested(string desktopId)
    signal expandRequested()
    signal dismissed()

    visible: menu.menuOpen && menu.targetEntry !== null
    implicitWidth: 210
    implicitHeight: menuCol.implicitHeight + 12
    radius: Math.max(10, Math.min(14, AetherBridge.geometryRounding))
    color: AetherBridge.glassPopoverBottom
    border.width: 1
    border.color: AetherBridge.outline
    z: 40

    ColumnLayout {
        id: menuCol
        anchors.fill: parent
        anchors.margins: 6
        spacing: 4

        AetherButton {
            Layout.fillWidth: true
            implicitHeight: 32
            variant: "primary"
            icon: "\uf04b"
            text: AetherI18n.t("launcher_launch")
            onClicked: {
                const entry = menu.targetEntry
                menu.menuOpen = false
                if (entry) {
                    menu.launchRequested(entry)
                }
            }
        }

        AetherButton {
            Layout.fillWidth: true
            implicitHeight: 32
            variant: "secondary"
            icon: menu.isFavorite ? "\uf006" : "\uf005"
            text: menu.isFavorite
                ? AetherI18n.t("launcher_unpin_favorite")
                : AetherI18n.t("launcher_pin_favorite")
            onClicked: {
                const entry = menu.targetEntry
                menu.menuOpen = false
                if (entry && entry.id) {
                    menu.toggleFavoriteRequested(String(entry.id))
                }
            }
        }

        AetherButton {
            visible: menu.showExpandAction
            Layout.fillWidth: true
            implicitHeight: 30
            variant: "ghost"
            icon: "\uf00a"
            text: AetherI18n.t("launcher_show_all")
            onClicked: {
                menu.menuOpen = false
                menu.expandRequested()
            }
        }

        AetherButton {
            Layout.fillWidth: true
            implicitHeight: 30
            variant: "ghost"
            icon: "\uf00d"
            text: AetherI18n.t("close")
            onClicked: {
                menu.menuOpen = false
                menu.dismissed()
            }
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"

Item {
    id: routerRoot

    property bool isVertical: false
    property string barStyle: "floating_islands"
    property string barEdge: "top"
    property int islandRadius: 12
    property bool compact: false
    property bool wrappedInCapsule: false
    property var workspaceRange: [1, 2, 3, 4, 5]
    property string philosophy: AetherBridge.edition.workspacePhilosophy

    implicitWidth: navLoader.implicitWidth
    implicitHeight: navLoader.implicitHeight
    Layout.alignment: routerRoot.isVertical ? Qt.AlignHCenter : Qt.AlignVCenter

    function resolveComponent(mode) {
        switch (mode) {
        case "scrollable_columns":
            return niriRibbonComponent
        case "binding_mode_and_layouts":
            return swayKeyboardNavComponent
        case "stacking_taskbar":
            return labwcTaskbarComponent
        case "master_stack_tags":
            return mangoTagsComponent
        case "bitmask_tags":
            return riverBitmaskComponent
        case "numeric_pills":
            return AetherBridge.edition.editionId === "hyprland"
                ? hyprlandNavComponent
                : numericNavComponent
        default:
            return numericNavComponent
        }
    }

    Loader {
        id: navLoader
        anchors.centerIn: parent
        sourceComponent: routerRoot.resolveComponent(routerRoot.philosophy)
    }

    Component {
        id: niriRibbonComponent

        NiriRibbonNav {
            isVertical: routerRoot.isVertical
            barStyle: routerRoot.barStyle
            barEdge: routerRoot.barEdge
            islandRadius: routerRoot.islandRadius
            compact: routerRoot.compact
            wrappedInCapsule: routerRoot.wrappedInCapsule
            workspaceRange: routerRoot.workspaceRange
        }
    }

    Component {
        id: swayKeyboardNavComponent

        SwayKeyboardNav {
            isVertical: routerRoot.isVertical
            barStyle: routerRoot.barStyle
            barEdge: routerRoot.barEdge
            islandRadius: routerRoot.islandRadius
            compact: routerRoot.compact
            wrappedInCapsule: routerRoot.wrappedInCapsule
            workspaceRange: routerRoot.workspaceRange
        }
    }

    Component {
        id: labwcTaskbarComponent

        LabwcTaskbarNav {
            isVertical: routerRoot.isVertical
            barStyle: routerRoot.barStyle
            barEdge: routerRoot.barEdge
            islandRadius: routerRoot.islandRadius
            compact: routerRoot.compact
            wrappedInCapsule: routerRoot.wrappedInCapsule
            workspaceRange: routerRoot.workspaceRange
        }
    }

    Component {
        id: mangoTagsComponent

        MangoTagsNav {
            isVertical: routerRoot.isVertical
            barStyle: routerRoot.barStyle
            barEdge: routerRoot.barEdge
            islandRadius: routerRoot.islandRadius
            compact: routerRoot.compact
            wrappedInCapsule: routerRoot.wrappedInCapsule
            workspaceRange: routerRoot.workspaceRange
        }
    }

    Component {
        id: riverBitmaskComponent

        RiverBitmaskNav {
            isVertical: routerRoot.isVertical
            barStyle: routerRoot.barStyle
            barEdge: routerRoot.barEdge
            islandRadius: routerRoot.islandRadius
            compact: routerRoot.compact
            wrappedInCapsule: routerRoot.wrappedInCapsule
            workspaceRange: routerRoot.workspaceRange
        }
    }

    Component {
        id: hyprlandNavComponent

        HyprlandNavCapsule {
            isVertical: routerRoot.isVertical
            barStyle: routerRoot.barStyle
            barEdge: routerRoot.barEdge
            islandRadius: routerRoot.islandRadius
            compact: routerRoot.compact
            wrappedInCapsule: routerRoot.wrappedInCapsule
            workspaceRange: routerRoot.workspaceRange
        }
    }

    Component {
        id: numericNavComponent

        NumericWorkspacesNav {
            isVertical: routerRoot.isVertical
            barStyle: routerRoot.barStyle
            barEdge: routerRoot.barEdge
            islandRadius: routerRoot.islandRadius
            compact: routerRoot.compact
            wrappedInCapsule: routerRoot.wrappedInCapsule
            workspaceRange: routerRoot.workspaceRange
        }
    }
}

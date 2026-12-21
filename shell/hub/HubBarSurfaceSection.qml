pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"
import "../components/BarSurfaceCatalog.js" as Catalog

ColumnLayout {
    id: surfaceSection

    property string categoryFilter: "all"
    property string searchQuery: ""
    property bool expandedEditor: false
    property string draftHexA: ""
    property string draftHexB: ""

    readonly property var liveSpec: AetherBridge.barSurfaceMode === "custom"
        ? AetherBridge.customBarSurface
        : AetherBridge.resolvedBarSurface
    readonly property string activeEffectId: AetherBridge.resolvedBarSurface && AetherBridge.resolvedBarSurface.effect
        ? String(AetherBridge.resolvedBarSurface.effect)
        : "glass_clean"
    readonly property bool editorVisible: AetherBridge.barSurfaceMode === "custom" || surfaceSection.expandedEditor
    readonly property var filteredCards: Catalog.buildFilteredCards(
        surfaceSection.categoryFilter,
        surfaceSection.searchQuery,
        AetherBridge.availableCustomBarShaders,
        function (key) { return AetherI18n.t(key) }
    )

    function currentEditableSpec() {
        const src = surfaceSection.liveSpec || {}
        return {
            effect: String(src.effect || "glass_clean"),
            intensity: src.intensity !== undefined ? Number(src.intensity) : 55,
            scrim_opacity: src.scrim_opacity !== undefined ? Number(src.scrim_opacity) : 82,
            border_glow: src.border_glow !== undefined ? Number(src.border_glow) : 60,
            color_source: String(src.color_source || "theme_palette"),
            custom_primary: src.custom_primary || String(AetherBridge.primary),
            custom_secondary: src.custom_secondary || String(AetherBridge.secondary),
            motion: String(src.motion || "static"),
            seed: src.seed !== undefined ? Number(src.seed) : 42,
            custom_shader_id: src.custom_shader_id || null
        }
    }

    function commitCustomPatch(patch) {
        const next = Object.assign(surfaceSection.currentEditableSpec(), patch)
        if (next.effect !== "custom_shader") {
            delete next.custom_shader_id
        }
        if (next.color_source !== "custom_hex") {
            delete next.custom_primary
            delete next.custom_secondary
        }
        AetherBridge.requestSetBarSurfaceConfig("custom", next)
    }

    function syncDraftHexes() {
        const src = surfaceSection.liveSpec || {}
        surfaceSection.draftHexA = String(src.custom_primary || AetherBridge.primary).slice(0, 7)
        surfaceSection.draftHexB = String(src.custom_secondary || AetherBridge.secondary).slice(0, 7)
    }

    Component.onCompleted: surfaceSection.syncDraftHexes()

    Layout.fillWidth: true
    Layout.topMargin: 2
    spacing: 8

    RowLayout {
        Layout.fillWidth: true
        spacing: 6

        Text {
            text: AetherI18n.t("bar_surface_title")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 11
            font.weight: Font.Medium
        }

        AetherButton {
            text: AetherI18n.t("bar_surface_mode_clean")
            implicitHeight: 26
            horizontalPadding: 9
            fontSize: 11
            active: AetherBridge.barSurfaceMode === "clean"
            onClicked: {
                surfaceSection.expandedEditor = false
                AetherBridge.requestSetBarSurfaceConfig("clean", null)
            }
        }

        AetherButton {
            text: AetherI18n.t("bar_surface_mode_theme")
            implicitHeight: 26
            horizontalPadding: 9
            fontSize: 11
            active: AetherBridge.barSurfaceMode === "theme"
            onClicked: {
                surfaceSection.expandedEditor = false
                AetherBridge.requestSetBarSurfaceConfig("theme", null)
            }
        }

        AetherButton {
            text: AetherI18n.t("bar_surface_mode_custom")
            implicitHeight: 26
            horizontalPadding: 9
            fontSize: 11
            active: AetherBridge.barSurfaceMode === "custom"
            onClicked: {
                surfaceSection.expandedEditor = true
                surfaceSection.syncDraftHexes()
                AetherBridge.requestSetBarSurfaceConfig("custom", surfaceSection.currentEditableSpec())
            }
        }

        Item { Layout.fillWidth: true }

        Item {
            implicitWidth: activeFxLabel.implicitWidth + 22
            implicitHeight: 26

            AetherSurfaceMaterial {
                anchors.fill: parent
                surfaceRadius: 8
                orientation: "horizontal"
                compact: true
                previewOnly: true
            }

            Text {
                id: activeFxLabel
                anchors.centerIn: parent
                text: surfaceSection.activeEffectId === "custom_shader"
                    && AetherBridge.resolvedBarSurface
                    && AetherBridge.resolvedBarSurface.custom_shader_id
                    ? String(AetherBridge.resolvedBarSurface.custom_shader_id)
                    : AetherI18n.t(Catalog.labelKeyForEffect(surfaceSection.activeEffectId))
                color: AetherBridge.onSurface
                font.pixelSize: 10
                font.bold: true
            }
        }
    }

    ColumnLayout {
        visible: surfaceSection.editorVisible
        Layout.fillWidth: true
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: [
                    { id: "all", key: "bar_fx_cat_all" },
                    { id: "nature", key: "bar_fx_cat_nature" },
                    { id: "optical", key: "bar_fx_cat_optical" },
                    { id: "craft", key: "bar_fx_cat_craft" },
                    { id: "custom", key: "bar_fx_cat_custom" }
                ]

                delegate: AetherButton {
                    id: catChip
                    required property var modelData
                    text: AetherI18n.t(catChip.modelData.key)
                    implicitHeight: 24
                    horizontalPadding: 8
                    fontSize: 10
                    active: surfaceSection.categoryFilter === catChip.modelData.id
                    onClicked: surfaceSection.categoryFilter = catChip.modelData.id
                }
            }

            Item { Layout.fillWidth: true }

            AetherSearchField {
                Layout.preferredWidth: 165
                text: surfaceSection.searchQuery
                placeholderText: AetherI18n.t("bar_fx_search_ph")
                onQueryEdited: function (txt) {
                    surfaceSection.searchQuery = txt
                }
            }
        }

        ListView {
            id: fxCarousel
            Layout.fillWidth: true
            implicitHeight: 62
            orientation: ListView.Horizontal
            clip: true
            spacing: 8
            model: surfaceSection.filteredCards

            delegate: Item {
                id: fxCard
                required property var modelData
                readonly property bool selected: surfaceSection.liveSpec
                    && String(surfaceSection.liveSpec.effect || "glass_clean") === fxCard.modelData.id
                    && (fxCard.modelData.id !== "custom_shader"
                        || String(surfaceSection.liveSpec.custom_shader_id || "") === fxCard.modelData.customShaderId)

                width: 82
                height: 60

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 3

                    Item {
                        Layout.alignment: Qt.AlignHCenter
                        Layout.preferredWidth: 68
                        Layout.preferredHeight: 34
                        implicitWidth: 68
                        implicitHeight: 34

                        AetherSurfaceMaterial {
                            anchors.fill: parent
                            surfaceRadius: 8
                            orientation: "horizontal"
                            compact: true
                            previewOnly: true
                            surfaceSpec: ({
                                effect: fxCard.modelData.id,
                                intensity: 72,
                                scrim_opacity: 76,
                                border_glow: fxCard.selected ? 92 : 68,
                                color_source: surfaceSection.liveSpec ? String(surfaceSection.liveSpec.color_source || "theme_palette") : "theme_palette",
                                custom_primary: surfaceSection.draftHexA,
                                custom_secondary: surfaceSection.draftHexB,
                                motion: "static",
                                seed: surfaceSection.liveSpec && surfaceSection.liveSpec.seed !== undefined ? Number(surfaceSection.liveSpec.seed) : 42,
                                custom_shader_id: fxCard.modelData.customShaderId || null
                            })
                        }

                        Rectangle {
                            visible: fxCard.selected
                            anchors.fill: parent
                            radius: 8
                            color: "transparent"
                            border.width: 2
                            border.color: AetherBridge.primary
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                        text: fxCard.modelData.label
                        color: fxCard.selected ? AetherBridge.accentLabel : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: fxCard.selected
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const patch = { effect: fxCard.modelData.id }
                        if (fxCard.modelData.id === "custom_shader") {
                            patch.custom_shader_id = fxCard.modelData.customShaderId
                        }
                        surfaceSection.commitCustomPatch(patch)
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    text: AetherI18n.t("bar_fx_intensity") + " (" + Math.round(intensitySlider.value) + "%)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }

                AetherSlider {
                    id: intensitySlider
                    Layout.fillWidth: true
                    from: 0
                    to: 100
                    stepSize: 5
                    value: surfaceSection.liveSpec && surfaceSection.liveSpec.intensity !== undefined
                        ? Number(surfaceSection.liveSpec.intensity)
                        : 55
                    onMoved: function (val) {
                        surfaceSection.commitCustomPatch({ intensity: Math.round(val) })
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    text: AetherI18n.t("bar_fx_scrim") + " (" + Math.round(scrimSlider.value) + "%)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }

                AetherSlider {
                    id: scrimSlider
                    Layout.fillWidth: true
                    from: 50
                    to: 95
                    stepSize: 1
                    value: surfaceSection.liveSpec && surfaceSection.liveSpec.scrim_opacity !== undefined
                        ? Number(surfaceSection.liveSpec.scrim_opacity)
                        : 82
                    onMoved: function (val) {
                        surfaceSection.commitCustomPatch({ scrim_opacity: Math.round(val) })
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    text: AetherI18n.t("bar_fx_glow") + " (" + Math.round(glowSlider.value) + "%)"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }

                AetherSlider {
                    id: glowSlider
                    Layout.fillWidth: true
                    from: 0
                    to: 100
                    stepSize: 5
                    value: surfaceSection.liveSpec && surfaceSection.liveSpec.border_glow !== undefined
                        ? Number(surfaceSection.liveSpec.border_glow)
                        : 60
                    onMoved: function (val) {
                        surfaceSection.commitCustomPatch({ border_glow: Math.round(val) })
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            AetherButton {
                text: AetherI18n.t("bar_fx_color_theme")
                implicitHeight: 24
                horizontalPadding: 8
                fontSize: 10
                active: !surfaceSection.liveSpec || String(surfaceSection.liveSpec.color_source || "theme_palette") === "theme_palette"
                onClicked: surfaceSection.commitCustomPatch({ color_source: "theme_palette" })
            }

            AetherButton {
                text: AetherI18n.t("bar_fx_color_native")
                implicitHeight: 24
                horizontalPadding: 8
                fontSize: 10
                active: surfaceSection.liveSpec && String(surfaceSection.liveSpec.color_source) === "element_native"
                onClicked: surfaceSection.commitCustomPatch({ color_source: "element_native" })
            }

            AetherButton {
                text: AetherI18n.t("bar_fx_color_custom")
                implicitHeight: 24
                horizontalPadding: 8
                fontSize: 10
                active: surfaceSection.liveSpec && String(surfaceSection.liveSpec.color_source) === "custom_hex"
                onClicked: {
                    surfaceSection.syncDraftHexes()
                    surfaceSection.commitCustomPatch({
                        color_source: "custom_hex",
                        custom_primary: Catalog.isValidHex6(surfaceSection.draftHexA) ? surfaceSection.draftHexA : String(AetherBridge.primary),
                        custom_secondary: Catalog.isValidHex6(surfaceSection.draftHexB) ? surfaceSection.draftHexB : String(AetherBridge.secondary)
                    })
                }
            }

            Item { Layout.fillWidth: true }

            AetherButton {
                text: AetherI18n.t("bar_fx_motion_static")
                implicitHeight: 24
                horizontalPadding: 8
                fontSize: 10
                active: !surfaceSection.liveSpec || String(surfaceSection.liveSpec.motion || "static") === "static"
                onClicked: surfaceSection.commitCustomPatch({ motion: "static" })
            }

            AetherButton {
                text: AetherI18n.t("bar_fx_motion_ambient")
                implicitHeight: 24
                horizontalPadding: 8
                fontSize: 10
                active: surfaceSection.liveSpec && String(surfaceSection.liveSpec.motion) === "ambient"
                onClicked: surfaceSection.commitCustomPatch({ motion: "ambient" })
            }

            AetherButton {
                icon: "\uf074"
                text: AetherI18n.t("bar_fx_reseed")
                variant: "secondary"
                implicitHeight: 24
                horizontalPadding: 8
                fontSize: 10
                onClicked: {
                    const curSeed = surfaceSection.liveSpec && surfaceSection.liveSpec.seed !== undefined
                        ? Number(surfaceSection.liveSpec.seed)
                        : 42
                    surfaceSection.commitCustomPatch({ seed: (curSeed + 17) % 9973 })
                }
            }
        }

        RowLayout {
            visible: surfaceSection.liveSpec && String(surfaceSection.liveSpec.color_source) === "custom_hex"
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.preferredWidth: 16
                Layout.preferredHeight: 16
                implicitWidth: 16
                implicitHeight: 16
                radius: 4
                color: Catalog.isValidHex6(hexInputA.text) ? hexInputA.text : AetherBridge.primary
                border.width: 1
                border.color: AetherBridge.outline
            }

            Rectangle {
                implicitWidth: 84
                implicitHeight: 24
                radius: 6
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: hexInputA.activeFocus ? AetherBridge.primary : AetherBridge.outline

                TextInput {
                    id: hexInputA
                    anchors.fill: parent
                    anchors.leftMargin: 6
                    anchors.rightMargin: 6
                    verticalAlignment: TextInput.AlignVCenter
                    text: surfaceSection.draftHexA
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    maximumLength: 7
                    onEditingFinished: {
                        surfaceSection.draftHexA = text
                        if (Catalog.isValidHex6(text)) {
                            surfaceSection.commitCustomPatch({
                                color_source: "custom_hex",
                                custom_primary: text,
                                custom_secondary: Catalog.isValidHex6(hexInputB.text) ? hexInputB.text : String(AetherBridge.secondary)
                            })
                        }
                    }
                }
            }

            Rectangle {
                Layout.preferredWidth: 16
                Layout.preferredHeight: 16
                implicitWidth: 16
                implicitHeight: 16
                radius: 4
                color: Catalog.isValidHex6(hexInputB.text) ? hexInputB.text : AetherBridge.secondary
                border.width: 1
                border.color: AetherBridge.outline
            }

            Rectangle {
                implicitWidth: 84
                implicitHeight: 24
                radius: 6
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: hexInputB.activeFocus ? AetherBridge.primary : AetherBridge.outline

                TextInput {
                    id: hexInputB
                    anchors.fill: parent
                    anchors.leftMargin: 6
                    anchors.rightMargin: 6
                    verticalAlignment: TextInput.AlignVCenter
                    text: surfaceSection.draftHexB
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    maximumLength: 7
                    onEditingFinished: {
                        surfaceSection.draftHexB = text
                        if (Catalog.isValidHex6(text)) {
                            surfaceSection.commitCustomPatch({
                                color_source: "custom_hex",
                                custom_primary: Catalog.isValidHex6(hexInputA.text) ? hexInputA.text : String(AetherBridge.primary),
                                custom_secondary: text
                            })
                        }
                    }
                }
            }

            Item { Layout.fillWidth: true }

            Text {
                visible: surfaceSection.liveSpec && String(surfaceSection.liveSpec.motion) === "ambient"
                text: AetherI18n.t("bar_fx_ambient_eco_hint")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
            }
        }
    }
}

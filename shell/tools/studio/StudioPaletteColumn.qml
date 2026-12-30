pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: paletteCol

    property var candidates: []
    property string selectedVariant: "balanced"
    property string panelTransition: "origami_fold"
    property string surfaceGrain: "film_subtle"
    property string audioProfile: "crystal_bell"
    property bool canExtract: false

    signal extractRequested()
    signal variantSelected(string variantId)
    signal panelTransitionSelected(string presetId)
    signal surfaceGrainSelected(string presetId)
    signal audioProfileSelected(string profileId)

    function variantLabel(variantId) {
        if (variantId === "vibrant") return AetherI18n.t("studio_variant_vibrant")
        if (variantId === "soft") return AetherI18n.t("studio_variant_soft")
        return AetherI18n.t("studio_variant_balanced")
    }

    Layout.fillHeight: true
    Layout.preferredWidth: 320
    Layout.minimumWidth: 270

    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: paletteBody.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: paletteBody
            width: parent.width
            spacing: 10

            RowLayout {
                Layout.fillWidth: true

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("studio_col_palette")
                    color: AetherBridge.safeAccent
                    font.pixelSize: 12
                    font.bold: true
                }

                Rectangle {
                    implicitHeight: 24
                    implicitWidth: extractLbl.implicitWidth + 14
                    radius: Math.min(7, AetherBridge.effectiveRounding)
                    color: paletteCol.canExtract ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                    border.width: 1
                    border.color: paletteCol.canExtract ? AetherBridge.safeAccent : AetherBridge.outline
                    opacity: paletteCol.canExtract ? 1.0 : 0.55

                    Text {
                        id: extractLbl
                        anchors.centerIn: parent
                        text: AetherI18n.t("studio_extract_btn")
                        color: paletteCol.canExtract ? AetherBridge.accentLabel : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: paletteCol.canExtract
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: paletteCol.extractRequested()
                    }
                }
            }

            Text {
                text: AetherI18n.t("studio_variants_title")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
            }

            Repeater {
                model: paletteCol.candidates.length > 0 ? paletteCol.candidates : [
                    { variant: "balanced", primary_hex: "", surface_hex: "", foreground_hex: "", apca_lc_tenths: 0 },
                    { variant: "vibrant", primary_hex: "", surface_hex: "", foreground_hex: "", apca_lc_tenths: 0 },
                    { variant: "soft", primary_hex: "", surface_hex: "", foreground_hex: "", apca_lc_tenths: 0 }
                ]

                delegate: Rectangle {
                    id: variantCard
                    required property var modelData
                    readonly property string variantKey: String(variantCard.modelData.variant || "balanced")
                    readonly property bool active: paletteCol.selectedVariant === variantCard.variantKey
                    readonly property bool hasExtracted: String(variantCard.modelData.primary_hex || "").length > 0
                    Layout.fillWidth: true
                    implicitHeight: 46
                    radius: Math.min(9, AetherBridge.effectiveRounding)
                    color: variantCard.active
                        ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                        : AetherBridge.glassPillBg
                    border.width: variantCard.active ? 2 : 1
                    border.color: variantCard.active ? AetherBridge.safeAccent : AetherBridge.outline

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 8

                        Row {
                            spacing: 4
                            Rectangle {
                                width: 16
                                height: 16
                                radius: 4
                                color: variantCard.hasExtracted ? variantCard.modelData.primary_hex : AetherBridge.safeAccent
                                border.width: 1
                                border.color: AetherBridge.outline
                            }
                            Rectangle {
                                width: 16
                                height: 16
                                radius: 4
                                color: variantCard.hasExtracted ? variantCard.modelData.surface_hex : AetherBridge.surfaceColor
                                border.width: 1
                                border.color: AetherBridge.outline
                            }
                            Rectangle {
                                width: 16
                                height: 16
                                radius: 4
                                color: variantCard.hasExtracted ? variantCard.modelData.foreground_hex : AetherBridge.onSurface
                                border.width: 1
                                border.color: AetherBridge.outline
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: paletteCol.variantLabel(variantCard.variantKey)
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: variantCard.active
                        }

                        Text {
                            visible: variantCard.hasExtracted
                            text: "Lc " + (Number(variantCard.modelData.apca_lc_tenths || 0) / 10.0).toFixed(1)
                            color: AetherBridge.safeAccent
                            font.pixelSize: 10
                            font.family: "monospace"
                            font.bold: true
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: paletteCol.variantSelected(variantCard.variantKey)
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 1
                color: AetherBridge.outline
                opacity: 0.45
            }

            Text {
                text: AetherI18n.t("studio_panel_transition")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 6
                rowSpacing: 6

                Repeater {
                    model: [
                        { id: "pixel_dissolve", label: "Pixel Dissolve" },
                        { id: "ink_wipe", label: "Ink Wipe" },
                        { id: "origami_fold", label: "Origami Fold" },
                        { id: "holo_scan", label: "Holo Scan" }
                    ]

                    delegate: Rectangle {
                        id: shaderChip
                        required property var modelData
                        readonly property bool active: paletteCol.panelTransition === shaderChip.modelData.id
                        Layout.fillWidth: true
                        implicitHeight: 28
                        radius: Math.min(7, AetherBridge.effectiveRounding)
                        color: shaderChip.active ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: shaderChip.active ? AetherBridge.safeAccent : AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: shaderChip.modelData.label
                            color: shaderChip.active ? AetherBridge.accentLabel : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: shaderChip.active
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: paletteCol.panelTransitionSelected(shaderChip.modelData.id)
                        }
                    }
                }
            }

            Text {
                text: AetherI18n.t("studio_surface_grain")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 6
                rowSpacing: 6

                Repeater {
                    model: [
                        { id: "none", label: "None" },
                        { id: "bayer_dither", label: "Bayer Dither" },
                        { id: "paper_fiber", label: "Paper Fiber" },
                        { id: "film_subtle", label: "Film Subtle" }
                    ]

                    delegate: Rectangle {
                        id: grainChip
                        required property var modelData
                        readonly property bool active: paletteCol.surfaceGrain === grainChip.modelData.id
                        Layout.fillWidth: true
                        implicitHeight: 28
                        radius: Math.min(7, AetherBridge.effectiveRounding)
                        color: grainChip.active ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: grainChip.active ? AetherBridge.safeAccent : AetherBridge.outline

                        Text {
                            anchors.centerIn: parent
                            text: grainChip.modelData.label
                            color: grainChip.active ? AetherBridge.accentLabel : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: grainChip.active
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: paletteCol.surfaceGrainSelected(grainChip.modelData.id)
                        }
                    }
                }
            }

            Text {
                text: AetherI18n.t("studio_audio_profile")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                font.bold: true
            }

            Flow {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: [
                        { id: "crystal_bell", label: "Crystal Bell" },
                        { id: "chiptune_8bit", label: "Chiptune 8-bit" },
                        { id: "zen_wood", label: "Zen Wood" },
                        { id: "analog_tube", label: "Analog Tube" },
                        { id: "soft_click", label: "Soft Click" }
                    ]

                    delegate: Rectangle {
                        id: audioChip
                        required property var modelData
                        readonly property bool active: paletteCol.audioProfile === audioChip.modelData.id
                        implicitHeight: 26
                        implicitWidth: audioChipLbl.implicitWidth + 16
                        radius: Math.min(7, AetherBridge.effectiveRounding)
                        color: audioChip.active ? AetherBridge.safeAccent : AetherBridge.glassPillBg
                        border.width: 1
                        border.color: audioChip.active ? AetherBridge.safeAccent : AetherBridge.outline

                        Text {
                            id: audioChipLbl
                            anchors.centerIn: parent
                            text: audioChip.modelData.label
                            color: audioChip.active ? AetherBridge.accentLabel : AetherBridge.onSurface
                            font.pixelSize: 10
                            font.bold: audioChip.active
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: paletteCol.audioProfileSelected(audioChip.modelData.id)
                        }
                    }
                }
            }
        }
    }
}

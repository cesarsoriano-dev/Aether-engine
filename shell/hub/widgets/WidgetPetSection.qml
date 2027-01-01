pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../../bridge"
import "../../components"

AetherGlassCard {
    id: petCard

    required property var anchorChoices
    property string petAssetDraft: AetherBridge.petCustomPath

    Layout.fillWidth: true
    implicitHeight: petCfgCol.implicitHeight + 28

    ColumnLayout {
        id: petCfgCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            AetherIconLabel {
                icon: "\uf1b0"
                text: AetherI18n.t("pet_widget_title")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.primary
                iconSize: 14
                fontSize: 13
                bold: true
                gap: 8
            }
            Rectangle {
                implicitWidth: petSourceLabel.implicitWidth + 14
                implicitHeight: 22
                radius: 11
                color: AetherBridge.petAssetSourceKind === "theme_default"
                    ? AetherBridge.primarySubtle
                    : AetherBridge.glassPillBg
                border.width: 1
                border.color: AetherBridge.petAssetSourceKind === "theme_default"
                    ? AetherBridge.primary
                    : AetherBridge.outline

                Text {
                    id: petSourceLabel
                    anchors.centerIn: parent
                    text: AetherBridge.petAssetSourceKind === "theme_default"
                        ? AetherI18n.t("pet_source_theme") + " (" + AetherBridge.activeTheme + ")"
                        : AetherI18n.t("pet_source_custom")
                    color: AetherBridge.petAssetSourceKind === "theme_default"
                        ? AetherBridge.primary
                        : AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: true
                }
            }
            Item { Layout.fillWidth: true }
            AetherSwitch {
                checked: AetherBridge.petWidgetEnabled
                onToggled: function (checked) {
                    AetherBridge.requestUpdateDesktopWidgets({ pet_enabled: checked })
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            AetherButton {
                Layout.fillWidth: true
                icon: "\uf04c"
                text: AetherI18n.t("pet_mode_static")
                active: AetherBridge.petMotionMode === "static"
                onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "static" })
            }

            AetherButton {
                Layout.fillWidth: true
                icon: "\uf554"
                text: AetherI18n.t("pet_mode_patrol")
                active: AetherBridge.petMotionMode === "patrol_bottom"
                onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "patrol_bottom" })
            }

            AetherButton {
                Layout.fillWidth: true
                icon: "\uf0b2"
                text: AetherI18n.t("pet_mode_wallpaper")
                active: AetherBridge.petMotionMode === "patrol_wallpaper"
                onClicked: AetherBridge.requestUpdateDesktopWidgets({ pet_motion_mode: "patrol_wallpaper" })
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text {
                text: AetherI18n.t("pet_speed") + " (" + AetherBridge.petSpeed + " px/s)"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                Layout.preferredWidth: 130
            }
            AetherSlider {
                Layout.fillWidth: true
                from: 20
                to: 240
                stepSize: 5
                value: AetherBridge.petSpeed
                onMoved: function (val) {
                    AetherBridge.requestUpdateDesktopWidgets({ pet_speed: Math.round(val) })
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text {
                text: AetherI18n.t("widget_scale") + " (" + AetherBridge.petScale + "%)"
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                Layout.preferredWidth: 130
            }
            AetherSlider {
                Layout.fillWidth: true
                from: 50
                to: 250
                stepSize: 5
                value: AetherBridge.petScale
                onMoved: function (val) {
                    AetherBridge.requestUpdateDesktopWidgets({ pet_scale: Math.round(val) })
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text {
                text: AetherI18n.t("widget_anchor")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                Layout.preferredWidth: 70
            }
            Repeater {
                model: petCard.anchorChoices
                AetherButton {
                    id: petAnchorBtn
                    required property var modelData
                    Layout.fillWidth: true
                    implicitHeight: 28
                    horizontalPadding: 6
                    text: String(petAnchorBtn.modelData.label)
                    active: AetherBridge.petAnchor === String(petAnchorBtn.modelData.id)
                    onClicked: AetherBridge.requestUpdateDesktopWidgets({
                        pet_anchor: String(petAnchorBtn.modelData.id)
                    })
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 34
                radius: 8
                color: AetherBridge.glassPillBg
                border.width: 1
                border.color: petPathInput.activeFocus
                    ? AetherBridge.primary
                    : AetherBridge.outline

                TextInput {
                    id: petPathInput
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: Text.AlignVCenter
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    clip: true
                    text: petCard.petAssetDraft
                    onTextEdited: petCard.petAssetDraft = text
                    onAccepted: AetherBridge.requestSetDesktopPetAsset(petCard.petAssetDraft)

                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: petPathInput.text.length === 0
                        text: AetherI18n.t("pet_asset_ph")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        elide: Text.ElideRight
                    }
                }
            }

            AetherButton {
                text: AetherI18n.t("apply")
                variant: "primary"
                implicitHeight: 34
                onClicked: AetherBridge.requestSetDesktopPetAsset(petCard.petAssetDraft)
            }

            AetherButton {
                text: AetherI18n.t("pet_asset_clear")
                variant: "ghost"
                implicitHeight: 34
                enabledState: AetherBridge.petAssetSourceKind !== "theme_default"
                onClicked: {
                    petCard.petAssetDraft = ""
                    AetherBridge.requestUseThemeDefaultPet()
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
                    text: AetherI18n.t("pet_reactions_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.bold: true
                }

                Text {
                    text: AetherI18n.t("pet_reactions_subtitle")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
            }

            AetherSwitch {
                checked: AetherBridge.petReactionsEnabled
                onToggled: function (nextState) {
                    AetherBridge.requestUpdateDesktopWidgets({ pet_reactions_enabled: nextState })
                }
            }
        }

        Component.onCompleted: AetherBridge.requestGetPetXpStatus()

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    text: AetherI18n.t("pet_xp_title")
                    color: AetherBridge.onSurface
                    font.pixelSize: 12
                    font.bold: true
                }

                Text {
                    text: AetherI18n.t("pet_xp_subtitle")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
            }

            AetherSwitch {
                checked: AetherBridge.petXpEnabled
                onToggled: function (nextState) {
                    AetherBridge.requestSetPetXpEnabled(nextState)
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            visible: AetherBridge.petXpEnabled
            spacing: 4

            RowLayout {
                Layout.fillWidth: true

                Text {
                    text: AetherI18n.t("pet_xp_level_badge") + " " + AetherBridge.petXpLevel
                    color: AetherBridge.primary
                    font.pixelSize: 11
                    font.bold: true
                }

                Item { Layout.fillWidth: true }

                Text {
                    text: AetherBridge.petXpForNextLevel > 0
                        ? (AetherBridge.petXpIntoLevel + " / " + AetherBridge.petXpForNextLevel + " XP")
                        : AetherI18n.t("pet_xp_max_level")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 5
                radius: 3
                color: AetherBridge.primarySubtle

                Rectangle {
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    radius: 3
                    color: AetherBridge.primary
                    width: AetherBridge.petXpForNextLevel > 0
                        ? Math.round(parent.width * Math.max(0.0, Math.min(1.0, AetherBridge.petXpIntoLevel / AetherBridge.petXpForNextLevel)))
                        : parent.width
                }
            }
        }
    }
}

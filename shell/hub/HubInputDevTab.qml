pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import "../bridge"
import "../components"

// Section 6: Keyboard, i18n Languages & Developer Tools (lazy-loaded).
ColumnLayout {
    id: inputDevTab

    signal closeRequested()
    signal openToolRequested(string toolUrl)

    spacing: 12

    property string customLayoutInput: ""
    readonly property var xkbPresets: ["latam", "es", "us", "de", "br", "fr"]
    readonly property var languageChoices: [
        { code: "es-419", label: "Español (LatAm)" },
        { code: "es-ES", label: "Español (ES)" },
        { code: "qu", label: "Runasimi (QU)" },
        { code: "en", label: "English (EN)" },
        { code: "de", label: "Deutsch (DE)" },
        { code: "pt", label: "Português (PT)" },
        { code: "fr", label: "Français (FR)" },
        { code: "it", label: "Italiano (IT)" }
    ]

    Text {
        text: AetherI18n.t("nav_input_dev")
        color: AetherBridge.onSurface
        font.pixelSize: 16
        font.bold: true
    }

    // Scalable 8-Language Fluid Grid Selector (LatAm, Spain, Quechua, EN, DE, PT, FR, IT).
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: langGridCol.implicitHeight + 28

        ColumnLayout {
            id: langGridCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            AetherIconLabel {
                icon: "\uf1ab"
                text: AetherI18n.t("ui_language")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.primary
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            GridLayout {
                Layout.fillWidth: true
                columns: 4
                columnSpacing: 8
                rowSpacing: 8

                Repeater {
                    model: inputDevTab.languageChoices

                    AetherButton {
                        id: langBtn
                        required property var modelData
                        Layout.fillWidth: true
                        text: String(langBtn.modelData.label)
                        active: AetherBridge.uiLanguage === String(langBtn.modelData.code)
                            || (String(langBtn.modelData.code) === "es-419" && AetherBridge.uiLanguage === "es")
                        onClicked: AetherBridge.requestSetUiLanguage(String(langBtn.modelData.code))
                    }
                }
            }
        }
    }

    // Keyboard XKB Layout Selector.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 150

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            AetherIconLabel {
                icon: "\uf11c"
                text: AetherI18n.t("keyboard_layout")
                    + ": " + AetherBridge.keyboardLayout.toUpperCase()
                iconColor: AetherBridge.primary
                textColor: AetherBridge.primary
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: inputDevTab.xkbPresets

                    AetherButton {
                        id: xkbBtn
                        required property string modelData
                        Layout.fillWidth: true
                        text: xkbBtn.modelData.toUpperCase()
                        active: AetherBridge.keyboardLayout === xkbBtn.modelData
                        onClicked: AetherBridge.requestSetKeyboardLayout(xkbBtn.modelData)
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherSearchField {
                    Layout.fillWidth: true
                    text: inputDevTab.customLayoutInput
                    placeholderText: AetherI18n.t("custom_layout_ph")
                    onQueryEdited: function (newText) {
                        inputDevTab.customLayoutInput = newText
                    }
                    onAccepted: {
                        AetherBridge.requestSetKeyboardLayout(inputDevTab.customLayoutInput)
                        inputDevTab.customLayoutInput = ""
                    }
                    onEscapePressed: inputDevTab.closeRequested()
                }

                AetherButton {
                    text: AetherI18n.t("apply")
                    variant: "primary"
                    onClicked: {
                        AetherBridge.requestSetKeyboardLayout(inputDevTab.customLayoutInput)
                        inputDevTab.customLayoutInput = ""
                    }
                }
            }
        }
    }

    // Serial Ports + SSH Guard + Dev Inspector.
    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 136

        ColumnLayout {
            anchors.fill: parent
            spacing: 8

            AetherIconLabel {
                icon: "\uf287"
                text: AetherI18n.t("serial_and_guard")
                iconColor: AetherBridge.primary
                textColor: AetherBridge.primary
                iconSize: 13
                fontSize: 12
                bold: true
                gap: 7
            }

            Text {
                text: AetherBridge.serialPorts.length > 0
                    ? AetherBridge.serialPorts.join(", ")
                    : AetherI18n.t("no_serial")
                color: AetherBridge.onSurface
                font.pixelSize: 12
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            RowLayout {
                Layout.fillWidth: true

                Text {
                    text: AetherI18n.t("ssh_guard_active")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                AetherButton {
                    icon: "\uf188"
                    text: AetherI18n.t("open_inspector")
                    onClicked: inputDevTab.openToolRequested("tools/DevInspector.qml")
                }
            }
        }
    }
}

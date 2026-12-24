pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import "../bridge"
import "../components"

ColumnLayout {
    id: displayTab

    spacing: 12

    property string selectedMonitorName: ""
    property int selectedMonW: 0
    property int selectedMonH: 0
    property real selectedMonHz: 0
    property real selectedMonScale: 1.0
    property string selectedMonVrr: "off"
    property real screenBrightness: 80
    property string draftProfileLabel: ""

    readonly property real accentLum: 0.2126 * AetherBridge.accentLabel.r + 0.7152 * AetherBridge.accentLabel.g + 0.0722 * AetherBridge.accentLabel.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property color safeAccent: Math.abs(displayTab.accentLum - displayTab.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.accentLabel
    readonly property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8
    readonly property var connectedFingerprints: Array.isArray(AetherBridge.connectedMonitorFingerprints) ? AetherBridge.connectedMonitorFingerprints : []
    readonly property var edidProfiles: Array.isArray(AetherBridge.monitorProfiles) ? AetherBridge.monitorProfiles : []
    readonly property bool canMirror: Boolean(AetherBridge.monitorMirrorSupported) && displayTab.connectedFingerprints.length >= 2

    function currentMonitorObj() {
        const list = AetherBridge.monitorList || []
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].name) === displayTab.selectedMonitorName) {
                return list[i]
            }
        }
        return list.length > 0 ? list[0] : null
    }

    function syncSelectedMonitorFromBridge() {
        const list = AetherBridge.monitorList || []
        if (list.length === 0) {
            return
        }
        let mon = null
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].name) === displayTab.selectedMonitorName) {
                mon = list[i]
                break
            }
        }
        if (!mon) {
            mon = list[0]
            displayTab.selectedMonitorName = String(mon.name)
        }
        displayTab.selectedMonW = Number(mon.width || 0)
        displayTab.selectedMonH = Number(mon.height || 0)
        displayTab.selectedMonHz = Number(mon.refresh_rate || 60)
        displayTab.selectedMonScale = Number(mon.scale || 1.0)
        displayTab.selectedMonVrr = String(AetherBridge.monitorVrrMode || "off")
    }

    function ratesForSelectedResolution() {
        const mon = displayTab.currentMonitorObj()
        if (!mon || !Array.isArray(mon.modes)) {
            return []
        }
        for (let i = 0; i < mon.modes.length; i++) {
            const g = mon.modes[i]
            if (Number(g.width) === displayTab.selectedMonW && Number(g.height) === displayTab.selectedMonH) {
                return Array.isArray(g.refresh_rates) ? g.refresh_rates : []
            }
        }
        return []
    }

    function formatHzLabel(hzValue) {
        const v = Number(hzValue || 0)
        if (Math.abs(v - Math.round(v)) < 0.05) {
            return Math.round(v) + " Hz"
        }
        return v.toFixed(2) + " Hz"
    }

    Component.onCompleted: {
        AetherBridge.requestRefreshMonitors()
        AetherBridge.requestGetMonitorProfiles()
        displayTab.syncSelectedMonitorFromBridge()
        brightnessReadProc.running = true
    }

    Connections {
        target: AetherBridge
        function onMonitorListChanged() {
            displayTab.syncSelectedMonitorFromBridge()
        }
        function onMonitorVrrModeChanged() {
            displayTab.selectedMonVrr = AetherBridge.monitorVrrMode
        }
    }

    Process {
        id: brightnessProc
        running: false
        command: ["true"]
    }

    Process {
        id: brightnessReadProc
        running: false
        command: ["brightnessctl", "-m"]
        stdout: StdioCollector {
            onStreamFinished: {
                const m = text.match(/,([0-9]+)%,/)
                if (m) {
                    displayTab.screenBrightness = Math.max(10, Math.min(100, parseInt(m[1], 10)))
                }
            }
        }
    }

    Text {
        text: AetherI18n.t("nav_display")
        color: AetherBridge.onSurface
        font.pixelSize: 16
        font.bold: true
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 172

        ColumnLayout {
            anchors.fill: parent
            spacing: 12

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf186"
                    text: AetherI18n.t("night_light")
                        + " (" + AetherBridge.nightLightKelvin + "K)"
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                AetherSwitch {
                    checked: AetherBridge.nightLightEnabled
                    onToggled: function (checked) {
                        AetherBridge.requestSetNightLight(
                            checked,
                            AetherBridge.nightLightKelvin
                        )
                    }
                }
            }

            AetherSlider {
                Layout.fillWidth: true
                from: 2500
                to: 6500
                stepSize: 100
                value: AetherBridge.nightLightKelvin
                onMoved: function (newValue) {
                    AetherBridge.nightLightKelvin = Math.round(newValue)
                    AetherBridge.requestSetNightLight(
                        true,
                        AetherBridge.nightLightKelvin
                    )
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    text: AetherI18n.t("warm_preset")
                    active: AetherBridge.nightLightEnabled
                        && AetherBridge.nightLightKelvin === 3400
                    onClicked: AetherBridge.requestSetNightLight(true, 3400)
                }

                AetherButton {
                    text: AetherI18n.t("reading_preset")
                    active: AetherBridge.nightLightEnabled
                        && AetherBridge.nightLightKelvin === 4200
                    onClicked: AetherBridge.requestSetNightLight(true, 4200)
                }

                AetherButton {
                    text: AetherI18n.t("neutral_preset")
                    active: AetherBridge.nightLightEnabled
                        && AetherBridge.nightLightKelvin === 6500
                    onClicked: AetherBridge.requestSetNightLight(true, 6500)
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    text: AetherI18n.t("turn_off")
                    variant: "ghost"
                    onClicked: AetherBridge.requestSetNightLight(
                        false,
                        AetherBridge.nightLightKelvin
                    )
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: 104

        ColumnLayout {
            anchors.fill: parent
            spacing: 10

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf185"
                    text: AetherI18n.t("brightness")
                        + " (" + Math.round(displayTab.screenBrightness) + "%)"
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }
            }

            AetherSlider {
                Layout.fillWidth: true
                from: 10
                to: 100
                stepSize: 5
                value: displayTab.screenBrightness
                onMoved: function (newValue) {
                    displayTab.screenBrightness = newValue
                    const rounded = Math.round(newValue)
                    brightnessProc.command = ["brightnessctl", "set", rounded + "%"]
                    brightnessProc.running = true
                    AetherBridge.triggerOsd("brightness", rounded)
                }
            }
        }
    }

    AetherGlassCard {
        visible: AetherBridge.monitorConfirmPending
        Layout.fillWidth: true
        implicitHeight: confirmRow.implicitHeight + 24

        RowLayout {
            id: confirmRow
            anchors.fill: parent
            spacing: 10

            AetherIconLabel {
                Layout.fillWidth: true
                icon: "\uf071"
                text: AetherBridge.monitorConfirmName
                    + " · Revirtiendo en "
                    + AetherBridge.monitorConfirmRemainingSecs + " s"
                iconColor: "#f59e0b"
                textColor: AetherBridge.onSurface
                iconSize: 14
                fontSize: 12
                bold: true
                gap: 8
            }

            AetherButton {
                icon: "\uf00c"
                text: "Conservar"
                active: true
                onClicked: AetherBridge.requestConfirmMonitorConfig()
            }

            AetherButton {
                icon: "\uf0e2"
                text: "Revertir ahora"
                variant: "ghost"
                onClicked: AetherBridge.requestRevertMonitorConfig()
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: monitorManagerCol.implicitHeight + 28

        ColumnLayout {
            id: monitorManagerCol
            anchors.fill: parent
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf108"
                    text: "Pantallas y Resolución"
                    iconColor: AetherBridge.primary
                    textColor: AetherBridge.onSurface
                    iconSize: 14
                    fontSize: 13
                    bold: true
                    gap: 8
                }

                Item { Layout.fillWidth: true }

                Text {
                    readonly property var curMon: displayTab.currentMonitorObj()
                    text: curMon ? String(curMon.name) + " · " + String(curMon.description || "") : ""
                    visible: (AetherBridge.monitorList || []).length === 1 && text.length > 0
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    Layout.maximumWidth: 260
                }

                AetherButton {
                    icon: "\uf021"
                    text: ""
                    variant: "ghost"
                    implicitWidth: 32
                    implicitHeight: 28
                    onClicked: AetherBridge.requestRefreshMonitors()
                }
            }

            Flow {
                visible: (AetherBridge.monitorList || []).length > 1
                Layout.fillWidth: true
                spacing: 8

                Repeater {
                    model: AetherBridge.monitorList

                    AetherButton {
                        id: monChip
                        required property var modelData
                        icon: "\uf108"
                        text: String(monChip.modelData.name)
                        active: displayTab.selectedMonitorName === String(monChip.modelData.name)
                        onClicked: {
                            const m = monChip.modelData
                            displayTab.selectedMonitorName = String(m.name)
                            displayTab.selectedMonW = Number(m.width || 0)
                            displayTab.selectedMonH = Number(m.height || 0)
                            displayTab.selectedMonHz = Number(m.refresh_rate || 60)
                            displayTab.selectedMonScale = Number(m.scale || 1.0)
                        }
                    }
                }
            }

            Text {
                text: "Resolución"
                color: AetherBridge.primary
                font.pixelSize: 11
                font.bold: true
            }

            Flow {
                Layout.fillWidth: true
                spacing: 8

                Repeater {
                    model: {
                        const mon = displayTab.currentMonitorObj()
                        return mon && Array.isArray(mon.modes) ? mon.modes : []
                    }

                    AetherButton {
                        id: resChip
                        required property var modelData
                        text: Number(resChip.modelData.width) + " × " + Number(resChip.modelData.height)
                        active: displayTab.selectedMonW === Number(resChip.modelData.width)
                            && displayTab.selectedMonH === Number(resChip.modelData.height)
                        onClicked: {
                            displayTab.selectedMonW = Number(resChip.modelData.width)
                            displayTab.selectedMonH = Number(resChip.modelData.height)
                            const rates = resChip.modelData.refresh_rates
                            if (Array.isArray(rates) && rates.length > 0) {
                                displayTab.selectedMonHz = Number(rates[0])
                            }
                        }
                    }
                }
            }

            Text {
                text: "Tasa de Refresco"
                color: AetherBridge.primary
                font.pixelSize: 11
                font.bold: true
            }

            Flow {
                Layout.fillWidth: true
                spacing: 8

                Repeater {
                    model: displayTab.ratesForSelectedResolution()

                    AetherButton {
                        id: hzChip
                        required property real modelData
                        text: displayTab.formatHzLabel(hzChip.modelData)
                        active: Math.abs(displayTab.selectedMonHz - hzChip.modelData) < 0.05
                        onClicked: displayTab.selectedMonHz = hzChip.modelData
                    }
                }
            }

            Text {
                text: "Escala"
                color: AetherBridge.primary
                font.pixelSize: 11
                font.bold: true
            }

            Flow {
                Layout.fillWidth: true
                spacing: 8

                Repeater {
                    model: [1.0, 1.25, 1.5, 1.75, 2.0]

                    AetherButton {
                        id: scaleChip
                        required property real modelData
                        text: scaleChip.modelData.toFixed(2).replace(/\.00$/, ".0") + "x"
                        active: Math.abs(displayTab.selectedMonScale - scaleChip.modelData) < 0.02
                        onClicked: displayTab.selectedMonScale = scaleChip.modelData
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: "VRR"
                    color: AetherBridge.primary
                    font.pixelSize: 11
                    font.bold: true
                }

                AetherButton {
                    text: "Off"
                    active: displayTab.selectedMonVrr === "off"
                    onClicked: displayTab.selectedMonVrr = "off"
                }

                AetherButton {
                    text: "On"
                    active: displayTab.selectedMonVrr === "on"
                    onClicked: displayTab.selectedMonVrr = "on"
                }

                AetherButton {
                    text: "Fullscreen"
                    active: displayTab.selectedMonVrr === "fullscreen_only"
                    onClicked: displayTab.selectedMonVrr = "fullscreen_only"
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    icon: "\uf00c"
                    text: "Aplicar"
                    active: true
                    enabledState: displayTab.selectedMonitorName.length > 0
                        && displayTab.selectedMonW > 0
                        && displayTab.selectedMonH > 0
                        && displayTab.selectedMonHz > 0
                        && !AetherBridge.monitorConfirmPending
                    onClicked: AetherBridge.requestApplyMonitorConfig(
                        displayTab.selectedMonitorName,
                        displayTab.selectedMonW,
                        displayTab.selectedMonH,
                        displayTab.selectedMonHz,
                        displayTab.selectedMonScale,
                        displayTab.selectedMonVrr
                    )
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: edidCol.implicitHeight + 24
        padding: 12

        ColumnLayout {
            id: edidCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf108"
                    text: AetherI18n.t("monitor_profiles_title")
                    iconColor: displayTab.safeAccent
                    textColor: displayTab.safeAccent
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }

                Rectangle {
                    visible: AetherBridge.monitorTopologyKey.length > 0
                    implicitWidth: topoBadgeText.implicitWidth + 12
                    implicitHeight: 20
                    radius: displayTab.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline

                    Text {
                        id: topoBadgeText
                        anchors.centerIn: parent
                        text: AetherI18n.t("monitor_topology_label") + ": " + AetherBridge.monitorTopologyKey.slice(0, 8)
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.features: ({ "tnum": 1 })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: AetherI18n.t("monitor_presentation_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                    font.bold: true
                }

                AetherButton {
                    text: AetherI18n.t("monitor_present_extend")
                    active: AetherBridge.presentationMode !== "mirror"
                    enabledState: Boolean(AetherBridge.monitorMirrorSupported)
                    onClicked: AetherBridge.requestSetPresentationMode("extend")
                }

                AetherButton {
                    text: AetherI18n.t("monitor_present_mirror")
                    active: AetherBridge.presentationMode === "mirror"
                    enabledState: displayTab.canMirror
                    onClicked: AetherBridge.requestSetPresentationMode("mirror")
                }

                Item { Layout.fillWidth: true }
            }

            Text {
                visible: !displayTab.canMirror
                Layout.fillWidth: true
                text: AetherBridge.monitorMirrorSupported
                    ? AetherI18n.t("monitor_mirror_single_hint")
                    : AetherI18n.t("monitor_mirror_unsupported_hint")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
                wrapMode: Text.WordWrap
            }

            Repeater {
                model: displayTab.connectedFingerprints

                RowLayout {
                    id: fpRow
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: String(fpRow.modelData.connector || "")
                        color: displayTab.safeAccent
                        font.pixelSize: 11
                        font.bold: true
                    }

                    Text {
                        Layout.fillWidth: true
                        text: [fpRow.modelData.make, fpRow.modelData.model, fpRow.modelData.serial]
                            .filter(function (part) { return part && String(part).length > 0 })
                            .join(" ")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        elide: Text.ElideRight
                    }

                    Text {
                        text: String(fpRow.modelData.edid_hash || "").slice(0, 8)
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.features: ({ "tnum": 1 })
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 30
                    radius: displayTab.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: labelInput.activeFocus ? displayTab.safeAccent : AetherBridge.outline

                    TextInput {
                        id: labelInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: TextInput.AlignVCenter
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        clip: true
                        text: displayTab.draftProfileLabel
                        onTextChanged: displayTab.draftProfileLabel = text
                    }

                    Text {
                        anchors.left: parent.left
                        anchors.leftMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        visible: labelInput.text.length === 0
                        text: AetherI18n.t("monitor_profile_label_placeholder")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                    }
                }

                AetherButton {
                    icon: "\uf0c7"
                    text: AetherI18n.t("monitor_profile_save")
                    active: true
                    enabledState: AetherBridge.monitorTopologyKey.length > 0
                    onClicked: {
                        AetherBridge.requestUpsertMonitorProfile(displayTab.draftProfileLabel, AetherBridge.presentationMode)
                        displayTab.draftProfileLabel = ""
                    }
                }
            }

            Text {
                visible: displayTab.edidProfiles.length === 0
                Layout.fillWidth: true
                text: AetherI18n.t("monitor_profiles_empty")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 10
            }

            Repeater {
                model: displayTab.edidProfiles

                Rectangle {
                    id: profileCard
                    required property var modelData
                    readonly property bool isActive: String(profileCard.modelData.topology_key || "") === AetherBridge.activeMonitorProfileKey
                    Layout.fillWidth: true
                    implicitHeight: 36
                    radius: displayTab.rowRadius
                    color: profileCard.isActive ? AetherBridge.primarySubtle : AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: profileCard.isActive ? displayTab.safeAccent : AetherBridge.outline

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 6
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            text: String(profileCard.modelData.label || profileCard.modelData.topology_key || "")
                            color: profileCard.isActive ? displayTab.safeAccent : AetherBridge.onSurface
                            font.pixelSize: 11
                            font.bold: profileCard.isActive
                            elide: Text.ElideRight
                        }

                        Text {
                            visible: profileCard.isActive
                            text: AetherI18n.t("monitor_profile_active_badge")
                            color: displayTab.safeAccent
                            font.pixelSize: 9
                            font.bold: true
                        }

                        Text {
                            text: String(profileCard.modelData.topology_key || "").slice(0, 8)
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.features: ({ "tnum": 1 })
                        }

                        AetherButton {
                            text: AetherI18n.t("monitor_profile_apply")
                            active: false
                            onClicked: AetherBridge.requestApplyMonitorProfile(String(profileCard.modelData.topology_key || ""))
                        }

                        AetherButton {
                            text: AetherI18n.t("monitor_profile_delete")
                            active: false
                            onClicked: AetherBridge.requestDeleteMonitorProfile(String(profileCard.modelData.topology_key || ""))
                        }
                    }
                }
            }
        }
    }
}

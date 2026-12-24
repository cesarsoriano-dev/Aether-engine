pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: gamingTab

    spacing: 12

    property string draftAppId: ""
    property string draftLabel: ""
    property string draftVrr: "fullscreen_only"
    property bool draftTearing: false
    property string draftProfile: "performance"
    property bool draftKbdLock: true
    property string validationError: ""

    readonly property var sessionObj: AetherBridge.gameSession || ({ active: false, keyboard_lock_active: false, keyboard_lock_supported: false, keyboard_lock_escape_chord: "SUPER + SHIFT + Escape", last_restore_ms: null })
    readonly property var profilesList: Array.isArray(AetherBridge.gamingProfiles) ? AetherBridge.gamingProfiles : []
    readonly property bool isSessionActive: Boolean(gamingTab.sessionObj.active)
    readonly property bool isKbdLocked: Boolean(gamingTab.sessionObj.keyboard_lock_active)
    readonly property bool isKbdLockSupported: Boolean(gamingTab.sessionObj.keyboard_lock_supported)
    readonly property string escapeChord: String(gamingTab.sessionObj.keyboard_lock_escape_chord || "SUPER + SHIFT + Escape")
    readonly property string lastRestoreLabel: {
        const val = gamingTab.sessionObj.last_restore_ms
        if (val === null || val === undefined || isNaN(Number(val))) {
            return AetherI18n.t("gaming_restore_na")
        }
        return Number(val).toFixed(2) + " ms"
    }
    readonly property int rowRadius: AetherBridge.isPixelArtTheme ? 3 : 8
    readonly property real accentLum: 0.2126 * AetherBridge.accentLabel.r + 0.7152 * AetherBridge.accentLabel.g + 0.0722 * AetherBridge.accentLabel.b
    readonly property real surfaceLum: 0.2126 * AetherBridge.surfaceColor.r + 0.7152 * AetherBridge.surfaceColor.g + 0.0722 * AetherBridge.surfaceColor.b
    readonly property color safeAccent: Math.abs(gamingTab.accentLum - gamingTab.surfaceLum) < 0.24
        ? AetherBridge.onSurface
        : AetherBridge.accentLabel

    function loadProfileIntoDraft(entry) {
        if (!entry) return
        gamingTab.draftAppId = String(entry.steam_app_id || "")
        gamingTab.draftLabel = String(entry.label || "")
        gamingTab.draftVrr = entry.vrr_mode ? String(entry.vrr_mode) : "none"
        gamingTab.draftTearing = Boolean(entry.allow_tearing)
        gamingTab.draftProfile = entry.performance_profile ? String(entry.performance_profile) : "none"
        gamingTab.draftKbdLock = Boolean(entry.keyboard_lock)
        gamingTab.validationError = ""
    }

    function saveDraftProfile() {
        const trimmed = gamingTab.draftAppId.trim()
        if (!/^[0-9]{1,16}$/.test(trimmed) || /^0+$/.test(trimmed)) {
            gamingTab.validationError = AetherI18n.t("gaming_invalid_app_id")
            return
        }
        gamingTab.validationError = ""
        const rule = {
            steam_app_id: trimmed,
            label: gamingTab.draftLabel.trim(),
            vrr_mode: gamingTab.draftVrr === "none" ? null : gamingTab.draftVrr,
            allow_tearing: Boolean(gamingTab.draftTearing),
            performance_profile: gamingTab.draftProfile === "none" ? null : gamingTab.draftProfile,
            keyboard_lock: Boolean(gamingTab.draftKbdLock)
        }
        AetherBridge.requestUpsertGamingProfile(rule)
        gamingTab.draftAppId = ""
        gamingTab.draftLabel = ""
    }

    Component.onCompleted: AetherBridge.requestGetGamingStatus()

    Text {
        text: AetherI18n.t("nav_gaming")
        color: AetherBridge.onSurface
        font.pixelSize: 16
        font.bold: true
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: perfCol.implicitHeight + 24
        padding: 12

        ColumnLayout {
            id: perfCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            Text {
                text: AetherI18n.t("power_profile")
                color: gamingTab.safeAccent
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf06c"
                    text: AetherI18n.t("profile_eco")
                    active: AetherBridge.performanceProfile === "power_saver"
                    onClicked: AetherBridge.requestSetPerformanceProfile("power_saver")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf24e"
                    text: AetherI18n.t("profile_balanced")
                    active: AetherBridge.performanceProfile === "balanced"
                    onClicked: AetherBridge.requestSetPerformanceProfile("balanced")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf0e7"
                    text: AetherI18n.t("profile_performance")
                    active: AetherBridge.performanceProfile === "performance"
                    onClicked: AetherBridge.requestSetPerformanceProfile("performance")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: sessionCol.implicitHeight + 24
        padding: 12

        ColumnLayout {
            id: sessionCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherIconLabel {
                    icon: "\uf11b"
                    text: AetherI18n.t("gaming_session_title")
                    iconColor: gamingTab.safeAccent
                    textColor: gamingTab.safeAccent
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    fillText: true
                    Layout.fillWidth: true
                }

                Rectangle {
                    implicitWidth: statusLbl.implicitWidth + 14
                    implicitHeight: 22
                    radius: gamingTab.rowRadius
                    color: gamingTab.isSessionActive ? AetherBridge.primarySubtle : AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: gamingTab.isSessionActive ? gamingTab.safeAccent : AetherBridge.outline

                    Text {
                        id: statusLbl
                        anchors.centerIn: parent
                        text: gamingTab.isSessionActive
                            ? (String(gamingTab.sessionObj.profile_label || gamingTab.sessionObj.steam_app_id || "Active"))
                            : AetherI18n.t("gaming_session_idle")
                        color: gamingTab.isSessionActive ? gamingTab.safeAccent : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        font.bold: true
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
                        text: AetherI18n.t("gaming_kbd_lock_label")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.bold: true
                    }

                    Text {
                        Layout.fillWidth: true
                        text: gamingTab.isKbdLockSupported
                            ? AetherI18n.t("gaming_kbd_lock_hint").replace("{chord}", gamingTab.escapeChord)
                            : AetherI18n.t("gaming_kbd_lock_unsupported")
                        color: AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                        wrapMode: Text.WordWrap
                    }
                }

                AetherSwitch {
                    enabled: gamingTab.isKbdLockSupported
                    checked: gamingTab.isKbdLocked
                    onToggled: function (checked) {
                        AetherBridge.requestSetGameKeyboardLock(checked)
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: AetherI18n.t("gaming_restore_latency")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                Text {
                    text: gamingTab.lastRestoreLabel
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.bold: true
                    font.features: ({ "tnum": 1 })
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: profilesCol.implicitHeight + 24
        padding: 12

        ColumnLayout {
            id: profilesCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            Text {
                text: AetherI18n.t("gaming_profiles_title")
                color: gamingTab.safeAccent
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.preferredWidth: 140
                    implicitHeight: 32
                    radius: gamingTab.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: appIdField.activeFocus ? gamingTab.safeAccent : AetherBridge.outline

                    Controls.TextField {
                        id: appIdField
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        text: gamingTab.draftAppId
                        placeholderText: AetherI18n.t("gaming_app_id_ph")
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        font.family: "monospace"
                        background: null
                        onTextEdited: {
                            gamingTab.draftAppId = text
                            gamingTab.validationError = ""
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 32
                    radius: gamingTab.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: labelField.activeFocus ? gamingTab.safeAccent : AetherBridge.outline

                    Controls.TextField {
                        id: labelField
                        anchors.fill: parent
                        anchors.leftMargin: 8
                        anchors.rightMargin: 8
                        text: gamingTab.draftLabel
                        placeholderText: AetherI18n.t("gaming_label_ph")
                        color: AetherBridge.onSurface
                        placeholderTextColor: AetherBridge.onSurfaceMuted
                        font.pixelSize: 11
                        background: null
                        onTextEdited: gamingTab.draftLabel = text
                    }
                }

                AetherButton {
                    variant: "primary"
                    implicitHeight: 32
                    horizontalPadding: 14
                    text: AetherI18n.t("gaming_save_profile")
                    onClicked: gamingTab.saveDraftProfile()
                }
            }

            Text {
                visible: gamingTab.validationError.length > 0
                text: gamingTab.validationError
                color: AetherBridge.dangerColor
                font.pixelSize: 10
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: "VRR"
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 10
                    font.bold: true
                }

                AetherButton {
                    implicitHeight: 26; fontSize: 10; horizontalPadding: 8
                    text: AetherI18n.t("gaming_vrr_off")
                    active: gamingTab.draftVrr === "off"
                    onClicked: gamingTab.draftVrr = "off"
                }
                AetherButton {
                    implicitHeight: 26; fontSize: 10; horizontalPadding: 8
                    text: AetherI18n.t("gaming_vrr_on")
                    active: gamingTab.draftVrr === "on"
                    onClicked: gamingTab.draftVrr = "on"
                }
                AetherButton {
                    implicitHeight: 26; fontSize: 10; horizontalPadding: 8
                    text: AetherI18n.t("gaming_vrr_fullscreen")
                    active: gamingTab.draftVrr === "fullscreen_only"
                    onClicked: gamingTab.draftVrr = "fullscreen_only"
                }

                Item { Layout.fillWidth: true }

                AetherButton {
                    implicitHeight: 26; fontSize: 10; horizontalPadding: 8
                    text: AetherI18n.t("gaming_tearing")
                    active: gamingTab.draftTearing
                    onClicked: gamingTab.draftTearing = !gamingTab.draftTearing
                }

                AetherButton {
                    implicitHeight: 26; fontSize: 10; horizontalPadding: 8
                    icon: "\uf023"
                    text: AetherI18n.t("gaming_lock_short")
                    active: gamingTab.draftKbdLock
                    onClicked: gamingTab.draftKbdLock = !gamingTab.draftKbdLock
                }
            }

            Text {
                visible: gamingTab.profilesList.length === 0
                text: AetherI18n.t("gaming_profiles_empty")
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
            }

            Repeater {
                model: gamingTab.profilesList

                delegate: Rectangle {
                    id: profRow
                    required property var modelData
                    readonly property string appId: String(modelData && modelData.steam_app_id ? modelData.steam_app_id : "")
                    readonly property string label: String(modelData && modelData.label ? modelData.label : "")
                    Layout.fillWidth: true
                    implicitHeight: 38
                    radius: gamingTab.rowRadius
                    color: AetherBridge.surfaceContainer
                    border.width: 1
                    border.color: AetherBridge.outline

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 8

                        Text {
                            text: profRow.appId
                            color: gamingTab.safeAccent
                            font.pixelSize: 11
                            font.bold: true
                            font.family: "monospace"
                        }

                        Text {
                            Layout.fillWidth: true
                            text: profRow.label.length > 0 ? profRow.label : "Steam App"
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }

                        Text {
                            text: (profRow.modelData.vrr_mode ? ("VRR:" + String(profRow.modelData.vrr_mode)) : "")
                                + (profRow.modelData.allow_tearing ? " · Tearing" : "")
                                + (profRow.modelData.keyboard_lock ? " · Lock" : "")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 9
                        }

                        AetherButton {
                            variant: "ghost"
                            implicitHeight: 26
                            horizontalPadding: 8
                            fontSize: 10
                            text: AetherI18n.t("gaming_edit")
                            onClicked: gamingTab.loadProfileIntoDraft(profRow.modelData)
                        }

                        AetherButton {
                            variant: "ghost"
                            implicitHeight: 26
                            horizontalPadding: 8
                            fontSize: 10
                            icon: "\uf1f8"
                            onClicked: AetherBridge.requestDeleteGamingProfile(profRow.appId)
                        }
                    }
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: pointerCol.implicitHeight + 24
        padding: 12

        ColumnLayout {
            id: pointerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            Text {
                text: AetherI18n.t("pointer_accel")
                color: gamingTab.safeAccent
                font.pixelSize: 12
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf05b"
                    text: AetherI18n.t("accel_flat")
                    active: AetherBridge.pointerAccel === "flat"
                    onClicked: AetherBridge.requestSetPointerAccel("flat")
                }

                AetherButton {
                    Layout.fillWidth: true
                    icon: "\uf245"
                    text: AetherI18n.t("accel_adaptive")
                    active: AetherBridge.pointerAccel === "adaptive"
                    onClicked: AetherBridge.requestSetPointerAccel("adaptive")
                }
            }
        }
    }

    AetherGlassCard {
        Layout.fillWidth: true
        implicitHeight: motionCol.implicitHeight + 24
        padding: 12

        ColumnLayout {
            id: motionCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            spacing: 10

            RowLayout {
                Layout.fillWidth: true

                AetherIconLabel {
                    icon: "\uf0e7"
                    text: AetherI18n.t("motion_title")
                    iconColor: gamingTab.safeAccent
                    textColor: gamingTab.safeAccent
                    iconSize: 13
                    fontSize: 12
                    bold: true
                    gap: 7
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    visible: AetherBridge.effectiveMotionMs === 0
                        && AetherBridge.motionPreference !== "disabled"
                    implicitWidth: autoOffText.implicitWidth + 14
                    implicitHeight: 20
                    radius: 10
                    color: AetherBridge.primarySubtle
                    border.width: 1
                    border.color: AetherBridge.warningColor

                    Text {
                        id: autoOffText
                        anchors.centerIn: parent
                        text: AetherI18n.t("motion_auto_off")
                        color: AetherBridge.warningColor
                        font.pixelSize: 10
                        font.bold: true
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("motion_full") + " (180 ms)"
                    active: AetherBridge.motionPreference === "full"
                    onClicked: AetherBridge.requestSetMotionPreference("full")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("motion_reduced") + " (90 ms)"
                    active: AetherBridge.motionPreference === "reduced"
                    onClicked: AetherBridge.requestSetMotionPreference("reduced")
                }

                AetherButton {
                    Layout.fillWidth: true
                    text: AetherI18n.t("motion_disabled") + " (0 ms)"
                    active: AetherBridge.motionPreference === "disabled"
                    onClicked: AetherBridge.requestSetMotionPreference("disabled")
                }
            }
        }
    }
}

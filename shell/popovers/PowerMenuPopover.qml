pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import "../bridge"
import "../components"

AetherPopoverHost {
    id: powerPopup

    horizontalAlign: "end"
    verticalAlign: "end"
    barClearance: 10
    cardWidth: 316
    cardHeight: Math.max(216, powerCol.implicitHeight + powerPopup.cardPadding * 2 + 4)
    cardPadding: 14
    cardRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(16, Math.min(22, AetherBridge.geometryRounding))

    property string pendingAction: ""

    readonly property string sessionUser: {
        const profName = AetherBridge.userProfile && AetherBridge.userProfile.display_name
            ? String(AetherBridge.userProfile.display_name).trim()
            : ""
        if (profName.length > 0) {
            return profName
        }
        const raw = String(Quickshell.env("USER") || "").trim()
        return raw.length > 0 ? raw : AetherI18n.t("session_title")
    }
    readonly property string sessionSubtitle: {
        const desktop = String(Quickshell.env("XDG_CURRENT_DESKTOP") || "").trim()
        if (desktop.length > 0) {
            return desktop.split(":")[0]
        }
        return AetherI18n.t("session_active_label")
    }
    readonly property int tileRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(10, Math.min(14, AetherBridge.geometryRounding - 4))

    function runPowerAction(action) {
        powerPopup.pendingAction = ""
        AetherBridge.requestSystemPowerAction(action)
        powerPopup.closeRequested()
    }

    function triggerLogout() {
        powerPopup.pendingAction = ""
        AetherBridge.requestLogoutSession()
        powerPopup.closeRequested()
    }

    function triggerLock() {
        powerPopup.pendingAction = ""
        AetherBridge.requestLockSession()
        powerPopup.closeRequested()
    }

    ColumnLayout {
        id: powerCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 42
                radius: powerPopup.tileRadius
                color: accountHeaderArea.containsMouse
                    ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.08)
                    : "transparent"

                Behavior on color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 4
                    anchors.rightMargin: 6
                    spacing: 10

                    AetherAvatar {
                        avatarSize: 34
                        avatarPath: String((AetherBridge.userProfile && AetherBridge.userProfile.avatar_path) || "")
                        staticPath: String((AetherBridge.userProfile && (AetherBridge.userProfile.avatar_thumb_path || AetherBridge.userProfile.avatar_static_path)) || "")
                        isAnimated: Boolean(AetherBridge.userProfile && AetherBridge.userProfile.avatar_is_animated)
                        playbackAllowed: powerPopup.visible
                        displayName: powerPopup.sessionUser
                        ringStyle: String((AetherBridge.userProfile && AetherBridge.userProfile.avatar_ring_style) || "accent_ring")
                        cacheBust: AetherBridge.userProfileRevision
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1

                        Text {
                            Layout.fillWidth: true
                            text: powerPopup.sessionUser
                            color: AetherBridge.onSurface
                            font.pixelSize: 13
                            font.weight: Font.Bold
                            elide: Text.ElideRight
                        }

                        Text {
                            Layout.fillWidth: true
                            text: powerPopup.sessionSubtitle
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 10
                            font.weight: Font.Medium
                            elide: Text.ElideRight
                        }
                    }

                    Text {
                        text: AetherBridge.isRtl ? "\uf053" : "\uf054"
                        color: accountHeaderArea.containsMouse ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                        font.pixelSize: 10
                    }
                }

                MouseArea {
                    id: accountHeaderArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        powerPopup.pendingAction = ""
                        powerPopup.closeRequested()
                        AetherBridge.requestOpenSettingsSection("account")
                    }
                }
            }

            Rectangle {
                implicitWidth: 26
                implicitHeight: 26
                radius: AetherBridge.isPixelArtTheme ? 4 : 8
                color: closeBtnArea.containsMouse
                    ? Qt.rgba(AetherBridge.onSurface.r, AetherBridge.onSurface.g, AetherBridge.onSurface.b, 0.12)
                    : "transparent"

                Behavior on color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                Text {
                    anchors.centerIn: parent
                    text: "\uf00d"
                    color: closeBtnArea.containsMouse ? AetherBridge.onSurface : AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                MouseArea {
                    id: closeBtnArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerPopup.closeRequested()
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                id: lockTile
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 54
                radius: powerPopup.tileRadius
                color: Qt.rgba(
                    AetherBridge.safeAccent.r,
                    AetherBridge.safeAccent.g,
                    AetherBridge.safeAccent.b,
                    lockArea.containsMouse ? 0.24 : 0.15
                )
                border.width: 1
                border.color: Qt.rgba(
                    AetherBridge.safeAccent.r,
                    AetherBridge.safeAccent.g,
                    AetherBridge.safeAccent.b,
                    lockArea.containsMouse ? 0.72 : 0.42
                )

                Behavior on color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }
                Behavior on border.color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                RowLayout {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 16, implicitWidth)
                    spacing: 8

                    Text {
                        text: "\uf023"
                        color: AetherBridge.safeAccent
                        font.pixelSize: 14
                    }

                    Text {
                        text: AetherI18n.t("lock_short")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }
                }

                MouseArea {
                    id: lockArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerPopup.triggerLock()
                }
            }

            Rectangle {
                id: logoutTile
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 54
                radius: powerPopup.tileRadius
                color: logoutArea.containsMouse
                    ? Qt.rgba(
                        AetherBridge.safeAccent.r,
                        AetherBridge.safeAccent.g,
                        AetherBridge.safeAccent.b,
                        0.12
                    )
                    : AetherBridge.glassPillBg
                border.width: 1
                border.color: logoutArea.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                Behavior on color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }
                Behavior on border.color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                RowLayout {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 16, implicitWidth)
                    spacing: 8

                    Text {
                        text: "\uf2f5"
                        color: logoutArea.containsMouse ? AetherBridge.safeAccent : AetherBridge.onSurface
                        font.pixelSize: 14
                    }

                    Text {
                        text: AetherI18n.t("logout_session")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }
                }

                MouseArea {
                    id: logoutArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerPopup.triggerLogout()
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
            Layout.fillWidth: true
            text: AetherI18n.t("power_energy_section")
            color: AetherBridge.onSurfaceMuted
            font.pixelSize: 10
            font.weight: Font.DemiBold
            font.letterSpacing: 0.6
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                id: suspendTile
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 62
                radius: powerPopup.tileRadius
                color: suspendArea.containsMouse
                    ? Qt.rgba(
                        AetherBridge.safeAccent.r,
                        AetherBridge.safeAccent.g,
                        AetherBridge.safeAccent.b,
                        0.12
                    )
                    : AetherBridge.glassPillBg
                border.width: 1
                border.color: suspendArea.containsMouse ? AetherBridge.outlineHover : AetherBridge.outline

                Behavior on color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }
                Behavior on border.color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    width: parent.width - 10
                    spacing: 5

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: "\uf186"
                        color: suspendArea.containsMouse ? AetherBridge.safeAccent : AetherBridge.onSurface
                        font.pixelSize: 15
                    }

                    Text {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        text: AetherI18n.t("suspend")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        elide: Text.ElideRight
                    }
                }

                MouseArea {
                    id: suspendArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerPopup.runPowerAction("suspend")
                }
            }

            Rectangle {
                id: rebootTile
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 62
                radius: powerPopup.tileRadius
                readonly property bool isPending: powerPopup.pendingAction === "reboot"
                color: (rebootArea.containsMouse || rebootTile.isPending)
                    ? Qt.rgba(
                        AetherBridge.warningColor.r,
                        AetherBridge.warningColor.g,
                        AetherBridge.warningColor.b,
                        rebootTile.isPending ? 0.22 : 0.14
                    )
                    : AetherBridge.glassPillBg
                border.width: 1
                border.color: (rebootArea.containsMouse || rebootTile.isPending)
                    ? Qt.rgba(
                        AetherBridge.warningColor.r,
                        AetherBridge.warningColor.g,
                        AetherBridge.warningColor.b,
                        0.68
                    )
                    : AetherBridge.outline

                Behavior on color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }
                Behavior on border.color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    width: parent.width - 10
                    spacing: 5

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: "\uf01e"
                        color: (rebootArea.containsMouse || rebootTile.isPending)
                            ? AetherBridge.warningColor
                            : AetherBridge.onSurface
                        font.pixelSize: 15
                    }

                    Text {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        text: AetherI18n.t("reboot")
                        color: AetherBridge.onSurface
                        font.pixelSize: 11
                        font.weight: Font.Medium
                        elide: Text.ElideRight
                    }
                }

                MouseArea {
                    id: rebootArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerPopup.pendingAction = (powerPopup.pendingAction === "reboot" ? "" : "reboot")
                }
            }

            Rectangle {
                id: poweroffTile
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: 62
                radius: powerPopup.tileRadius
                readonly property bool isPending: powerPopup.pendingAction === "poweroff"
                color: Qt.rgba(
                    AetherBridge.dangerColor.r,
                    AetherBridge.dangerColor.g,
                    AetherBridge.dangerColor.b,
                    poweroffTile.isPending ? 0.26 : (poweroffArea.containsMouse ? 0.20 : 0.10)
                )
                border.width: 1
                border.color: Qt.rgba(
                    AetherBridge.dangerColor.r,
                    AetherBridge.dangerColor.g,
                    AetherBridge.dangerColor.b,
                    (poweroffArea.containsMouse || poweroffTile.isPending) ? 0.78 : 0.36
                )

                Behavior on color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }
                Behavior on border.color {
                    ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    width: parent.width - 10
                    spacing: 5

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: "\uf011"
                        color: AetherBridge.dangerColor
                        font.pixelSize: 15
                    }

                    Text {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        text: AetherI18n.t("poweroff")
                        color: AetherBridge.dangerColor
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }
                }

                MouseArea {
                    id: poweroffArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: powerPopup.pendingAction = (powerPopup.pendingAction === "poweroff" ? "" : "poweroff")
                }
            }
        }

        Rectangle {
            id: confirmBar
            visible: powerPopup.pendingAction.length > 0
            Layout.fillWidth: true
            implicitHeight: confirmRow.implicitHeight + 14
            radius: powerPopup.tileRadius
            readonly property color accentTone: powerPopup.pendingAction === "reboot"
                ? AetherBridge.warningColor
                : AetherBridge.dangerColor
            color: Qt.rgba(confirmBar.accentTone.r, confirmBar.accentTone.g, confirmBar.accentTone.b, 0.12)
            border.width: 1
            border.color: Qt.rgba(confirmBar.accentTone.r, confirmBar.accentTone.g, confirmBar.accentTone.b, 0.55)

            RowLayout {
                id: confirmRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.leftMargin: 10
                anchors.rightMargin: 8
                spacing: 6

                Text {
                    Layout.fillWidth: true
                    text: powerPopup.pendingAction === "reboot"
                        ? AetherI18n.t("confirm_reboot")
                        : AetherI18n.t("confirm_poweroff")
                    color: AetherBridge.onSurface
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                }

                AetherButton {
                    text: AetherI18n.t("cancel")
                    variant: "ghost"
                    fontSize: 11
                    implicitHeight: 26
                    horizontalPadding: 8
                    onClicked: powerPopup.pendingAction = ""
                }

                AetherButton {
                    text: AetherI18n.t("confirm")
                    variant: "danger"
                    fontSize: 11
                    implicitHeight: 26
                    horizontalPadding: 10
                    onClicked: powerPopup.runPowerAction(powerPopup.pendingAction)
                }
            }
        }

        Rectangle {
            visible: AetherBridge.powerActionError.length > 0
            Layout.fillWidth: true
            implicitHeight: powerErrRow.implicitHeight + 14
            radius: powerPopup.tileRadius
            color: Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.12)
            border.width: 1
            border.color: Qt.rgba(AetherBridge.dangerColor.r, AetherBridge.dangerColor.g, AetherBridge.dangerColor.b, 0.55)

            RowLayout {
                id: powerErrRow
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.leftMargin: 10
                anchors.rightMargin: 8
                spacing: 8

                Text {
                    text: "\uf071"
                    color: AetherBridge.dangerColor
                    font.pixelSize: 11
                }

                Text {
                    Layout.fillWidth: true
                    text: AetherBridge.powerActionError
                    color: AetherBridge.onSurface
                    font.pixelSize: 10
                    wrapMode: Text.WordWrap
                    maximumLineCount: 3
                }
            }
        }
    }
}

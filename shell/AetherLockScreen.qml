pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Window
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Services.Pam
import Quickshell.Services.UPower
import Quickshell.Wayland
import Quickshell.Widgets
import "bridge"
import "components"

// Native Wayland Lockscreen over ext-session-lock-v1 + PAM (zero hyprlock dependency).
// Lazy-mounted under Loader in shell.qml -> 0 MB RSS/VRAM and 0 FPS when unlocked.
Item {
    id: lockRoot

    signal unlocked()

    property string sharedPassword: ""
    property string pendingPassword: ""
    property bool authenticating: false
    property string errorMessage: ""
    property int shakeRevision: 0

    readonly property string currentUser: Quickshell.env("USER") || "linux"
    readonly property string petAssetUrl: AetherBridge.toFileUrl(AetherBridge.resolvedPetAsset)
    readonly property bool hasBattery: UPower.displayDevice.ready && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: Math.round(UPower.displayDevice.percentage * 100)
    readonly property bool batteryCharging: UPower.displayDevice.state === UPowerDeviceState.Charging

    readonly property MprisPlayer activePlayer: {
        const players = Mpris.players.values
        for (let i = 0; i < players.length; i++) {
            if (players[i] && players[i].isPlaying) {
                return players[i]
            }
        }
        return players.length > 0 ? players[0] : null
    }

    function formattedTime() {
        const dt = lockClock.date
        if (!dt) {
            return "--:--"
        }
        const fmt = AetherBridge.clockWidgetFormat === "hour12" ? "hh:mm AP" : "HH:mm"
        return Qt.formatDateTime(dt, fmt)
    }

    function formattedDate() {
        const dt = lockClock.date
        if (!dt) {
            return ""
        }
        return AetherI18n.formatDateLong(dt)
    }

    function passwordPlaceholder() {
        const lang = AetherBridge.uiLanguage
        if (lang === "en") return "Password..."
        if (lang === "de") return "Passwort..."
        if (lang === "pt") return "Senha..."
        if (lang === "fr") return "Mot de passe..."
        if (lang === "it") return "Password..."
        if (lang === "qu") return "Yaykuna simi..."
        return "Contraseña..."
    }

    function authFailedMessage() {
        const lang = AetherBridge.uiLanguage
        if (lang === "en") return "Incorrect password"
        if (lang === "de") return "Falsches Passwort"
        if (lang === "pt") return "Senha incorreta"
        if (lang === "fr") return "Mot de passe incorrect"
        if (lang === "it") return "Password errata"
        if (lang === "qu") return "Mana allin yaykuna simi"
        return "Contraseña incorrecta"
    }

    function clearSecrets() {
        lockRoot.sharedPassword = ""
        lockRoot.pendingPassword = ""
    }

    function submitPassword() {
        if (lockRoot.authenticating) {
            return
        }
        const entered = lockRoot.sharedPassword
        if (entered.length === 0) {
            lockRoot.shakeRevision += 1
            return
        }

        lockRoot.errorMessage = ""
        lockRoot.authenticating = true
        lockRoot.pendingPassword = entered
        lockRoot.sharedPassword = ""

        if (pam.active) {
            if (pam.responseRequired) {
                const secret = lockRoot.pendingPassword
                lockRoot.pendingPassword = ""
                pam.respond(secret)
            }
            return
        }

        pam.start()
    }

    function performUnlock() {
        lockRoot.clearSecrets()
        lockRoot.authenticating = false
        lockRoot.errorMessage = ""
        if (typeof lock.unlock === "function") {
            lock.unlock()
        }
        lock.locked = false
        Qt.callLater(lockRoot.unlocked)
    }

    Component.onDestruction: {
        lockRoot.clearSecrets()
        if (pam.active) {
            pam.abort()
        }
    }

    // Zero-Idle minute clock (0 FPS between minute boundaries).
    SystemClock {
        id: lockClock
        precision: SystemClock.Minutes
        enabled: true
    }

    // Native Linux PAM authentication context (service: /etc/pam.d/login).
    PamContext {
        id: pam
        config: "login"

        onPamMessage: {
            if (pam.responseRequired) {
                const secret = lockRoot.pendingPassword
                lockRoot.pendingPassword = ""
                pam.respond(secret)
            }
        }

        onCompleted: function (result) {
            lockRoot.authenticating = false
            lockRoot.pendingPassword = ""

            if (result === PamResult.Success) {
                lockRoot.performUnlock()
                return
            }

            lockRoot.sharedPassword = ""
            lockRoot.errorMessage = lockRoot.authFailedMessage()
            lockRoot.shakeRevision += 1
        }
    }

    // ext-session-lock-v1 lock covering every connected Wayland monitor.
    WlSessionLock {
        id: lock
        locked: true

        WlSessionLockSurface {
            id: lockSurface

            readonly property string monitorName: lockSurface.screen ? String(lockSurface.screen.name) : ""
            readonly property var wallpaperEntry: {
                const map = AetherBridge.wallpapers
                if (map && lockSurface.monitorName.length > 0 && map[lockSurface.monitorName]) {
                    return map[lockSurface.monitorName]
                }
                return AetherBridge.wallpaperForMonitor(lockSurface.monitorName)
            }
            readonly property string wallpaperUrl: AetherBridge.resolveWallpaperUrl(lockSurface.wallpaperEntry)

            property bool entered: false

            Component.onCompleted: {
                lockSurface.entered = true
                passwordInput.forceActiveFocus()
            }

            Component.onDestruction: {
                const win = surfaceRoot.Window.window
                if (win) {
                    win.releaseResources()
                }
            }

            Connections {
                target: lockRoot
                function onShakeRevisionChanged() {
                    if (lockRoot.shakeRevision > 0) {
                        shakeAnim.restart()
                        passwordInput.forceActiveFocus()
                    }
                }
            }

            Item {
                id: surfaceRoot
                anchors.fill: parent

                // Solid theme surface fallback while wallpaper decodes asynchronously.
                Rectangle {
                    anchors.fill: parent
                    color: AetherBridge.surfaceColor
                }

                // Active wallpaper with static MultiEffect Gaussian blur (0 FPS at rest).
                Image {
                    id: bgWallpaper
                    anchors.fill: parent
                    visible: lockSurface.wallpaperUrl.length > 0
                    source: lockSurface.wallpaperUrl
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                    sourceSize.width: Math.max(1, surfaceRoot.width)
                    sourceSize.height: Math.max(1, surfaceRoot.height)
                    layer.enabled: status === Image.Ready
                    layer.effect: MultiEffect {
                        blurEnabled: true
                        blurMax: 48
                        blur: 0.65
                        saturation: 0.05
                    }
                }

                // Dark translucent Glassmorphism veil ensuring APCA legibility over any wallpaper.
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop {
                            position: 0.0
                            color: Qt.rgba(
                                AetherBridge.surfaceColor.r,
                                AetherBridge.surfaceColor.g,
                                AetherBridge.surfaceColor.b,
                                0.50
                            )
                        }
                        GradientStop {
                            position: 1.0
                            color: Qt.rgba(
                                AetherBridge.surfaceColor.r,
                                AetherBridge.surfaceColor.g,
                                AetherBridge.surfaceColor.b,
                                0.72
                            )
                        }
                    }
                }

                // Clicking anywhere on the locked surface restores focus to the password field.
                MouseArea {
                    anchors.fill: parent
                    onClicked: passwordInput.forceActiveFocus()
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 48, 460)
                    spacing: 22
                    opacity: lockSurface.entered ? 1.0 : 0.0
                    scale: lockSurface.entered ? 1.0 : 0.97

                    Behavior on opacity {
                        NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
                    }
                    Behavior on scale {
                        NumberAnimation { duration: AetherBridge.effectiveMotionMs; easing.type: Easing.OutCubic }
                    }

                    // =================================================================
                    // TOP: Theme Pet / Emblem + Large Typographic Clock + Localized Date
                    // =================================================================
                    ColumnLayout {
                        Layout.alignment: Qt.AlignHCenter
                        spacing: 6

                        Item {
                            Layout.alignment: Qt.AlignHCenter
                            implicitWidth: 64
                            implicitHeight: 64

                            AetherLogo {
                                visible: petPreview.status !== Image.Ready
                                anchors.centerIn: parent
                                size: 54
                            }

                            AnimatedImage {
                                id: petPreview
                                anchors.fill: parent
                                visible: lockRoot.petAssetUrl.length > 0 && status === Image.Ready
                                playing: lockRoot.visible && status === Image.Ready && String(source).length > 0
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true
                                cache: false
                                smooth: true

                                function reloadSource() {
                                    source = ""
                                    const nextUrl = lockRoot.petAssetUrl
                                    if (nextUrl.length > 0) {
                                        Qt.callLater(function() {
                                            if (lockRoot.petAssetUrl === nextUrl) {
                                                petPreview.source = nextUrl
                                            }
                                        })
                                    }
                                }

                                Component.onCompleted: reloadSource()
                                Connections {
                                    target: AetherBridge
                                    function onResolvedPetAssetChanged() {
                                        petPreview.reloadSource()
                                    }
                                }
                            }
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: lockRoot.formattedTime()
                            color: AetherBridge.onSurface
                            font.pixelSize: 84
                            font.weight: Font.Bold
                            font.features: ({ "tnum": 1 })
                            style: Text.Outline
                            styleColor: Qt.rgba(0, 0, 0, 0.42)
                        }

                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: lockRoot.formattedDate()
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 16
                            font.weight: Font.DemiBold
                            style: Text.Outline
                            styleColor: Qt.rgba(0, 0, 0, 0.34)
                        }

                        // Discreet Battery / MPRIS status pill.
                        Rectangle {
                            visible: lockRoot.hasBattery || lockRoot.activePlayer !== null
                            Layout.alignment: Qt.AlignHCenter
                            Layout.topMargin: 6
                            implicitWidth: Math.min(420, statusPillRow.implicitWidth + 26)
                            implicitHeight: 30
                            radius: 15
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: AetherBridge.outline

                            RowLayout {
                                id: statusPillRow
                                anchors.centerIn: parent
                                spacing: 12

                                RowLayout {
                                    visible: lockRoot.hasBattery
                                    spacing: 5

                                    Text {
                                        text: lockRoot.batteryCharging ? "\uf0e7" : "\uf240"
                                        color: AetherBridge.primary
                                        font.pixelSize: 11
                                    }

                                    Text {
                                        text: lockRoot.batteryPercent + "%"
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 11
                                        font.bold: true
                                        font.features: ({ "tnum": 1 })
                                    }
                                }

                                Rectangle {
                                    visible: lockRoot.hasBattery && lockRoot.activePlayer !== null
                                    implicitWidth: 1
                                    implicitHeight: 12
                                    color: AetherBridge.outline
                                }

                                RowLayout {
                                    visible: lockRoot.activePlayer !== null
                                    spacing: 6

                                    Text {
                                        text: lockRoot.activePlayer && lockRoot.activePlayer.isPlaying
                                            ? "\uf001"
                                            : "\uf04c"
                                        color: AetherBridge.primary
                                        font.pixelSize: 11
                                    }

                                    Text {
                                        text: {
                                            const p = lockRoot.activePlayer
                                            if (!p) return ""
                                            const title = String(p.trackTitle || "")
                                            const artist = String(p.trackArtist || "")
                                            if (title.length > 0 && artist.length > 0) {
                                                return title + " · " + artist
                                            }
                                            return title.length > 0 ? title : String(p.identity || "MPRIS")
                                        }
                                        color: AetherBridge.onSurface
                                        font.pixelSize: 11
                                        font.bold: true
                                        elide: Text.ElideRight
                                        Layout.maximumWidth: 230
                                    }
                                }
                            }
                        }
                    }

                    // =================================================================
                    // CENTER: Glassmorphism Auth Card with Shake Feedback
                    // =================================================================
                    Item {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: 344
                        implicitHeight: authCard.implicitHeight

                        property real shakeOffset: 0

                        SequentialAnimation {
                            id: shakeAnim
                            NumberAnimation { target: authCard.parent; property: "shakeOffset"; to: -14; duration: 40; easing.type: Easing.OutQuad }
                            NumberAnimation { target: authCard.parent; property: "shakeOffset"; to: 14; duration: 48; easing.type: Easing.InOutQuad }
                            NumberAnimation { target: authCard.parent; property: "shakeOffset"; to: -10; duration: 44; easing.type: Easing.InOutQuad }
                            NumberAnimation { target: authCard.parent; property: "shakeOffset"; to: 10; duration: 44; easing.type: Easing.InOutQuad }
                            NumberAnimation { target: authCard.parent; property: "shakeOffset"; to: -4; duration: 36; easing.type: Easing.InOutQuad }
                            NumberAnimation { target: authCard.parent; property: "shakeOffset"; to: 0; duration: 36; easing.type: Easing.OutQuad }
                        }

                        AetherGlassCard {
                            id: authCard
                            x: parent.shakeOffset
                            width: parent.width
                            implicitHeight: authCol.implicitHeight + 32
                            padding: 16
                            popoverSurface: true
                            showGlow: true
                            customBorderColor: lockRoot.errorMessage.length > 0
                                ? AetherBridge.dangerColor
                                : "transparent"

                            ColumnLayout {
                                id: authCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                spacing: 12

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8

                                    AetherIconLabel {
                                        icon: "\uf023"
                                        text: lockRoot.currentUser
                                        iconColor: AetherBridge.primary
                                        textColor: AetherBridge.onSurface
                                        iconSize: 13
                                        fontSize: 13
                                        bold: true
                                        tabularNumbers: false
                                        gap: 7
                                    }

                                    Item { Layout.fillWidth: true }

                                    Text {
                                        text: AetherBridge.activeTheme
                                        color: AetherBridge.primary
                                        font.pixelSize: 10
                                        font.bold: true
                                    }
                                }

                                // Password input box bordered with AetherBridge.primary.
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: 42
                                    radius: Math.max(8, AetherBridge.geometryRounding - 4)
                                    color: AetherBridge.glassPillBg
                                    border.width: 1.5
                                    border.color: lockRoot.errorMessage.length > 0
                                        ? AetherBridge.dangerColor
                                        : AetherBridge.primary

                                    Behavior on border.color {
                                        ColorAnimation { duration: AetherBridge.effectiveMotionMs }
                                    }

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 8
                                        spacing: 8

                                        Item {
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true

                                            Text {
                                                anchors.verticalCenter: parent.verticalCenter
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                visible: passwordInput.text.length === 0
                                                text: lockRoot.passwordPlaceholder()
                                                color: AetherBridge.onSurfaceMuted
                                                font.pixelSize: 13
                                                elide: Text.ElideRight
                                            }

                                            TextInput {
                                                id: passwordInput
                                                anchors.verticalCenter: parent.verticalCenter
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                text: lockRoot.sharedPassword
                                                color: AetherBridge.onSurface
                                                selectionColor: AetherBridge.primary
                                                selectedTextColor: AetherBridge.surfaceColor
                                                echoMode: TextInput.Password
                                                passwordCharacter: "•"
                                                font.pixelSize: 14
                                                focus: true
                                                enabled: !lockRoot.authenticating
                                                clip: true

                                                onTextEdited: {
                                                    lockRoot.sharedPassword = text
                                                    if (lockRoot.errorMessage.length > 0) {
                                                        lockRoot.errorMessage = ""
                                                    }
                                                }

                                                onAccepted: lockRoot.submitPassword()

                                                Keys.onEscapePressed: {
                                                    lockRoot.sharedPassword = ""
                                                    lockRoot.errorMessage = ""
                                                }
                                            }
                                        }

                                        Rectangle {
                                            implicitWidth: 28
                                            implicitHeight: 28
                                            radius: 8
                                            color: submitMouse.containsMouse && !lockRoot.authenticating
                                                ? Qt.lighter(AetherBridge.primary, 1.12)
                                                : AetherBridge.primary
                                            opacity: lockRoot.authenticating ? 0.55 : 1.0

                                            Text {
                                                anchors.centerIn: parent
                                                text: lockRoot.authenticating ? "\uf110" : "\uf061"
                                                color: AetherBridge.surfaceColor
                                                font.pixelSize: 12
                                            }

                                            MouseArea {
                                                id: submitMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                enabled: !lockRoot.authenticating
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: lockRoot.submitPassword()
                                            }
                                        }
                                    }
                                }

                                Text {
                                    visible: lockRoot.errorMessage.length > 0
                                    Layout.alignment: Qt.AlignHCenter
                                    text: lockRoot.errorMessage
                                    color: AetherBridge.dangerColor
                                    font.pixelSize: 11
                                    font.bold: true
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

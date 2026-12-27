pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import "../bridge"
import "../components"

ColumnLayout {
    id: accountTab

    signal closeRequested()

    property string stagedSourcePath: ""
    property string manualPathDraft: ""
    property real cropX: 0.0
    property real cropY: 0.0
    property real cropZoom: 1.0
    property bool pixelArtMode: false
    property string displayNameDraft: ""
    property string ringStyleDraft: "accent_ring"
    property bool showOnLockscreenDraft: true
    property bool syncDotFaceDraft: true
    property bool profileHydrated: false
    property string profileFeedback: ""
    property bool dragActive: false
    property real dragStartX: 0.0
    property real dragStartY: 0.0
    property real dragStartCropX: 0.0
    property real dragStartCropY: 0.0

    readonly property var sec: AetherBridge.accountSecurity || ({})
    readonly property var prof: AetherBridge.userProfile || ({})
    readonly property string effectiveUsername: String(accountTab.sec.username || "")
    readonly property string activeAvatarPath: accountTab.stagedSourcePath.length > 0
        ? accountTab.stagedSourcePath
        : String(accountTab.prof.avatar_path || "")
    readonly property string activeStaticPath: accountTab.stagedSourcePath.length > 0
        ? accountTab.stagedSourcePath
        : String(accountTab.prof.avatar_static_path || accountTab.prof.avatar_path || "")
    readonly property bool activeAvatarAnimated: accountTab.stagedSourcePath.length > 0
        ? /\.(gif|webp)$/i.test(accountTab.stagedSourcePath)
        : Boolean(accountTab.prof.avatar_is_animated)
    readonly property bool hasSavedAvatar: String(accountTab.prof.avatar_path || "").length > 0
    readonly property int fieldRadius: AetherBridge.isPixelArtTheme
        ? 4
        : Math.max(8, Math.min(12, AetherBridge.geometryRounding - 4))
    readonly property string compositorSessionLabel: {
        const comp = String(accountTab.sec.compositor_name || "").trim()
        const srv = String(accountTab.sec.display_server || "").trim()
        if (comp.length > 0 && srv.length > 0) {
            return comp + " · " + srv
        }
        return comp.length > 0 ? comp : (srv.length > 0 ? srv : AetherI18n.t("account.session_unknown"))
    }
    readonly property string lastPasswordChangedText: {
        const disp = String(accountTab.sec.last_password_changed_display || "").trim()
        if (disp.length > 0) {
            return disp
        }
        const unixTs = Number(accountTab.sec.last_password_changed_unix || accountTab.prof.last_password_changed_unix || 0)
        if (unixTs > 0) {
            const d = new Date(unixTs * 1000)
            return Qt.formatDate(d, "yyyy-MM-dd")
        }
        return AetherI18n.t("account.last_pw_unavailable")
    }

    spacing: 12

    function urlToLocalPath(rawUrl) {
        const s = String(rawUrl || "").trim()
        if (s.startsWith("file://")) {
            return decodeURIComponent(s.substring(7))
        }
        return s
    }

    function stageCandidatePath(pathStr) {
        const cleaned = accountTab.urlToLocalPath(pathStr)
        if (cleaned.length === 0) {
            return
        }
        accountTab.stagedSourcePath = cleaned
        accountTab.manualPathDraft = cleaned
        accountTab.cropX = 0.0
        accountTab.cropY = 0.0
        accountTab.cropZoom = 1.0
        accountTab.profileFeedback = ""
    }

    function syncDraftsFromStore(forceSync) {
        const currentName = String(accountTab.prof.display_name || accountTab.sec.display_name || accountTab.sec.username || "")
        if (forceSync || !accountTab.profileHydrated) {
            accountTab.displayNameDraft = currentName
            accountTab.ringStyleDraft = String(accountTab.prof.avatar_ring_style || "accent_ring")
            accountTab.showOnLockscreenDraft = accountTab.prof.show_avatar_on_lockscreen !== false
            accountTab.syncDotFaceDraft = accountTab.prof.sync_dot_face !== false
            if (currentName.length > 0 || accountTab.effectiveUsername.length > 0) {
                accountTab.profileHydrated = true
            }
        }
    }

    function saveProfileMeta() {
        accountTab.profileFeedback = ""
        AetherBridge.requestUpdateUserProfile(
            accountTab.displayNameDraft,
            accountTab.ringStyleDraft,
            accountTab.showOnLockscreenDraft,
            accountTab.syncDotFaceDraft
        )
        accountTab.profileFeedback = AetherI18n.t("account.profile_saved")
    }

    function saveStagedAvatar() {
        const target = accountTab.stagedSourcePath.length > 0
            ? accountTab.stagedSourcePath
            : String(accountTab.prof.avatar_path || "")
        if (target.length === 0) {
            return
        }
        accountTab.profileFeedback = ""
        AetherBridge.requestSetUserAvatar(
            target,
            accountTab.cropX,
            accountTab.cropY,
            accountTab.cropZoom,
            accountTab.pixelArtMode
        )
    }

    Component.onCompleted: {
        accountTab.syncDraftsFromStore(true)
        AetherBridge.requestGetAccountProfileSecurity()
    }

    Component.onDestruction: {
        passwordCardSection.wipeSecrets()
    }

    Connections {
        target: AetherBridge
        function onAccountSecurityChanged() {
            accountTab.syncDraftsFromStore(!accountTab.profileHydrated)
        }
        function onUserProfileRevisionChanged() {
            if (!AetherBridge.accountAvatarBusy && AetherBridge.accountAvatarError.length === 0) {
                accountTab.stagedSourcePath = ""
                accountTab.cropX = 0.0
                accountTab.cropY = 0.0
                accountTab.cropZoom = 1.0
            }
            accountTab.syncDraftsFromStore(false)
        }
    }

    FileDialog {
        id: avatarFileDialog
        title: AetherI18n.t("account.choose_photo")
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.gif)"]
        onAccepted: accountTab.stageCandidatePath(avatarFileDialog.selectedFile)
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 10

        Text {
            Layout.fillWidth: true
            text: AetherI18n.t("nav_account")
            color: AetherBridge.onSurface
            font.pixelSize: 16
            font.bold: true
        }

        Rectangle {
            visible: accountTab.effectiveUsername.length > 0
            implicitHeight: 24
            implicitWidth: userHandleLbl.implicitWidth + 16
            radius: 12
            color: AetherBridge.glassPillBg
            border.width: 1
            border.color: AetherBridge.outline

            Text {
                id: userHandleLbl
                anchors.centerIn: parent
                text: "@" + accountTab.effectiveUsername
                color: AetherBridge.onSurfaceMuted
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }
    }

    GridLayout {
        Layout.fillWidth: true
        columns: accountTab.width >= 680 ? 2 : 1
        columnSpacing: 12
        rowSpacing: 12

        AetherGlassCard {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            implicitHeight: leftCardCol.implicitHeight + 28

            ColumnLayout {
                id: leftCardCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 12

                Text {
                    text: AetherI18n.t("account.identity_title")
                    color: AetherBridge.safeAccent
                    font.pixelSize: 12
                    font.bold: true
                }

                Rectangle {
                    id: dropZone
                    Layout.fillWidth: true
                    implicitHeight: 146
                    radius: accountTab.fieldRadius
                    color: avatarDropArea.containsDrag
                        ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                        : AetherBridge.glassPillBg
                    border.width: avatarDropArea.containsDrag ? 2 : 1
                    border.color: avatarDropArea.containsDrag ? AetherBridge.safeAccent : AetherBridge.outline

                    DropArea {
                        id: avatarDropArea
                        anchors.fill: parent
                        onDropped: function (drop) {
                            if (drop.hasUrls && drop.urls.length > 0) {
                                accountTab.stageCandidatePath(drop.urls[0])
                            } else if (drop.hasText) {
                                accountTab.stageCandidatePath(drop.text)
                            }
                        }
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 14

                        Item {
                            implicitWidth: 112
                            implicitHeight: 112

                            AetherAvatar {
                                id: studioAvatar
                                anchors.centerIn: parent
                                avatarSize: 108
                                avatarPath: accountTab.activeAvatarPath
                                staticPath: accountTab.activeStaticPath
                                isAnimated: accountTab.activeAvatarAnimated
                                playbackAllowed: accountTab.visible
                                pixelArtMode: accountTab.pixelArtMode
                                displayName: accountTab.displayNameDraft.length > 0
                                    ? accountTab.displayNameDraft
                                    : accountTab.effectiveUsername
                                ringStyle: accountTab.ringStyleDraft
                                showAnimatedBadge: true
                                previewPanX: accountTab.cropX
                                previewPanY: accountTab.cropY
                                previewZoom: accountTab.cropZoom
                                cacheBust: AetherBridge.userProfileRevision
                            }

                            MouseArea {
                                anchors.fill: parent
                                enabled: accountTab.activeAvatarPath.length > 0
                                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                                onPressed: function (mouse) {
                                    accountTab.dragActive = true
                                    accountTab.dragStartX = mouse.x
                                    accountTab.dragStartY = mouse.y
                                    accountTab.dragStartCropX = accountTab.cropX
                                    accountTab.dragStartCropY = accountTab.cropY
                                }
                                onPositionChanged: function (mouse) {
                                    if (!accountTab.dragActive) {
                                        return
                                    }
                                    const dx = (mouse.x - accountTab.dragStartX) / 54.0
                                    const dy = (mouse.y - accountTab.dragStartY) / 54.0
                                    accountTab.cropX = Math.max(-1.0, Math.min(1.0, accountTab.dragStartCropX - dx))
                                    accountTab.cropY = Math.max(-1.0, Math.min(1.0, accountTab.dragStartCropY - dy))
                                }
                                onReleased: accountTab.dragActive = false
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Text {
                                Layout.fillWidth: true
                                text: AetherI18n.t("account.drop_hint")
                                color: AetherBridge.onSurface
                                font.pixelSize: 11
                                font.weight: Font.Medium
                                wrapMode: Text.WordWrap
                            }

                            Text {
                                Layout.fillWidth: true
                                text: AetherI18n.t("account.formats_hint")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                wrapMode: Text.WordWrap
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6

                                AetherButton {
                                    Layout.fillWidth: true
                                    implicitHeight: 30
                                    fontSize: 11
                                    icon: "\uf03e"
                                    text: AetherI18n.t("account.choose_photo")
                                    onClicked: avatarFileDialog.open()
                                }

                                AetherButton {
                                    visible: accountTab.hasSavedAvatar || accountTab.stagedSourcePath.length > 0
                                    implicitHeight: 30
                                    fontSize: 11
                                    variant: "danger"
                                    icon: "\uf1f8"
                                    text: AetherI18n.t("account.remove_photo")
                                    enabledState: !AetherBridge.accountAvatarBusy
                                    onClicked: {
                                        accountTab.stagedSourcePath = ""
                                        accountTab.manualPathDraft = ""
                                        accountTab.cropX = 0.0
                                        accountTab.cropY = 0.0
                                        accountTab.cropZoom = 1.0
                                        if (accountTab.hasSavedAvatar) {
                                            AetherBridge.requestClearUserAvatar()
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 32
                        radius: accountTab.fieldRadius
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: manualPathInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline

                        TextInput {
                            id: manualPathInput
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: TextInput.AlignVCenter
                            color: AetherBridge.onSurface
                            selectionColor: AetherBridge.safeAccent
                            selectedTextColor: AetherBridge.safeAccentText
                            font.pixelSize: 11
                            clip: true
                            text: accountTab.manualPathDraft
                            onTextEdited: accountTab.manualPathDraft = manualPathInput.text
                            Keys.onReturnPressed: accountTab.stageCandidatePath(manualPathInput.text)
                            Keys.onEnterPressed: accountTab.stageCandidatePath(manualPathInput.text)

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                text: AetherI18n.t("account.local_path_placeholder")
                                color: AetherBridge.onSurfaceMuted
                                font.pixelSize: 11
                                visible: manualPathInput.text.length === 0
                            }
                        }
                    }

                    AetherButton {
                        implicitHeight: 32
                        fontSize: 11
                        text: AetherI18n.t("account.load_path")
                        enabledState: accountTab.manualPathDraft.trim().length > 0
                        onClicked: accountTab.stageCandidatePath(accountTab.manualPathDraft)
                    }
                }

                ColumnLayout {
                    visible: accountTab.activeAvatarPath.length > 0
                    Layout.fillWidth: true
                    spacing: 6

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            text: AetherI18n.t("account.crop_zoom")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }

                        AetherSlider {
                            Layout.fillWidth: true
                            from: 1.0
                            to: 3.0
                            stepSize: 0.05
                            value: accountTab.cropZoom
                            onMoved: function (val) { accountTab.cropZoom = val }
                        }

                        Text {
                            text: accountTab.cropZoom.toFixed(1) + "x"
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.weight: Font.Bold
                        }

                        AetherButton {
                            implicitHeight: 26
                            horizontalPadding: 8
                            fontSize: 10
                            variant: "ghost"
                            text: AetherI18n.t("account.crop_center")
                            onClicked: {
                                accountTab.cropX = 0.0
                                accountTab.cropY = 0.0
                                accountTab.cropZoom = 1.0
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("account.pixel_art_mode")
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                        }

                        AetherSwitch {
                            checked: accountTab.pixelArtMode
                            onToggled: function (nextVal) { accountTab.pixelArtMode = nextVal }
                        }

                        AetherButton {
                            implicitHeight: 30
                            fontSize: 11
                            variant: "primary"
                            icon: "\uf0c7"
                            text: AetherBridge.accountAvatarBusy
                                ? AetherI18n.t("account.saving_photo")
                                : AetherI18n.t("account.save_photo")
                            enabledState: !AetherBridge.accountAvatarBusy && accountTab.activeAvatarPath.length > 0
                            onClicked: accountTab.saveStagedAvatar()
                        }
                    }
                }

                Text {
                    visible: AetherBridge.accountAvatarError.length > 0
                    Layout.fillWidth: true
                    text: AetherBridge.accountAvatarError
                    color: AetherBridge.dangerColor
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 1
                    color: AetherBridge.outline
                }

                Text {
                    text: AetherI18n.t("account.display_name_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 34
                        radius: accountTab.fieldRadius
                        color: AetherBridge.glassPillBg
                        border.width: 1
                        border.color: displayNameInput.activeFocus ? AetherBridge.safeAccent : AetherBridge.outline

                        TextInput {
                            id: displayNameInput
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: TextInput.AlignVCenter
                            color: AetherBridge.onSurface
                            selectionColor: AetherBridge.safeAccent
                            selectedTextColor: AetherBridge.safeAccentText
                            font.pixelSize: 12
                            maximumLength: 64
                            clip: true
                            text: accountTab.displayNameDraft
                            onTextEdited: accountTab.displayNameDraft = displayNameInput.text
                            Keys.onReturnPressed: accountTab.saveProfileMeta()
                            Keys.onEnterPressed: accountTab.saveProfileMeta()
                        }
                    }

                    AetherButton {
                        implicitHeight: 34
                        fontSize: 11
                        variant: "primary"
                        text: AetherI18n.t("account.save_profile")
                        onClicked: accountTab.saveProfileMeta()
                    }
                }

                Text {
                    text: AetherI18n.t("account.ring_style_label")
                    color: AetherBridge.onSurfaceMuted
                    font.pixelSize: 11
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 30
                        fontSize: 11
                        active: accountTab.ringStyleDraft === "accent_ring"
                        text: AetherI18n.t("account.ring_accent")
                        onClicked: {
                            accountTab.ringStyleDraft = "accent_ring"
                            accountTab.saveProfileMeta()
                        }
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 30
                        fontSize: 11
                        active: accountTab.ringStyleDraft === "glass_ring"
                        text: AetherI18n.t("account.ring_glass")
                        onClicked: {
                            accountTab.ringStyleDraft = "glass_ring"
                            accountTab.saveProfileMeta()
                        }
                    }

                    AetherButton {
                        Layout.fillWidth: true
                        implicitHeight: 30
                        fontSize: 11
                        active: accountTab.ringStyleDraft === "none"
                        text: AetherI18n.t("account.ring_none")
                        onClicked: {
                            accountTab.ringStyleDraft = "none"
                            accountTab.saveProfileMeta()
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("account.show_on_lockscreen")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                    }

                    AetherSwitch {
                        checked: accountTab.showOnLockscreenDraft
                        onToggled: function (nextVal) {
                            accountTab.showOnLockscreenDraft = nextVal
                            accountTab.saveProfileMeta()
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: AetherI18n.t("account.sync_dot_face")
                        color: AetherBridge.onSurface
                        font.pixelSize: 12
                    }

                    AetherSwitch {
                        checked: accountTab.syncDotFaceDraft
                        onToggled: function (nextVal) {
                            accountTab.syncDotFaceDraft = nextVal
                            accountTab.saveProfileMeta()
                        }
                    }
                }

                Text {
                    visible: accountTab.profileFeedback.length > 0
                    Layout.fillWidth: true
                    text: accountTab.profileFeedback
                    color: AetherBridge.safeAccent
                    font.pixelSize: 11
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: 12

            AetherGlassCard {
                Layout.fillWidth: true
                implicitHeight: pwCardCol.implicitHeight + 28

                ColumnLayout {
                    id: pwCardCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 10

                    Text {
                        text: AetherI18n.t("account.change_password_title")
                        color: AetherBridge.safeAccent
                        font.pixelSize: 12
                        font.bold: true
                    }

                    AetherPasswordSection {
                        id: passwordCardSection
                        Layout.fillWidth: true
                        username: accountTab.effectiveUsername
                        pamAvailable: accountTab.sec.pam_available !== false
                    }
                }
            }

            AetherGlassCard {
                Layout.fillWidth: true
                implicitHeight: secCardCol.implicitHeight + 28

                ColumnLayout {
                    id: secCardCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 10

                    Text {
                        text: AetherI18n.t("account.security_session_title")
                        color: AetherBridge.safeAccent
                        font.pixelSize: 12
                        font.bold: true
                    }

                    Flow {
                        Layout.fillWidth: true
                        spacing: 6

                        Rectangle {
                            implicitHeight: 24
                            implicitWidth: pamChipLbl.implicitWidth + 14
                            radius: 12
                            color: accountTab.sec.pam_available !== false
                                ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                                : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: accountTab.sec.pam_available !== false ? AetherBridge.safeAccent : AetherBridge.outline

                            Text {
                                id: pamChipLbl
                                anchors.centerIn: parent
                                text: "PAM · " + (accountTab.sec.pam_available !== false
                                    ? AetherI18n.t("account.status_ready")
                                    : AetherI18n.t("account.status_unavailable"))
                                color: accountTab.sec.pam_available !== false ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.weight: Font.Bold
                            }
                        }

                        Rectangle {
                            implicitHeight: 24
                            implicitWidth: fpChipLbl.implicitWidth + 14
                            radius: 12
                            color: accountTab.sec.fingerprint_available
                                ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                                : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: accountTab.sec.fingerprint_available ? AetherBridge.safeAccent : AetherBridge.outline

                            Text {
                                id: fpChipLbl
                                anchors.centerIn: parent
                                text: AetherI18n.t("account.chip_fingerprint") + " · " + (accountTab.sec.fingerprint_available
                                    ? AetherI18n.t("account.status_active")
                                    : AetherI18n.t("account.status_off"))
                                color: accountTab.sec.fingerprint_available ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.weight: Font.Bold
                            }
                        }

                        Rectangle {
                            implicitHeight: 24
                            implicitWidth: fidoChipLbl.implicitWidth + 14
                            radius: 12
                            color: accountTab.sec.fido2_available
                                ? Qt.rgba(AetherBridge.safeAccent.r, AetherBridge.safeAccent.g, AetherBridge.safeAccent.b, 0.16)
                                : AetherBridge.glassPillBg
                            border.width: 1
                            border.color: accountTab.sec.fido2_available ? AetherBridge.safeAccent : AetherBridge.outline

                            Text {
                                id: fidoChipLbl
                                anchors.centerIn: parent
                                text: "FIDO2 · " + (accountTab.sec.fido2_available
                                    ? AetherI18n.t("account.status_active")
                                    : AetherI18n.t("account.status_off"))
                                color: accountTab.sec.fido2_available ? AetherBridge.safeAccent : AetherBridge.onSurfaceMuted
                                font.pixelSize: 10
                                font.weight: Font.Bold
                            }
                        }

                        Rectangle {
                            implicitHeight: 24
                            implicitWidth: compChipLbl.implicitWidth + 14
                            radius: 12
                            color: AetherBridge.glassPillBg
                            border.width: 1
                            border.color: AetherBridge.outline

                            Text {
                                id: compChipLbl
                                anchors.centerIn: parent
                                text: accountTab.compositorSessionLabel
                                color: AetherBridge.onSurface
                                font.pixelSize: 10
                                font.weight: Font.Bold
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("account.last_password_change")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }

                        Text {
                            text: accountTab.lastPasswordChangedText
                            color: AetherBridge.onSurface
                            font.pixelSize: 11
                            font.weight: Font.Medium
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            text: AetherI18n.t("account.failed_unlocks_label")
                            color: AetherBridge.onSurfaceMuted
                            font.pixelSize: 11
                        }

                        Text {
                            text: AetherBridge.streamerMode
                                ? AetherI18n.t("account.masked_streamer")
                                : String(Number(accountTab.sec.failed_unlock_count || AetherBridge.failedAuthAttempts || 0))
                            color: (!AetherBridge.streamerMode && Number(accountTab.sec.failed_unlock_count || AetherBridge.failedAuthAttempts || 0) > 0)
                                ? AetherBridge.warningColor
                                : AetherBridge.onSurface
                            font.pixelSize: 11
                            font.weight: Font.Bold
                        }
                    }
                }
            }
        }
    }
}

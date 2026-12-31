import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import QtQuick.Dialogs
import Qt5Compat.GraphicalEffects
import dev.vamoraos.SysInfo 1.0
import "../components"

Item {
    id: page
    anchors.fill: parent

    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 28
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"
    readonly property color accentColor: settingsWindow && settingsWindow.accentColor !== undefined
                                        ? settingsWindow.accentColor : "#7dd3fc"
    readonly property color accentText: {
        var c = accentColor
        return (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) > 0.6 ? "#09090b" : "#ffffff"
    }
    readonly property color accentTint: Qt.rgba(accentColor.r, accentColor.g, accentColor.b, dark ? 0.16 : 0.12)
    readonly property color errorBg: dark ? "#2a1215" : "#fef2f2"
    readonly property color errorBorder: dark ? "#7f1d1d" : "#fecaca"
    readonly property color errorText: dark ? "#fca5a5" : "#b91c1c"

    property var snapshot: ({ current: "", can_manage: false, users: [] })
    property var currentUser: ({ username: "", display_name: "", avatar: "", avatar_custom: false })
    property var otherUsers: []
    property string loadError: ""
    property string notice: ""
    property bool noticeIsError: false
    // Held in memory only while this page is open; cleared on leaving, after
    // five idle minutes, or when the password changes.
    property string verifiedPassword: ""
    property string manageUsername: ""
    property var manageUser: ({})
    property bool compact: width < 520

    readonly property int heroAvatarSize: compact ? 72 : 92

    function extractError(result) {
        var text = String(result || "")
        return text.indexOf("error:") === 0 ? text.substring(6).trim() : text
    }

    function isIncorrect(result) {
        return extractError(result).toLowerCase().indexOf("incorrect password") >= 0
    }

    function setNotice(message, isError) {
        notice = String(message || "")
        noticeIsError = !!isError
        if (notice !== "")
            noticeTimer.restart()
    }

    function notifyProfileCard() {
        if (page.settingsWindow && typeof page.settingsWindow.refreshProfile === "function")
            page.settingsWindow.refreshProfile()
    }

    function refresh() {
        if (typeof SysInfo.accountsSnapshot !== "function")
            return
        var raw = SysInfo.accountsSnapshot()
        var parsed
        try {
            parsed = JSON.parse(raw)
        } catch (error) {
            page.loadError = "Could not read the accounts on this device."
            return
        }
        if (!parsed || !parsed.users)
            return
        page.loadError = ""
        page.snapshot = parsed
        var current = { username: "", display_name: "", avatar: "", avatar_custom: false }
        var others = []
        for (var i = 0; i < parsed.users.length; i++) {
            var user = parsed.users[i]
            if (!user)
                continue
            if (user.is_current === true)
                current = user
            else
                others.push(user)
        }
        page.currentUser = current
        page.otherUsers = others

        if (manageDialog.opened && page.manageUsername !== "") {
            var updated = null
            for (var j = 0; j < parsed.users.length; j++) {
                if (parsed.users[j].username === page.manageUsername)
                    updated = parsed.users[j]
            }
            if (updated)
                page.manageUser = updated
            else
                manageDialog.close()
        }
    }

    function afterChange(message) {
        identityTimer.restart()
        page.refresh()
        page.notifyProfileCard()
        page.setNotice(message, false)
    }

    function ensureVerified(reason, callback) {
        if (page.verifiedPassword !== "") {
            callback()
            return
        }
        passwordPrompt.openFor(reason, callback)
    }

    function openNameDialog() {
        page.ensureVerified("Enter your password to change your account details.", function() {
            nameDialog.openFor(page.currentUser)
        })
    }

    function openPasswordDialog() {
        passwordDialog.openDialog()
    }

    function openPicturePicker() {
        page.ensureVerified("Enter your password to change your profile picture.", function() {
            imageDialog.purpose = "current"
            imageDialog.targetUsername = page.currentUser.username
            imageDialog.open()
        })
    }

    function resetOwnPicture() {
        page.ensureVerified("Enter your password to reset your profile picture.", function() {
            var result = SysInfo.accountResetAvatar(page.verifiedPassword, page.currentUser.username)
            if (result === "ok") {
                page.afterChange("Profile picture reset to default.")
            } else if (page.isIncorrect(result)) {
                page.verifiedPassword = ""
                page.setNotice("Incorrect password. Please try again.", true)
            } else {
                page.setNotice(page.extractError(result), true)
            }
        })
    }

    function requestAdd() {
        if (page.snapshot.can_manage !== true) {
            page.setNotice("Administrator privileges are required to add accounts.", true)
            return
        }
        page.ensureVerified("Enter your password to add another account on this device.", function() {
            addDialog.openDialog()
        })
    }

    function requestManage(user) {
        if (!user)
            return
        if (page.snapshot.can_manage !== true) {
            page.setNotice("Administrator privileges are required to manage other accounts.", true)
            return
        }
        page.ensureVerified("Enter your password to manage " + (user.display_name || user.username) + "'s account.", function() {
            page.openManage(user)
        })
    }

    function openManage(user) {
        page.manageUsername = String(user.username || "")
        page.manageUser = user
        manageDialog.openFor(user)
    }

    Component.onCompleted: page.refresh()
    Component.onDestruction: page.verifiedPassword = ""

    Timer {
        id: noticeTimer
        interval: 4500
        onTriggered: page.notice = ""
    }

    Timer {
        id: identityTimer
        interval: 300000
        onTriggered: page.verifiedPassword = ""
    }

    Timer {
        id: refreshTimer
        interval: 6000
        repeat: true
        running: true
        onTriggered: {
            if (!passwordPrompt.opened && !nameDialog.opened && !passwordDialog.opened
                    && !addDialog.opened && !manageDialog.opened)
                page.refresh()
        }
    }

    // ── Small local building blocks ───────────────────────────────────────

    component Glyph: Item {
        id: glyph
        property string name: ""
        property int glyphSize: 16
        property color tint: page.pageText
        width: glyphSize
        height: glyphSize

        Image {
            id: glyphSource
            anchors.fill: parent
            source: "../assets/icons/" + glyph.name + ".svg"
            sourceSize: Qt.size(glyph.width * 2, glyph.height * 2)
            visible: false
        }
        ColorOverlay {
            anchors.fill: glyphSource
            source: glyphSource
            color: glyph.tint
        }
    }

    component ProfileButton: Rectangle {
        id: button
        property string label: ""
        property bool primary: false
        property bool destructive: false
        property bool compact: false
        signal clicked()

        readonly property bool hovered: buttonMouse.containsMouse
        implicitWidth: buttonLabel.implicitWidth + (compact ? 24 : 32)
        implicitHeight: compact ? 32 : 38
        radius: height / 2
        opacity: enabled ? 1 : 0.45
        color: primary
               ? (hovered ? Qt.lighter(page.accentColor, 1.08) : page.accentColor)
               : destructive
                 ? (hovered ? (page.dark ? "#3b1717" : "#fee2e2") : "transparent")
                 : (hovered ? page.pageHover : "transparent")
        border.width: primary ? 0 : 1
        border.color: destructive
                      ? (page.dark ? "#7f1d1d" : "#fecaca")
                      : page.pageBorder
        scale: buttonMouse.pressed ? 0.96 : 1

        Behavior on color { ColorAnimation { duration: 100 } }
        Behavior on scale { NumberAnimation { duration: 90; easing.type: Easing.OutCubic } }

        Text {
            id: buttonLabel
            anchors.centerIn: parent
            text: button.label
            color: button.primary
                   ? page.accentText
                   : button.destructive
                     ? (page.dark ? "#fca5a5" : "#b91c1c")
                     : page.pageText
            font.pixelSize: button.compact ? 12 : 13
            font.weight: Font.Medium
        }

        MouseArea {
            id: buttonMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: button.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: if (button.enabled) button.clicked()
        }
    }

    component ProfileField: TextField {
        id: field
        implicitHeight: 42
        color: page.pageText
        placeholderTextColor: page.pageMuted
        selectionColor: page.accentColor
        selectedTextColor: page.accentText
        font.pixelSize: 13
        selectByMouse: true
        verticalAlignment: TextInput.AlignVCenter
        leftPadding: 12
        rightPadding: 12
        topPadding: 0
        bottomPadding: 0

        background: Rectangle {
            radius: 11
            color: page.dark ? "#101013" : "#fafafa"
            border.width: 1
            border.color: field.activeFocus ? page.accentColor : page.pageBorder
            Behavior on border.color { ColorAnimation { duration: 120 } }
        }
    }

    component ActionRow: Rectangle {
        id: row
        property string label: ""
        property string value: ""
        property string glyph: ""
        property bool tappable: true
        property bool showDivider: false
        property bool destructive: false
        signal tapped()

        readonly property bool hovered: rowMouse.containsMouse
        width: parent ? parent.width : 0
        height: 58
        color: hovered && tappable ? page.pageHover : "transparent"
        Behavior on color { ColorAnimation { duration: 110 } }

        Rectangle {
            visible: row.showDivider
            anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
            height: 1
            color: page.pageBorder
        }

        RowLayout {
            anchors { fill: parent; leftMargin: 16; rightMargin: 14 }
            spacing: 12

            Rectangle {
                visible: row.glyph.length > 0
                Layout.preferredWidth: 32
                Layout.preferredHeight: 32
                radius: 9
                color: page.dark ? "#27272a" : "#eef0f3"
                Glyph {
                    anchors.centerIn: parent
                    name: row.glyph
                    glyphSize: 16
                    tint: row.destructive ? (page.dark ? "#fca5a5" : "#b91c1c") : page.pageText
                }
            }

            Text {
                Layout.fillWidth: true
                text: row.label
                color: page.pageText
                font.pixelSize: 14
                elide: Text.ElideRight
            }

            Text {
                text: row.value
                visible: text.length > 0
                color: page.pageMuted
                font.pixelSize: 13
                elide: Text.ElideRight
                Layout.maximumWidth: page.isMobile ? 112 : 190
            }

            Glyph {
                visible: row.tappable
                name: "chevron-right"
                glyphSize: 16
                tint: page.pageMuted
            }
        }

        MouseArea {
            id: rowMouse
            anchors.fill: parent
            enabled: row.tappable
            hoverEnabled: true
            cursorShape: row.tappable ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: row.tapped()
        }
    }

    component AccountRow: Rectangle {
        id: row
        property var user: ({})
        property bool showDivider: false
        signal tapped()

        readonly property bool hovered: rowMouse.containsMouse
        width: parent ? parent.width : 0
        height: 68
        color: hovered ? page.pageHover : "transparent"
        Behavior on color { ColorAnimation { duration: 110 } }

        Rectangle {
            visible: row.showDivider
            anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
            height: 1
            color: page.pageBorder
        }

        RowLayout {
            anchors { fill: parent; leftMargin: 16; rightMargin: 14 }
            spacing: 12

            UserAvatar {
                Layout.preferredWidth: 40
                Layout.preferredHeight: 40
                size: 40
                source: row.user.avatar ? String(row.user.avatar) : ""
                name: row.user.display_name ? String(row.user.display_name) : ""
                username: row.user.username ? String(row.user.username) : ""
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    Layout.fillWidth: true
                    text: row.user.display_name ? String(row.user.display_name) : String(row.user.username || "Account")
                    color: page.pageText
                    font.pixelSize: 14
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                }

                Text {
                    Layout.fillWidth: true
                    text: String(row.user.username || "") + "@" + SysInfo.hostname() + " · "
                          + (row.user.is_admin === true ? "Administrator" : "Local account")
                    color: page.pageMuted
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }

            Glyph {
                name: "chevron-right"
                glyphSize: 16
                tint: page.pageMuted
            }
        }

        MouseArea {
            id: rowMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: row.tapped()
        }
    }

    component AddAccountRow: Rectangle {
        id: row
        property bool showDivider: false
        signal tapped()

        readonly property bool hovered: rowMouse.containsMouse
        width: parent ? parent.width : 0
        height: 66
        color: hovered ? page.pageHover : "transparent"
        Behavior on color { ColorAnimation { duration: 110 } }

        Rectangle {
            visible: row.showDivider
            anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
            height: 1
            color: page.pageBorder
        }

        RowLayout {
            anchors { fill: parent; leftMargin: 16; rightMargin: 14 }
            spacing: 12

            Rectangle {
                Layout.preferredWidth: 40
                Layout.preferredHeight: 40
                radius: 20
                color: page.accentTint
                border.width: 1
                border.color: Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, 0.28)
                Glyph {
                    anchors.centerIn: parent
                    name: "plus"
                    glyphSize: 18
                    tint: page.dark ? page.accentColor : Qt.darker(page.accentColor, 1.6)
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    Layout.fillWidth: true
                    text: "Add account"
                    color: page.pageText
                    font.pixelSize: 14
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                }

                Text {
                    Layout.fillWidth: true
                    text: "Create another account for this device"
                    color: page.pageMuted
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }

            Glyph {
                name: "chevron-right"
                glyphSize: 16
                tint: page.pageMuted
            }
        }

        MouseArea {
            id: rowMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: row.tapped()
        }
    }

    // ── Page ──────────────────────────────────────────────────────────────

    ScrollView {
        id: pageScroll
        SmoothScroll { target: pageScroll.contentItem }

        Component.onCompleted: {
            contentItem.boundsBehavior = Flickable.DragAndOvershootBounds
            contentItem.bottomMargin = Qt.binding(function() { return Window.window ? Window.window.navInset : 0 })
            contentItem.maximumFlickVelocity = 2500
            contentItem.flickDeceleration = 1500
        }
        anchors.fill: parent
        contentWidth: availableWidth
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        ColumnLayout {
            width: parent.width
            spacing: 0

            Item { height: page.isMobile ? 8 : 28 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: page.pageMargin
                Layout.rightMargin: page.pageMargin
                text: "Profile"
                color: page.pageText
                font.pixelSize: 26
                font.bold: true
                visible: !page.isMobile
            }

            Item { height: page.isMobile ? 0 : 4 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: page.pageMargin
                Layout.rightMargin: page.pageMargin
                text: "Your account and other people who use this device."
                color: page.pageMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Item { height: page.isMobile ? 6 : 14 }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: page.pageMargin
                Layout.rightMargin: page.pageMargin
                spacing: 14

                // Notice banner
                Rectangle {
                    visible: page.notice !== ""
                    Layout.fillWidth: true
                    implicitHeight: noticeRow.implicitHeight + 20
                    radius: 12
                    color: page.noticeIsError ? page.errorBg : page.accentTint
                    border.width: 1
                    border.color: page.noticeIsError ? page.errorBorder : Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, 0.28)

                    RowLayout {
                        id: noticeRow
                        x: 14
                        y: 10
                        width: parent.width - 28
                        spacing: 8

                        Glyph {
                            name: page.noticeIsError ? "exclamation" : "check"
                            glyphSize: 15
                            tint: page.noticeIsError ? page.errorText : page.pageText
                        }

                        Text {
                            Layout.fillWidth: true
                            text: page.notice
                            color: page.noticeIsError ? page.errorText : page.pageText
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                // Missing snapshot fallback
                Rectangle {
                    visible: page.currentUser.username === ""
                    Layout.fillWidth: true
                    implicitHeight: 120
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1

                    RowLayout {
                        anchors { fill: parent; leftMargin: 18; rightMargin: 18 }
                        spacing: 12

                        Glyph {
                            name: page.loadError !== "" ? "exclamation" : "account"
                            glyphSize: 20
                            tint: page.pageMuted
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 3

                            Text {
                                Layout.fillWidth: true
                                text: page.loadError !== "" ? page.loadError : "No account information available"
                                color: page.pageText
                                font.pixelSize: 14
                                font.weight: Font.Medium
                                wrapMode: Text.WordWrap
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Your local account could not be read from this system."
                                color: page.pageMuted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }

                // ── Hero card ─────────────────────────────────────────────
                Rectangle {
                    visible: page.currentUser.username !== ""
                    Layout.fillWidth: true
                    implicitHeight: Math.max(140, page.heroAvatarSize + 60)
                    radius: 24
                    clip: true
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, page.dark ? 0.22 : 0.14) }
                            GradientStop { position: 0.55; color: Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, 0.03) }
                            GradientStop { position: 1.0; color: "transparent" }
                        }
                    }

                    // Soft ambient rings, matching the About Device banner.
                    Rectangle {
                        width: 180; height: 180; radius: 90
                        color: Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, 0.04)
                        border.color: Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, page.dark ? 0.16 : 0.12)
                        border.width: 1
                        anchors { right: parent.right; rightMargin: -58; top: parent.top; topMargin: -74 }
                    }
                    Rectangle {
                        width: 132; height: 132; radius: 66
                        color: "transparent"
                        border.color: Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, page.dark ? 0.12 : 0.1)
                        border.width: 1
                        anchors { left: parent.left; leftMargin: -56; bottom: parent.bottom; bottomMargin: -66 }
                    }

                    RowLayout {
                        anchors { fill: parent; leftMargin: 22; rightMargin: 22; topMargin: 16; bottomMargin: 16 }
                        spacing: page.compact ? 16 : 20

                        UserAvatar {
                            Layout.preferredWidth: page.heroAvatarSize
                            Layout.preferredHeight: page.heroAvatarSize
                            size: page.heroAvatarSize
                            ring: true
                            source: page.currentUser.avatar ? String(page.currentUser.avatar) : ""
                            name: page.currentUser.display_name ? String(page.currentUser.display_name) : ""
                            username: page.currentUser.username ? String(page.currentUser.username) : ""
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 5

                            Text {
                                Layout.fillWidth: true
                                text: page.currentUser.display_name
                                      ? String(page.currentUser.display_name)
                                      : String(page.currentUser.username || "")
                                color: page.pageText
                                font.pixelSize: page.compact ? 20 : 22
                                font.weight: Font.Bold
                                elide: Text.ElideRight
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                Text {
                                    Layout.fillWidth: true
                                    text: String(page.currentUser.username || "") + "@" + SysInfo.hostname()
                                    color: page.pageMuted
                                    font.pixelSize: 13
                                    elide: Text.ElideRight
                                }

                                Rectangle {
                                    visible: page.currentUser.is_admin === true
                                    implicitWidth: adminBadge.implicitWidth + 16
                                    implicitHeight: 22
                                    radius: 11
                                    color: page.accentTint
                                    border.width: 1
                                    border.color: Qt.rgba(page.accentColor.r, page.accentColor.g, page.accentColor.b, 0.3)

                                    Text {
                                        id: adminBadge
                                        anchors.centerIn: parent
                                        text: "Administrator"
                                        color: page.dark ? page.accentColor : Qt.darker(page.accentColor, 1.7)
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                    }
                                }
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Signed in on this device"
                                color: page.pageMuted
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }
                        }
                    }
                }

                // ── This account ──────────────────────────────────────────
                SectionHeader {
                    visible: page.currentUser.username !== ""
                    label: "This account"
                }

                Rectangle {
                    visible: page.currentUser.username !== ""
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: accountRows.implicitHeight

                    Column {
                        id: accountRows
                        anchors { left: parent.left; right: parent.right }

                        ActionRow {
                            label: "Display name"
                            value: page.currentUser.display_name ? String(page.currentUser.display_name) : ""
                            glyph: "account"
                            onTapped: page.openNameDialog()
                        }
                        ActionRow {
                            label: "Profile picture"
                            value: page.currentUser.avatar_custom === true ? "Custom" : "Default"
                            glyph: "image"
                            showDivider: true
                            onTapped: page.openPicturePicker()
                        }
                        ActionRow {
                            visible: page.currentUser.avatar_custom === true
                            label: "Reset profile picture"
                            value: "Default"
                            glyph: "restore"
                            showDivider: true
                            onTapped: page.resetOwnPicture()
                        }
                        ActionRow {
                            label: "Password"
                            value: "Change"
                            glyph: "lock"
                            showDivider: true
                            onTapped: page.openPasswordDialog()
                        }
                    }
                }

                Text {
                    visible: page.currentUser.username !== ""
                    Layout.fillWidth: true
                    text: "Changing account details asks for your password. It stays unlocked until you leave this page."
                    color: page.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                // ── Other accounts ────────────────────────────────────────
                SectionHeader {
                    label: "Other accounts"
                }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: otherList.implicitHeight

                    Column {
                        id: otherList
                        anchors { left: parent.left; right: parent.right }

                        // Empty state
                        Item {
                            visible: page.otherUsers.length === 0
                            width: parent.width
                            height: 78

                            RowLayout {
                                anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                                spacing: 12

                                Rectangle {
                                    Layout.preferredWidth: 40
                                    Layout.preferredHeight: 40
                                    radius: 20
                                    color: page.dark ? "#27272a" : "#eef0f3"

                                    Glyph {
                                        anchors.centerIn: parent
                                        name: "account"
                                        glyphSize: 18
                                        tint: page.pageMuted
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        Layout.fillWidth: true
                                        text: "No other accounts yet"
                                        color: page.pageText
                                        font.pixelSize: 13
                                        font.weight: Font.Medium
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: "Add an account to share this device with someone else."
                                        color: page.pageMuted
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }
                            }
                        }

                        Repeater {
                            model: page.otherUsers

                            AccountRow {
                                required property var modelData
                                required property int index
                                user: modelData
                                showDivider: index > 0
                                onTapped: page.requestManage(modelData)
                            }
                        }

                        AddAccountRow {
                            showDivider: page.otherUsers.length > 0
                            onTapped: page.requestAdd()
                        }
                    }
                }

                Text {
                    visible: page.snapshot.can_manage !== true
                    Layout.fillWidth: true
                    text: "You need administrator privileges to add or manage other accounts."
                    color: page.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Text {
                    visible: page.snapshot.can_manage === true
                    Layout.fillWidth: true
                    text: "Adding or changing another account asks for your password first. New accounts can also administer this device."
                    color: page.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Item { height: page.isMobile ? 64 : 28 }
            }
        }
    }

    // ── Password confirmation (session unlock) ────────────────────────────
    Dialog {
        id: passwordPrompt
        property string promptMessage: ""
        property var onConfirmed: null
        property string errorText: ""

        function openFor(message, callback) {
            promptMessage = String(message || "")
            onConfirmed = callback
            errorText = ""
            promptField.text = ""
            open()
        }

        function confirm() {
            if (promptField.text.length === 0) {
                errorText = "Enter your password."
                return
            }
            var result = SysInfo.accountVerifyPassword(promptField.text)
            if (result === "ok") {
                page.verifiedPassword = promptField.text
                identityTimer.restart()
                var callback = onConfirmed
                promptField.text = ""
                close()
                if (callback)
                    callback()
            } else {
                errorText = page.isIncorrect(result) ? "Incorrect password." : page.extractError(result)
                promptField.selectAll()
                promptField.forceActiveFocus()
            }
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(400, parent ? parent.width - 32 : 400)
        modal: true
        padding: 20
        closePolicy: Popup.CloseOnEscape
        onClosed: {
            promptField.text = ""
            errorText = ""
            onConfirmed = null
        }
        background: Rectangle {
            color: page.pageCard
            radius: 18
            border { color: page.pageBorder; width: 1 }
        }

        contentItem: ColumnLayout {
            spacing: 12

            Text {
                Layout.fillWidth: true
                text: "Confirm your password"
                color: page.pageText
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }

            Text {
                Layout.fillWidth: true
                text: passwordPrompt.promptMessage
                color: page.pageMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            ProfileField {
                id: promptField
                Layout.fillWidth: true
                echoMode: TextInput.Password
                placeholderText: "Password for " + String(page.currentUser.username || "") + "@" + SysInfo.hostname()
                onAccepted: passwordPrompt.confirm()
            }

            Text {
                visible: passwordPrompt.errorText !== ""
                Layout.fillWidth: true
                text: passwordPrompt.errorText
                color: page.errorText
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 2
                spacing: 8

                Item { Layout.fillWidth: true }

                ProfileButton {
                    label: "Cancel"
                    onClicked: passwordPrompt.close()
                }
                ProfileButton {
                    label: "Continue"
                    primary: true
                    onClicked: passwordPrompt.confirm()
                }
            }
        }
    }

    // ── Display name ──────────────────────────────────────────────────────
    Dialog {
        id: nameDialog
        property string targetUsername: ""
        property string errorText: ""

        function openFor(user) {
            targetUsername = String(user.username || "")
            nameField.text = String(user.display_name || "")
            errorText = ""
            open()
        }

        function save() {
            var name = nameField.text.trim()
            if (name.length > 64) {
                errorText = "Display name is too long (max 64 characters)."
                return
            }
            if (/[:,\n\r]/.test(name)) {
                errorText = "Display name can't contain ':', ',' or line breaks."
                return
            }
            var result = SysInfo.accountSetName(page.verifiedPassword, targetUsername, name)
            if (result === "ok") {
                close()
                page.afterChange("Display name updated.")
            } else if (page.isIncorrect(result)) {
                page.verifiedPassword = ""
                close()
                page.setNotice("Incorrect password. Please try again.", true)
            } else {
                errorText = page.extractError(result)
            }
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(420, parent ? parent.width - 32 : 420)
        modal: true
        padding: 20
        closePolicy: Popup.CloseOnEscape
        onOpened: {
            nameField.forceActiveFocus()
            nameField.selectAll()
        }
        background: Rectangle {
            color: page.pageCard
            radius: 18
            border { color: page.pageBorder; width: 1 }
        }

        contentItem: ColumnLayout {
            spacing: 12

            Text {
                Layout.fillWidth: true
                text: "Display name"
                color: page.pageText
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }

            Text {
                Layout.fillWidth: true
                text: "Shown on the lock screen, start menu and throughout VamoraOS."
                color: page.pageMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            ProfileField {
                id: nameField
                Layout.fillWidth: true
                placeholderText: "Display name"
                maximumLength: 64
                onAccepted: nameDialog.save()
            }

            Text {
                visible: nameDialog.errorText !== ""
                Layout.fillWidth: true
                text: nameDialog.errorText
                color: page.errorText
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 2
                spacing: 8

                Item { Layout.fillWidth: true }

                ProfileButton {
                    label: "Cancel"
                    onClicked: nameDialog.close()
                }
                ProfileButton {
                    label: "Save"
                    primary: true
                    onClicked: nameDialog.save()
                }
            }
        }
    }

    // ── Change own password ───────────────────────────────────────────────
    Dialog {
        id: passwordDialog
        property string errorText: ""

        function openDialog() {
            currentField.text = page.verifiedPassword
            newField.text = ""
            confirmField.text = ""
            errorText = ""
            open()
        }

        function save() {
            var current = currentField.text
            var next = newField.text
            if (current.length === 0) {
                errorText = "Enter your current password."
                return
            }
            if (next.length < 6) {
                errorText = "Use at least 6 characters."
                return
            }
            if (next !== confirmField.text) {
                errorText = "The new passwords don't match."
                return
            }
            var result = SysInfo.accountSetPassword(current, page.currentUser.username, next)
            if (result === "ok") {
                page.verifiedPassword = next
                close()
                page.afterChange("Password updated.")
            } else if (page.isIncorrect(result)) {
                page.verifiedPassword = ""
                errorText = "Incorrect password."
                currentField.selectAll()
                currentField.forceActiveFocus()
            } else {
                errorText = page.extractError(result)
            }
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(420, parent ? parent.width - 32 : 420)
        modal: true
        padding: 20
        closePolicy: Popup.CloseOnEscape
        onOpened: {
            if (currentField.text.length === 0)
                currentField.forceActiveFocus()
            else
                newField.forceActiveFocus()
        }
        onClosed: {
            currentField.text = ""
            newField.text = ""
            confirmField.text = ""
            errorText = ""
        }
        background: Rectangle {
            color: page.pageCard
            radius: 18
            border { color: page.pageBorder; width: 1 }
        }

        contentItem: ColumnLayout {
            spacing: 12

            Text {
                Layout.fillWidth: true
                text: "Change password"
                color: page.pageText
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }

            Text {
                Layout.fillWidth: true
                text: "Your account password is used to sign in and unlock Settings."
                color: page.pageMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Text {
                Layout.fillWidth: true
                text: "Current password"
                color: page.pageMuted
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
            ProfileField {
                id: currentField
                Layout.fillWidth: true
                echoMode: TextInput.Password
                placeholderText: "Current password"
            }

            Text {
                Layout.fillWidth: true
                Layout.topMargin: 2
                text: "New password"
                color: page.pageMuted
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
            ProfileField {
                id: newField
                Layout.fillWidth: true
                echoMode: TextInput.Password
                placeholderText: "At least 6 characters"
            }
            ProfileField {
                id: confirmField
                Layout.fillWidth: true
                echoMode: TextInput.Password
                placeholderText: "Confirm new password"
                onAccepted: passwordDialog.save()
            }

            Text {
                visible: passwordDialog.errorText !== ""
                Layout.fillWidth: true
                text: passwordDialog.errorText
                color: page.errorText
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 2
                spacing: 8

                Item { Layout.fillWidth: true }

                ProfileButton {
                    label: "Cancel"
                    onClicked: passwordDialog.close()
                }
                ProfileButton {
                    label: "Update password"
                    primary: true
                    onClicked: passwordDialog.save()
                }
            }
        }
    }

    // ── Add account ───────────────────────────────────────────────────────
    Dialog {
        id: addDialog
        property string errorText: ""

        function openDialog() {
            fullNameField.text = ""
            usernameField.text = ""
            newPasswordField.text = ""
            confirmPasswordField.text = ""
            errorText = ""
            open()
        }

        function create() {
            var username = usernameField.text.trim()
            var fullName = fullNameField.text.trim()
            var password = newPasswordField.text
            if (!/^[a-z_][a-z0-9_-]{0,31}$/.test(username)) {
                errorText = "Use lowercase letters, numbers, underscores or hyphens, starting with a letter (max 32)."
                return
            }
            if (username.charAt(username.length - 1) === "-") {
                errorText = "Username can't end with a hyphen."
                return
            }
            if (fullName.length > 64) {
                errorText = "Display name is too long (max 64 characters)."
                return
            }
            if (/[:,\n\r]/.test(fullName)) {
                errorText = "Display name can't contain ':', ',' or line breaks."
                return
            }
            if (/[:,\n\r]/.test(username)) {
                errorText = "That username contains invalid characters."
                return
            }
            if (password.length < 6) {
                errorText = "Use a password with at least 6 characters."
                return
            }
            if (password !== confirmPasswordField.text) {
                errorText = "The passwords don't match."
                return
            }
            var result = SysInfo.accountAdd(page.verifiedPassword, username, fullName, password)
            if (result === "ok") {
                close()
                page.afterChange("Account created for " + username + "@" + SysInfo.hostname() + ".")
            } else if (page.isIncorrect(result)) {
                page.verifiedPassword = ""
                close()
                page.setNotice("Incorrect password. Please try again.", true)
            } else {
                errorText = page.extractError(result)
            }
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(440, parent ? parent.width - 32 : 440)
        modal: true
        padding: 20
        closePolicy: Popup.CloseOnEscape
        onOpened: fullNameField.forceActiveFocus()
        onClosed: {
            fullNameField.text = ""
            usernameField.text = ""
            newPasswordField.text = ""
            confirmPasswordField.text = ""
            errorText = ""
        }
        background: Rectangle {
            color: page.pageCard
            radius: 18
            border { color: page.pageBorder; width: 1 }
        }

        contentItem: ColumnLayout {
            spacing: 10

            Text {
                Layout.fillWidth: true
                text: "Add account"
                color: page.pageText
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }

            Text {
                Layout.fillWidth: true
                text: "Create another administrator account for this device."
                color: page.pageMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Text {
                Layout.fillWidth: true
                Layout.topMargin: 2
                text: "Display name"
                color: page.pageMuted
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
            ProfileField {
                id: fullNameField
                Layout.fillWidth: true
                placeholderText: "Name shown on the lock screen (optional)"
                maximumLength: 64
            }

            Text {
                Layout.fillWidth: true
                Layout.topMargin: 2
                text: "Username"
                color: page.pageMuted
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
            ProfileField {
                id: usernameField
                Layout.fillWidth: true
                placeholderText: "Lowercase letters and numbers"
                maximumLength: 32
                inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
            }

            Text {
                Layout.fillWidth: true
                Layout.topMargin: 2
                text: "Password"
                color: page.pageMuted
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
            ProfileField {
                id: newPasswordField
                Layout.fillWidth: true
                echoMode: TextInput.Password
                placeholderText: "At least 6 characters"
            }
            ProfileField {
                id: confirmPasswordField
                Layout.fillWidth: true
                echoMode: TextInput.Password
                placeholderText: "Confirm password"
                onAccepted: addDialog.create()
            }

            Text {
                visible: addDialog.errorText !== ""
                Layout.fillWidth: true
                text: addDialog.errorText
                color: page.errorText
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8

                Item { Layout.fillWidth: true }

                ProfileButton {
                    label: "Cancel"
                    onClicked: addDialog.close()
                }
                ProfileButton {
                    label: "Create account"
                    primary: true
                    onClicked: addDialog.create()
                }
            }
        }
    }

    // ── Manage another account ────────────────────────────────────────────
    Dialog {
        id: manageDialog
        property string targetUsername: ""
        property string errorText: ""
        property string successText: ""
        property bool confirmingDelete: false
        property bool updatingPassword: false

        function openFor(user) {
            targetUsername = String(user.username || "")
            manageNameField.text = String(user.display_name || "")
            manageNewPassword.text = ""
            manageConfirmPassword.text = ""
            errorText = ""
            successText = ""
            confirmingDelete = false
            open()
        }

        function showError(result) {
            successText = ""
            confirmingDelete = false
            errorText = page.extractError(result)
        }

        function showSuccess(message) {
            errorText = ""
            successText = message
        }

        function handleFailure(result) {
            if (page.isIncorrect(result)) {
                page.verifiedPassword = ""
                close()
                page.setNotice("Incorrect password. Please try again.", true)
                return true
            }
            showError(result)
            return false
        }

        function saveName() {
            var name = manageNameField.text.trim()
            if (name.length > 64) {
                errorText = "Display name is too long (max 64 characters)."
                successText = ""
                return
            }
            if (/[:,\n\r]/.test(name)) {
                errorText = "Display name can't contain ':', ',' or line breaks."
                successText = ""
                return
            }
            var result = SysInfo.accountSetName(page.verifiedPassword, targetUsername, name)
            if (result === "ok") {
                page.refresh()
                showSuccess("Display name updated.")
                page.notifyProfileCard()
            } else {
                handleFailure(result)
            }
        }

        function choosePicture() {
            imageDialog.purpose = "other"
            imageDialog.targetUsername = targetUsername
            imageDialog.open()
        }

        function resetPicture() {
            var result = SysInfo.accountResetAvatar(page.verifiedPassword, targetUsername)
            if (result === "ok") {
                page.refresh()
                page.notifyProfileCard()
                showSuccess("Profile picture reset to default.")
            } else {
                handleFailure(result)
            }
        }

        function updatePassword() {
            var next = manageNewPassword.text
            if (next.length < 6) {
                successText = ""
                errorText = "Use a new password with at least 6 characters."
                return
            }
            if (next !== manageConfirmPassword.text) {
                successText = ""
                errorText = "The new passwords don't match."
                return
            }
            var result = SysInfo.accountSetPassword(page.verifiedPassword, targetUsername, next)
            if (result === "ok") {
                manageNewPassword.text = ""
                manageConfirmPassword.text = ""
                showSuccess("Password updated.")
            } else {
                handleFailure(result)
            }
        }

        function removeAccount() {
            var result = SysInfo.accountDelete(page.verifiedPassword, targetUsername)
            if (result === "ok") {
                close()
                page.afterChange("Account @" + targetUsername + " was removed.")
            } else {
                handleFailure(result)
            }
        }

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(460, parent ? parent.width - 32 : 460)
        modal: true
        padding: 20
        closePolicy: Popup.CloseOnEscape
        onClosed: {
            confirmingDelete = false
            errorText = ""
            successText = ""
            manageNameField.text = ""
            manageNewPassword.text = ""
            manageConfirmPassword.text = ""
            targetUsername = ""
        }
        background: Rectangle {
            color: page.pageCard
            radius: 18
            border { color: page.pageBorder; width: 1 }
        }

        contentItem: Flickable {
            id: manageFlick
            implicitHeight: Math.min(manageColumn.implicitHeight, 520)
            contentWidth: width
            contentHeight: manageColumn.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            ColumnLayout {
                id: manageColumn
                width: manageFlick.width
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    UserAvatar {
                        Layout.preferredWidth: 52
                        Layout.preferredHeight: 52
                        size: 52
                        ring: true
                        source: manageUser && manageUser.avatar ? String(manageUser.avatar) : ""
                        name: manageUser && manageUser.display_name ? String(manageUser.display_name) : ""
                        username: manageUser && manageUser.username ? String(manageUser.username) : ""
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Text {
                            Layout.fillWidth: true
                            text: manageUser && manageUser.display_name ? String(manageUser.display_name) : String(manageDialog.targetUsername)
                            color: page.pageText
                            font.pixelSize: 16
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }

                        Text {
                            Layout.fillWidth: true
                            text: String(manageDialog.targetUsername) + "@" + SysInfo.hostname() + " · Administrator"
                            color: page.pageMuted
                            font.pixelSize: 12
                            elide: Text.ElideRight
                        }
                    }

                    ProfileButton {
                        label: "Close"
                        compact: true
                        onClicked: manageDialog.close()
                    }
                }

                Text {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    text: "Display name"
                    color: page.pageMuted
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    ProfileField {
                        id: manageNameField
                        Layout.fillWidth: true
                        placeholderText: "Display name"
                        maximumLength: 64
                        onAccepted: manageDialog.saveName()
                    }
                    ProfileButton {
                        label: "Save"
                        compact: true
                        onClicked: manageDialog.saveName()
                    }
                }

                Text {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    text: "Profile picture"
                    color: page.pageMuted
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: manageUser && manageUser.avatar_custom === true ? "Custom picture" : "Default picture"
                        color: page.pageText
                        font.pixelSize: 13
                        elide: Text.ElideRight
                    }
                    ProfileButton {
                        label: "Reset"
                        compact: true
                        visible: manageUser && manageUser.avatar_custom === true
                        onClicked: manageDialog.resetPicture()
                    }
                    ProfileButton {
                        label: "Choose image…"
                        compact: true
                        onClicked: manageDialog.choosePicture()
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    height: 1
                    color: page.pageBorder
                }

                Text {
                    Layout.fillWidth: true
                    Layout.topMargin: 2
                    text: "Set a new password"
                    color: page.pageMuted
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    ProfileField {
                        id: manageNewPassword
                        Layout.fillWidth: true
                        echoMode: TextInput.Password
                        placeholderText: "New password"
                    }
                    ProfileField {
                        id: manageConfirmPassword
                        Layout.fillWidth: true
                        echoMode: TextInput.Password
                        placeholderText: "Confirm"
                        onAccepted: manageDialog.updatePassword()
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Item { Layout.fillWidth: true }

                    ProfileButton {
                        label: "Update password"
                        compact: true
                        onClicked: manageDialog.updatePassword()
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    height: 1
                    color: page.pageBorder
                }

                // Status / errors
                Text {
                    visible: manageDialog.errorText !== "" || manageDialog.successText !== ""
                    Layout.fillWidth: true
                    text: manageDialog.errorText !== "" ? manageDialog.errorText : manageDialog.successText
                    color: manageDialog.errorText !== "" ? page.errorText : page.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                // Delete account (inline two-step confirmation)
                RowLayout {
                    visible: !manageDialog.confirmingDelete
                    Layout.fillWidth: true
                    Layout.topMargin: 2
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: "Remove this account and its home folder."
                        color: page.pageMuted
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                    ProfileButton {
                        label: "Delete account"
                        destructive: true
                        compact: true
                        onClicked: {
                            manageDialog.errorText = ""
                            manageDialog.successText = ""
                            manageDialog.confirmingDelete = true
                        }
                    }
                }

                ColumnLayout {
                    visible: manageDialog.confirmingDelete
                    Layout.fillWidth: true
                    Layout.topMargin: 2
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: "Delete @" + String(manageDialog.targetUsername) + "? Their home folder and files will be removed. This can't be undone."
                        color: page.errorText
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Item { Layout.fillWidth: true }

                        ProfileButton {
                            label: "Cancel"
                            compact: true
                            onClicked: manageDialog.confirmingDelete = false
                        }
                        ProfileButton {
                            label: "Delete account"
                            destructive: true
                            compact: true
                            onClicked: manageDialog.removeAccount()
                        }
                    }
                }

                Item { height: 2 }
            }
        }
    }

    // ── Image picker (shared by own profile and other accounts) ────────────
    FileDialog {
        id: imageDialog
        property string purpose: "current"
        property string targetUsername: ""

        title: "Choose a profile picture"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.bmp *.gif)"]
        fileMode: FileDialog.OpenFile

        onAccepted: {
            var target = imageDialog.purpose === "other" ? imageDialog.targetUsername : page.currentUser.username
            var result = SysInfo.accountSetAvatar(page.verifiedPassword, target, String(selectedFile))
            if (result === "ok") {
                page.refresh()
                page.notifyProfileCard()
                if (imageDialog.purpose === "other") {
                    manageDialog.errorText = ""
                    manageDialog.successText = "Profile picture updated."
                } else {
                    page.afterChange("Profile picture updated.")
                }
            } else if (page.isIncorrect(result)) {
                page.verifiedPassword = ""
                if (imageDialog.purpose === "other")
                    manageDialog.close()
                page.setNotice("Incorrect password. Please try again.", true)
            } else if (imageDialog.purpose === "other") {
                manageDialog.successText = ""
                manageDialog.errorText = page.extractError(result)
            } else {
                page.setNotice(page.extractError(result), true)
            }
        }
    }
}

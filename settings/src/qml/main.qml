import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt5Compat.GraphicalEffects
import dev.vamoraos.SysInfo 1.0
import "components"

ApplicationWindow {
    id: root
    visible: true
    flags: Qt.FramelessWindowHint | Qt.Window
    color: "transparent"
    // Never let the minimum size reach the screen size on phones (a 360dp-wide
    // screen with minimumWidth 360 made the WM refuse to maximize the window).
    minimumWidth: Math.min(360, Screen.width - 1)
    minimumHeight: Math.min(540, Screen.height - 1)
    width: Math.min(1020, Screen.width)
    height: Math.min(700, Screen.height)
    // Keep the window title in sync with the visible pane, as a settings
    // window's titlebar/task entry should identify where you are.
    title: (root.isMobile && !root.mobileDetailOpen)
           ? "Settings"
           : root.categoryTitleFor(root.selected) + " — Settings"
    // Phone-sized screens: open maximized (fills the screen, no floating window).
    visibility: Screen.width < 700 ? Window.Maximized : Window.Windowed

    readonly property bool isMobile: width < 700
    readonly property int chromeHeight: 46
    // Qt does not always report Maximized (e.g. under Wayland when the
    // compositor, not this window, changed the state), so a window that fills
    // the screen's width and nearly all of its height counts as maximized too.
    readonly property bool windowIsMaximized: visibility === Window.Maximized
        || visibility === Window.FullScreen
        || (Screen.width > 0 && width >= Screen.width - 2 && height >= Screen.height * 0.9)
    // The window follows the same VamoraSys `wm.*` keys the compositor reads:
    // one corner radius, titlebar buttons and animations. Corners are square
    // when maximized. (`wm.corner_radius` is the single window radius; the
    // outline follows it.)
    property int wmCornerRadius: wmRadiusFrom("wm.corner_radius")
    property bool wmButtonMinimize: wmBoolFrom("wm.button_minimize", true)
    property bool wmButtonMaximize: wmBoolFrom("wm.button_maximize", true)
    property bool wmButtonClose: wmBoolFrom("wm.button_close", true)
    property bool wmAnimations: wmBoolFrom("wm.animations", true)
    readonly property int rTL: windowIsMaximized ? 0 : wmCornerRadius
    readonly property int rTR: windowIsMaximized ? 0 : wmCornerRadius
    readonly property int rBL: windowIsMaximized ? 0 : wmCornerRadius
    readonly property int rBR: windowIsMaximized ? 0 : wmCornerRadius
    // Theme fade length; 0 when wm.animations is off.
    readonly property int fadeMs: wmAnimations ? 220 : 0

    function wmRadiusFrom(key) {
        var v = parseInt(SysInfo.getSetting(key))
        return isNaN(v) ? 12 : Math.max(0, Math.min(64, v))
    }
    function wmBoolFrom(key, fallback) {
        var v = SysInfo.getSetting(key)
        return v === "true" ? true : (v === "false" ? false : fallback)
    }
    readonly property int resizeMargin: 7
    font.family: "Instrument Sans, Inter, system-ui, sans-serif"

    // Instrument Sans ships inside the app (and the system), so Settings looks the same everywhere.
    FontLoader { source: "qrc:/assets/fonts/instrument-sans/InstrumentSans-Regular.ttf" }
    FontLoader { source: "qrc:/assets/fonts/instrument-sans/InstrumentSans-Medium.ttf" }
    FontLoader { source: "qrc:/assets/fonts/instrument-sans/InstrumentSans-SemiBold.ttf" }
    FontLoader { source: "qrc:/assets/fonts/instrument-sans/InstrumentSans-Bold.ttf" }

    // Path to icon svgs, relative to this file. The overlay recolors the same
    // SVG assets so they remain legible in both light and dark mode.
    property string iconBase: "./assets/icons/"

    // ── Palette ────────────────────────────────────────────────────────────
    // Keep the shell on Vamora's zinc scale: true black/white surfaces, a
    // quiet blue accent, and no competing saturated colors.
    property string appearanceTheme: {
        var value = SysInfo.getAppearanceTheme()
        return value === "light" || value === "dark" ? value : "dark"
    }
    readonly property bool darkTheme: appearanceTheme !== "light"
    property color bgPrimary:    darkTheme ? "#000000" : "#fafafa"
    property color bgSurface:    darkTheme ? "#18181b" : "#ffffff"
    property color bgCard:       darkTheme ? "#27272a" : "#f4f4f5"
    property color bgCardHover:  darkTheme ? "#3f3f46" : "#e4e4e7"
    property color borderColor:  darkTheme ? "#27272a" : "#e4e4e7"
    property color txtPrimary:   darkTheme ? "#f4f4f5" : "#18181b"
    property color txtSecondary: darkTheme ? "#a1a1aa" : "#52525b"
    // Muted text still meets 4.5:1 on every zinc surface it sits on
    // (search placeholders on bgCard, captions on cards, hints on the page).
    property color txtMuted:     darkTheme ? "#94949c" : "#63636b"
    // Palette colors fade instead of jumping when the theme changes.
    Behavior on bgPrimary { ColorAnimation { duration: root.fadeMs } }
    Behavior on bgSurface { ColorAnimation { duration: root.fadeMs } }
    Behavior on bgCard { ColorAnimation { duration: root.fadeMs } }
    Behavior on bgCardHover { ColorAnimation { duration: root.fadeMs } }
    Behavior on borderColor { ColorAnimation { duration: root.fadeMs } }
    Behavior on txtPrimary { ColorAnimation { duration: root.fadeMs } }
    Behavior on txtSecondary { ColorAnimation { duration: root.fadeMs } }
    Behavior on txtMuted { ColorAnimation { duration: root.fadeMs } }
    // Loaded once at startup via `vamorasys settings get appearance.accent_color`.
    // VamifyPage pushes new values in here (same pattern as appearanceTheme)
    // after a successful `vamorasys settings set`, so every page that reads
    // root.accentColor picks up the change immediately.
    property color accentColor: {
        var value = SysInfo.getAccentColor()
        return value.indexOf("error") !== 0 ? value : "#7dd3fc"
    }

    background: Rectangle {
        topLeftRadius: root.rTL
        topRightRadius: root.rTR
        bottomLeftRadius: root.rBL
        bottomRightRadius: root.rBR
        color: root.bgPrimary
        border.color: root.borderColor
        border.width: root.windowIsMaximized ? 0 : 1
    }

    component WindowControl: Rectangle {
        property string iconName: ""
        property string accessibleName: ""
        property bool danger: false
        signal activated()

        width: 28
        height: 28
        radius: 14
        color: hoverArea.containsMouse ? (danger ? "#e81123" : root.bgCardHover) : "transparent"
        scale: hoverArea.pressed ? 0.88 : 1
        activeFocusOnTab: visible
        Accessible.role: Accessible.Button
        Accessible.name: accessibleName.length > 0 ? accessibleName : iconName
        Accessible.onPressAction: activated()
        Behavior on color { ColorAnimation { duration: root.wmAnimations ? 120 : 0 } }
        Behavior on scale { NumberAnimation { duration: root.wmAnimations ? 90 : 0; easing.type: Easing.OutCubic } }

        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            radius: width / 2
            color: "transparent"
            border.width: 2
            border.color: root.accentColor
            visible: hoverArea.parent.activeFocus
        }

        AppIcon {
            anchors.centerIn: parent
            name: parent.iconName
            iconSize: 20
            tint: parent.danger && hoverArea.containsMouse ? "#ffffff" : root.txtPrimary
        }

        MouseArea {
            id: hoverArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                root.clearItemFocus()
                hoverArea.parent.activated()
            }
        }

        Keys.onReturnPressed: function(event) {
            activated()
            event.accepted = true
        }
        Keys.onEnterPressed: function(event) {
            activated()
            event.accepted = true
        }
        Keys.onSpacePressed: function(event) {
            activated()
            event.accepted = true
        }
    }

    Rectangle {
        id: windowChrome
        z: 100
        anchors { top: parent.top; left: parent.left; right: parent.right }
        height: root.chromeHeight
        topLeftRadius: root.rTL
        topRightRadius: root.rTR
        bottomLeftRadius: 0
        bottomRightRadius: 0
        color: root.bgPrimary
        border.color: root.bgPrimary
        border.width: 0

        // Back button — only shown on mobile, only in the detail view, and
        // only takes the place of the chrome title's usual left margin.
        Item {
            id: chromeBackButton
            visible: root.isMobile && root.mobileDetailOpen
            anchors { left: parent.left; leftMargin: 4; verticalCenter: parent.verticalCenter }
            width: visible ? 44 : 0
            height: 44
            activeFocusOnTab: visible
            Accessible.role: Accessible.Button
            Accessible.name: "Back"
            Accessible.description: "Return to Settings"
            Accessible.onPressAction: root.goBack()

            function goBack() {
                if (mobileDetailPane.isNestedPage && mobileDetailPane.loadedItem) {
                    if (mobileDetailPane.loadedItem.goBack !== undefined)
                        mobileDetailPane.loadedItem.goBack()
                    else
                        mobileDetailPane.loadedItem.activeSection = "overview"
                } else {
                    root.mobileDetailOpen = false
                }
            }

            Rectangle {
                anchors.fill: parent
                anchors.margins: 4
                radius: 18
                color: "transparent"
                border.width: 2
                border.color: root.accentColor
                visible: chromeBackButton.activeFocus
            }

            AppIcon { anchors.centerIn: parent; name: "chevron-left"; iconSize: 18 }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    root.clearItemFocus()
                    chromeBackButton.goBack()
                }
            }
            Keys.onReturnPressed: function(event) {
                chromeBackButton.goBack()
                event.accepted = true
            }
            Keys.onEnterPressed: function(event) {
                chromeBackButton.goBack()
                event.accepted = true
            }
            Keys.onSpacePressed: function(event) {
                chromeBackButton.goBack()
                event.accepted = true
            }
        }

        Text {
            anchors {
                left: chromeBackButton.visible ? chromeBackButton.right : parent.left
                leftMargin: chromeBackButton.visible ? 4 : 20
                right: windowControls.left
                rightMargin: 12
                verticalCenter: parent.verticalCenter
            }
            text: root.chromeTitle
            color: root.txtPrimary
            font.pixelSize: 13 + (1 - root.mobileTitleProgress) * 11
            font.weight: root.mobileTitleProgress > 0.6 ? Font.DemiBold : Font.Bold
            elide: Text.ElideRight
        }

        Row {
            id: windowControls
            anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
            spacing: 4

            WindowControl {
                visible: root.wmButtonMinimize
                iconName: "minimize"
                onActivated: root.showMinimized()
            }
            WindowControl {
                visible: root.wmButtonMaximize
                iconName: root.windowIsMaximized ? "restore" : "maximize"
                onActivated: {
                    if (root.windowIsMaximized)
                        root.showNormal()
                    else
                        root.showMaximized()
                }
            }
            WindowControl {
                visible: root.wmButtonClose
                iconName: "close"
                danger: true
                onActivated: root.close()
            }
        }

        MouseArea {
            anchors {
                left: chromeBackButton.visible ? chromeBackButton.right : parent.left
                right: windowControls.left
                top: parent.top
                bottom: parent.bottom
            }
            cursorShape: Qt.SizeAllCursor
            onPressed: root.startSystemMove()
            onDoubleClicked: {
                if (root.windowIsMaximized)
                    root.showNormal()
                else
                    root.showMaximized()
            }
        }
    }

    // Frameless windows do not get native resize handles, so provide them
    // around all four sides and corners.
    MouseArea {
        z: 101
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
        width: root.resizeMargin
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeHorCursor
        onPressed: root.startSystemResize(Qt.LeftEdge)
    }
    MouseArea {
        z: 101
        anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
        width: root.resizeMargin
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeHorCursor
        onPressed: root.startSystemResize(Qt.RightEdge)
    }
    MouseArea {
        z: 101
        anchors { left: parent.left; right: parent.right; top: parent.top }
        height: root.resizeMargin
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeVerCursor
        onPressed: root.startSystemResize(Qt.TopEdge)
    }
    MouseArea {
        z: 101
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: root.resizeMargin
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeVerCursor
        onPressed: root.startSystemResize(Qt.BottomEdge)
    }
    MouseArea {
        z: 102
        anchors { left: parent.left; top: parent.top }
        width: root.resizeMargin + 3
        height: root.resizeMargin + 3
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeFDiagCursor
        onPressed: root.startSystemResize(Qt.TopEdge | Qt.LeftEdge)
    }
    MouseArea {
        z: 102
        anchors { right: parent.right; top: parent.top }
        width: root.resizeMargin + 3
        height: root.resizeMargin + 3
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeBDiagCursor
        onPressed: root.startSystemResize(Qt.TopEdge | Qt.RightEdge)
    }
    MouseArea {
        z: 102
        anchors { left: parent.left; bottom: parent.bottom }
        width: root.resizeMargin + 3
        height: root.resizeMargin + 3
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeBDiagCursor
        onPressed: root.startSystemResize(Qt.BottomEdge | Qt.LeftEdge)
    }
    MouseArea {
        z: 102
        anchors { right: parent.right; bottom: parent.bottom }
        width: root.resizeMargin + 3
        height: root.resizeMargin + 3
        enabled: !root.windowIsMaximized
        cursorShape: Qt.SizeFDiagCursor
        onPressed: root.startSystemResize(Qt.BottomEdge | Qt.RightEdge)
    }

    // ── State ─────────────────────────────────────────────────────────────
    property string selected: "about-device"
    property bool mobileDetailOpen: false
    property string search: ""

    function focusSearch() {
        if (root.isMobile) {
            if (!root.mobileDetailOpen)
                mobileSearch.focusInput()
        } else {
            desktopSearch.focusInput()
        }
    }

    // Pointer activation should not leave a keyboard focus ring behind.
    function clearItemFocus() {
        if (activeFocusItem && activeFocusItem !== contentItem)
            activeFocusItem.focus = false
    }

    Shortcut {
        sequence: StandardKey.Find
        enabled: !root.isMobile || !root.mobileDetailOpen
        onActivated: root.focusSearch()
    }

    // Signed-in account + other local accounts, shown by the sidebar profile
    // card and the Profile page (both read the same Rust snapshot).
    property var profileSnapshot: ({ current: "", can_manage: false, users: [] })
    readonly property var currentAccount: {
        var users = profileSnapshot && profileSnapshot.users ? profileSnapshot.users : []
        for (var i = 0; i < users.length; i++) {
            if (users[i] && users[i].is_current === true)
                return users[i]
        }
        return ({ username: "", display_name: "", avatar: "", avatar_custom: false })
    }

    function refreshProfile() {
        if (typeof SysInfo.accountsSnapshot !== "function")
            return
        var raw = SysInfo.accountsSnapshot()
        try {
            var parsed = JSON.parse(raw)
            if (parsed && parsed.users)
                profileSnapshot = parsed
        } catch (error) {}
    }

    // 0 = fully expanded ("big") title, 1 = fully collapsed (matches the
    // permanent small chrome-bar title used everywhere else). Only mobile's
    // list view collapses on scroll; desktop and the mobile detail view
    // just stay at 1 (the title they've always shown).
    readonly property real mobileTitleProgress: (root.isMobile && !root.mobileDetailOpen)
        ? Math.max(0, Math.min(1, mobileListFlick.contentY / 36))
        : 1

    // What the chrome-bar title shows: "Settings" everywhere except the
    // mobile detail view, where it becomes the current page/section title
    // (with a back button, added in the chrome bar itself below).
    readonly property string chromeTitle: (root.isMobile && root.mobileDetailOpen)
        ? (mobileDetailPane.isNestedPage
           ? ((mobileDetailPane.loadedItem && mobileDetailPane.loadedItem.activeSectionTitle !== undefined)
              ? mobileDetailPane.loadedItem.activeSectionTitle : "")
           : root.categoryTitleFor(root.selected))
        : "Settings"

    // icons.corner_radius (1-100 %, 100 = full circle); app-icon tiles use it
    // through iconRadius(size).
    property real iconCornerPct: 25
    function iconRadius(size) { return iconCornerPct / 100 * (size / 2) }

    function refreshAppearanceTheme() {
        var value = SysInfo.getAppearanceTheme()
        if (value === "dark" || value === "light")
            appearanceTheme = value
        var accent = SysInfo.getAccentColor()
        if (accent.indexOf("error") !== 0 && accent !== String(accentColor))
            accentColor = accent
        var ir = parseFloat(SysInfo.getSetting("icons.corner_radius"))
        if (!isNaN(ir))
            iconCornerPct = Math.max(1, Math.min(100, ir))
        wmCornerRadius = wmRadiusFrom("wm.corner_radius")
        wmButtonMinimize = wmBoolFrom("wm.button_minimize", true)
        wmButtonMaximize = wmBoolFrom("wm.button_maximize", true)
        wmButtonClose = wmBoolFrom("wm.button_close", true)
        wmAnimations = wmBoolFrom("wm.animations", true)
    }

    function setAppearanceTheme(value) {
        var result = SysInfo.setAppearanceTheme(value)
        if (result === "dark" || result === "light")
            appearanceTheme = result
    }

    // VamoraSys pushes its change signal through `SysInfo.settingsChanged` the
    // moment the daemon emits it — no polling delay. `navInset` follows the
    // navigation bar; the timer is only a slow safety net for when the daemon
    // is not running.
    Connections {
        target: SysInfo
        function onSettingsChanged() {
            root.navInset = SysInfo.navInset()
            root.refreshAppearanceTheme()
        }
    }
    // Pixels the navigation bar covers at the bottom (it draws over the window): scrolling
    // content pads its end by this much, so the last item rests above the bar.
    property int navInset: 0
    property int sysVersion: -1
    property int sysIdle: 0
    Timer {
        interval: 2000
        repeat: true
        running: true
        onTriggered: {
            root.navInset = SysInfo.navInset()
            var v = SysInfo.settingsVersion()
            if (v !== root.sysVersion || ++root.sysIdle >= 5) {
                root.sysVersion = v
                root.sysIdle = 0
                root.refreshAppearanceTheme()
            }
        }
    }

    // Window open: quick fade with a small settle (no scale when maximized).
    ParallelAnimation {
        id: openAnim
        NumberAnimation { target: root.contentItem; property: "opacity"; from: 0; to: 1; duration: 180; easing.type: Easing.OutCubic }
        NumberAnimation { target: root.contentItem; property: "scale"; from: root.windowIsMaximized ? 1 : 0.965; to: 1; duration: 260; easing.type: Easing.OutCubic }
    }

    // ── Deep links ────────────────────────────────────────────────────────
    // `vamora-settings --page <page>[/<section>]`, e.g. `--page vamify/homescreen`.
    // <page> is a settingId from settingsList, "profile" or "vamify".
    property string pendingSection: ""
    function openFromArguments() {
        var args = Qt.application.arguments
        var i = args.indexOf("--page")
        if (i < 0 || i + 1 >= args.length) return
        var parts = args[i + 1].split("/")
        var id = parts[0] === "vamify" ? "personalization" : parts[0]
        if (id !== "profile" && categoryTitleFor(id) === "Settings") return
        pendingSection = parts[1] || ""
        openSetting(id)
        // pages that were already loaded don't fire onLoaded again
        mobileDetailPane.applySection()
        desktopDetailPane.applySection()
        Qt.callLater(function() { root.pendingSection = "" })
    }

    Component.onCompleted: {
        SysInfo.watchSettings()
        refreshAppearanceTheme()
        refreshProfile()
        SysInfo.startNavigation()
        openFromArguments()
        if (root.wmAnimations) openAnim.start()
    }

    // ── Categories ────────────────────────────────────────────────────────
    // Each maps to a real page under pages/. "About Device" is the only one
    // currently backed by live data (via the Rust SysInfo singleton) — the
    // rest are still working on mock/local state until their own backends
    // land, same as before.
    ListModel {
        id: settingsList
        ListElement { settingId: "about-device";   title: "About Device";       subtitle: "System info, kernel, build";        icon: "info";         page: "pages/AboutPage.qml" }
        ListElement { settingId: "network";        title: "Network & Connections"; subtitle: "Wi-Fi, Bluetooth, VPN";         icon: "wifi";         page: "pages/ConnectionsPage.qml" }
        ListElement { settingId: "devices";        title: "Connected Devices";  subtitle: "Nearby devices & sharing";        icon: "usb";          page: "pages/ConnectedDevicesPage.qml" }
        ListElement { settingId: "sound";        title: "Sound and vibration";  subtitle: "Sound mode & Volume";        icon: "volume/high";          page: "pages/SoundPage.qml" }
        ListElement { settingId: "display";        title: "Display";  subtitle: "Scale & layout";        icon: "settings";          page: "pages/DisplayPage.qml" }
        ListElement { settingId: "personalization"; title: "Vamify";   subtitle: "Theme, accent, wallpaper";          icon: "palette";      page: "pages/VamifyPage.qml" }
        ListElement { settingId: "security";       title: "Security & Privacy"; subtitle: "Lock screen, permissions, firewall"; icon: "shield-check"; page: "pages/SecurityPage.qml" }
        ListElement { settingId: "advanced";        title: "Advanced Features";  subtitle: "Developer tools & system options";        icon: "sliders-horizontal";          page: "pages/AdvancedPage.qml" }
        ListElement { settingId: "apps";           title: "Apps";               subtitle: "Installed apps & permissions";      icon: "apps";         page: "pages/AppsPage.qml" }
        ListElement { settingId: "accessibility";  title: "Accessibility";      subtitle: "Vision, hearing, dexterity";        icon: "accessibility"; page: "pages/AccessibilityPage.qml" }
        ListElement { settingId: "support";        title: "Help & Support";     subtitle: "Docs, diagnostics, updates";        icon: "help-circle";  page: "pages/HelpPage.qml" }
        ListElement { settingId: "appsettings";           title: "Application Settings";               subtitle: "All settings in one place";      icon: "settings";         page: "pages/AppSettingsPage.qml" }
    }

    function pageFor(id) {
        if (id === "profile")
            return "pages/ProfilePage.qml"
        for (var i = 0; i < settingsList.count; i++)
            if (settingsList.get(i).settingId === id)
                return settingsList.get(i).page
        return settingsList.get(0).page
    }

    function openSetting(id) {
        if (id === "profile")
            root.refreshProfile()
        root.selected = id
        root.mobileDetailOpen = true
    }

    // ── Reusable pieces ───────────────────────────────────────────────────

    // Small bare icon (no container), points at assets/icons/<name>.svg
    component AppIcon: Item {
        property string name: ""
        property int iconSize: 16
        property color tint: root.darkTheme ? "#e4e4e7" : "#303640"
        width: iconSize; height: iconSize

        Image {
            id: iconSource
            anchors.fill: parent
            source: root.iconBase + name + ".svg"
            fillMode: Image.PreserveAspectFit
            smooth: true
            visible: false
            sourceSize: Qt.size(iconSize * 2, iconSize * 2)
        }

        ColorOverlay {
            anchors.fill: iconSource
            source: iconSource
            color: tint
        }
    }

    // Icon in a rounded card box, used in list rows / empty states
    component IconGlyph: Rectangle {
        property string glyph: ""
        width: 36; height: 36; radius: 10
        color: root.bgCard
        AppIcon { anchors.centerIn: parent; name: glyph; iconSize: Math.round(parent.width * 0.44) }
    }

    component SettingRow: Rectangle {
        id: row
        required property string rowId
        required property string rowTitle
        required property string rowSubtitle
        required property string rowIcon
        property bool isFirst: false
        property bool isLast: false
        property bool active: false
        signal tapped()

        Layout.fillWidth: true
        height: 60
        scale: mouse.pressed ? 0.985 : 1
        Behavior on scale { NumberAnimation { duration: root.wmAnimations ? 90 : 0; easing.type: Easing.OutCubic } }
        color: active ? root.bgCard : (mouse.containsMouse ? root.bgCardHover : "transparent")
        Behavior on color { ColorAnimation { duration: root.wmAnimations ? 100 : 0 } }

        // Match SettingsListPane's radius: 20 so hover/active fill follows
        // the container's rounded top/bottom corners instead of cutting square.
        topLeftRadius:     row.isFirst ? 20 : 0
        topRightRadius:    row.isFirst ? 20 : 0
        bottomLeftRadius:  row.isLast  ? 20 : 0
        bottomRightRadius: row.isLast  ? 20 : 0

        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: row.rowTitle
        Accessible.description: row.rowSubtitle
        Accessible.onPressAction: row.activate()

        function activate() {
            row.tapped()
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: 2
            z: 3
            topLeftRadius: Math.max(0, row.topLeftRadius - 2)
            topRightRadius: Math.max(0, row.topRightRadius - 2)
            bottomLeftRadius: Math.max(0, row.bottomLeftRadius - 2)
            bottomRightRadius: Math.max(0, row.bottomRightRadius - 2)
            color: "transparent"
            border.width: 2
            border.color: root.accentColor
            visible: row.activeFocus
        }

        Keys.onReturnPressed: function(event) {
            row.activate()
            event.accepted = true
        }
        Keys.onEnterPressed: function(event) {
            row.activate()
            event.accepted = true
        }
        Keys.onSpacePressed: function(event) {
            row.activate()
            event.accepted = true
        }

        Rectangle {
            visible: !row.isLast
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 16 }
            height: 1
            color: root.borderColor
        }

        RowLayout {
            anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
            spacing: 12
            IconGlyph { glyph: row.rowIcon }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: row.rowTitle; color: root.txtPrimary; font { pixelSize: 13; weight: Font.Medium } }
                Text { text: row.rowSubtitle; color: root.txtSecondary; font.pixelSize: 11; elide: Text.ElideRight; Layout.fillWidth: true }
            }
            AppIcon { name: "chevron-right"; iconSize: 16 }
        }

        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                root.clearItemFocus()
                row.activate()
            }
        }
    }

    // ── Profile card (sidebar / top of the mobile list) ───────────────────
    component ProfileCard: Rectangle {
        id: card
        signal tapped()

        readonly property var account: root.currentAccount
        readonly property bool active: root.selected === "profile"
        readonly property bool hovered: cardMouse.containsMouse

        implicitHeight: 76
        radius: 20
        color: active ? root.bgCard : (hovered ? root.bgCardHover : root.bgSurface)
        border { color: root.borderColor; width: 1 }
        scale: cardMouse.pressed ? 0.985 : 1
        Behavior on color { ColorAnimation { duration: root.wmAnimations ? 110 : 0 } }
        Behavior on scale { NumberAnimation { duration: root.wmAnimations ? 90 : 0; easing.type: Easing.OutCubic } }
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: {
            var name = card.account.display_name ? String(card.account.display_name)
                       : (card.account.username ? String(card.account.username) : "Your profile")
            return "Profile, " + name
        }
        Accessible.description: card.account.username ? card.account.username + "@" + SysInfo.hostname() : "Account and other users"
        Accessible.onPressAction: card.activate()

        function activate() {
            card.tapped()
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: 2
            z: 3
            radius: Math.max(0, card.radius - 2)
            color: "transparent"
            border.width: 2
            border.color: root.accentColor
            visible: card.activeFocus
        }

        Keys.onReturnPressed: function(event) {
            card.activate()
            event.accepted = true
        }
        Keys.onEnterPressed: function(event) {
            card.activate()
            event.accepted = true
        }
        Keys.onSpacePressed: function(event) {
            card.activate()
            event.accepted = true
        }

        RowLayout {
            anchors { fill: parent; leftMargin: 14; rightMargin: 12 }
            spacing: 12

            UserAvatar {
                Layout.preferredWidth: 44
                Layout.preferredHeight: 44
                size: 44
                ring: true
                source: card.account.avatar ? String(card.account.avatar) : ""
                name: card.account.display_name ? String(card.account.display_name) : ""
                username: card.account.username ? String(card.account.username) : ""
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                Text {
                    Layout.fillWidth: true
                    text: card.account.display_name ? String(card.account.display_name)
                          : (card.account.username ? String(card.account.username) : "Your profile")
                    color: root.txtPrimary
                    font.pixelSize: 14
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                }

                Text {
                    Layout.fillWidth: true
                    text: card.account.username ? card.account.username + "@" + SysInfo.hostname() : "Account & other users"
                    color: root.txtSecondary
                    font.pixelSize: 12
                    elide: Text.ElideRight
                }
            }

            AppIcon { name: "chevron-right"; iconSize: 16 }
        }

        MouseArea {
            id: cardMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                root.clearItemFocus()
                card.activate()
            }
        }
    }

    // ── List pane content (shared between mobile & desktop) ─────────────
    component SettingsListPane: Rectangle {
        id: listPane
        radius: 20
        color: root.bgSurface
        border { color: root.borderColor; width: 1 }
        implicitHeight: listCol.implicitHeight

        readonly property int matchCount: {
            var q = root.search.toLowerCase()
            if (q === "")
                return settingsList.count
            var count = 0
            for (var i = 0; i < settingsList.count; i++) {
                var item = settingsList.get(i)
                if (item.title.toLowerCase().indexOf(q) >= 0 ||
                        item.subtitle.toLowerCase().indexOf(q) >= 0)
                    count++
            }
            return count
        }

        ColumnLayout {
            id: listCol
            anchors.fill: parent
            spacing: 0

            Text {
                Layout.fillWidth: true
                visible: listPane.matchCount === 0
                text: "No settings match \"" + root.search + "\"."
                color: root.txtSecondary
                font.pixelSize: 13
                wrapMode: Text.WordWrap
                horizontalAlignment: Text.AlignHCenter
                topPadding: 24
                bottomPadding: 24
                leftPadding: 20
                rightPadding: 20
            }

            Repeater {
                model: settingsList
                delegate: SettingRow {
                    required property string settingId
                    required property string title
                    required property string subtitle
                    required property string icon
                    required property int index
                    Layout.fillWidth: true
                    visible: root.search === "" ||
                             title.toLowerCase().indexOf(root.search.toLowerCase()) >= 0 ||
                             subtitle.toLowerCase().indexOf(root.search.toLowerCase()) >= 0
                    rowId: settingId
                    rowTitle: title
                    rowSubtitle: subtitle
                    rowIcon: icon
                    isFirst: index === 0
                    isLast: index === settingsList.count - 1
                    active: root.selected === settingId
                    onTapped: root.openSetting(settingId)
                }
            }
        }
    }

    // ── Detail pane: loads the real page for whatever category is selected.
    // Each page under pages/ is self-contained and self-scrolling (its own
    // ScrollView), so the Loader just needs to fill the available area.
    component DetailPane: Item {
        property alias loadedItem: pageLoader.item
        readonly property bool isNestedPage: pageLoader.item &&
                                             pageLoader.item.activeSection !== undefined &&
                                             pageLoader.item.activeSection !== "overview"

        function applySection() {
            if (root.pendingSection !== "" && pageLoader.item && pageLoader.item.activeSection !== undefined)
                pageLoader.item.activeSection = root.pendingSection
        }

        Loader {
            id: pageLoader
            anchors.fill: parent
            source: root.pageFor(root.selected)
            transform: Translate { id: pageShift }
            // Each page eases in (fade + short rise) when picked.
            onLoaded: {
                applySection()
                if (root.wmAnimations) pageEnter.restart()
            }

            ParallelAnimation {
                id: pageEnter
                NumberAnimation { target: pageLoader; property: "opacity"; from: 0; to: 1; duration: 180; easing.type: Easing.OutCubic }
                NumberAnimation { target: pageShift; property: "y"; from: 14; to: 0; duration: 240; easing.type: Easing.OutCubic }
            }
        }
    }

    function categoryTitleFor(id) {
        if (id === "profile")
            return "Profile"
        for (var i = 0; i < settingsList.count; i++)
            if (settingsList.get(i).settingId === id)
                return settingsList.get(i).title
        return "Settings"
    }

    // ── Mobile layout ─────────────────────────────────────────────────────
    ColumnLayout {
        visible: root.isMobile
        anchors { fill: parent; topMargin: root.chromeHeight }
        spacing: 0

        // List view: scrolls its own content.
        Flickable {
            id: mobileListFlick
            visible: !root.mobileDetailOpen
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: width
            contentHeight: mobileListContent.implicitHeight + 32
            bottomMargin: root.navInset
            clip: true

            ColumnLayout {
                id: mobileListContent
                x: 16; y: 16
                width: parent.width - 32
                spacing: 16
                ProfileCard {
                    visible: root.search === ""
                    Layout.fillWidth: true
                    onTapped: root.openSetting("profile")
                }
                SettingsListPane { Layout.fillWidth: true }
                Item { height: 80 } // room for floating search
            }
        }

        // Detail view: the loaded page owns its own scrolling/margins.
        Item {
            id: mobileDetailContainer
            visible: root.mobileDetailOpen
            Layout.fillWidth: true
            Layout.fillHeight: true
            DetailPane {
                id: mobileDetailPane
                anchors.fill: parent
            }
        }
    }

    // Floating mobile search pill
    SearchField {
        id: mobileSearch
        visible: root.isMobile && !root.mobileDetailOpen
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
        implicitHeight: 48
        radius: 24
        placeholder: "Search settings"
        text: root.search
        onTextChanged: root.search = text
    }

    // ── Desktop layout ────────────────────────────────────────────────────
    Item {
        id: desktopRoot
        visible: !root.isMobile
        anchors { fill: parent; topMargin: root.chromeHeight + 12; leftMargin: 24; rightMargin: 24; bottomMargin: 1 }

        readonly property real sidebarWidth: 320
        readonly property real gap: 24

        // Sidebar (fixed width, anchored — not Layout-managed)
        Item {
            id: sidebarArea
            anchors { top: parent.top; bottom: parent.bottom; left: parent.left }
            width: desktopRoot.sidebarWidth

            SearchField {
                id: desktopSearch
                anchors { top: parent.top; left: parent.left; right: parent.right }
                implicitHeight: 44
                placeholder: "Search settings"
                text: root.search
                onTextChanged: root.search = text
            }

            Flickable {
                id: desktopListFlick
                anchors { top: desktopSearch.bottom; topMargin: 12; left: parent.left; right: parent.right; bottom: parent.bottom }
                contentWidth: width
                contentHeight: desktopSidebarContent.implicitHeight
                bottomMargin: root.navInset
                clip: true

                // The profile card sits under the search box and scrolls with
                // the list, but stays its own card rather than a list row.
                ColumnLayout {
                    id: desktopSidebarContent
                    width: desktopListFlick.width
                    spacing: 12

                    ProfileCard {
                        id: desktopProfileCard
                        visible: root.search === ""
                        Layout.fillWidth: true
                        onTapped: root.openSetting("profile")
                    }

                    SettingsListPane {
                        id: desktopList
                        Layout.fillWidth: true
                    }
                }
            }
        }

        // Detail pane: the loaded page owns its own scrolling.
        DetailPane {
            id: desktopDetailPane
            anchors { top: parent.top; bottom: parent.bottom; left: sidebarArea.right; leftMargin: desktopRoot.gap; right: parent.right }
        }
    }
}

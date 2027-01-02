import QtQuick
import QtQuick.Controls
import Qt5Compat.GraphicalEffects
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import "../components"
import lib.vamora.althyn

Window {
    id: window
    visible: true
    width: screen.width
    height: deviceInfo.statusbarSize()
    title: "Vamora StatusBar"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint

    // Wayland (layer-shell). Top-layer bar spanning the output width that
    // reserves its own height, replacing the X11 strut. Ignored on X11.
    LayerShell.Window.scope: "althyn-bar"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.exclusionZone: height
    color: "transparent"
    x: 0
    y: 0

    // ---- Vamora/AlthynUI palette (zinc, follows appearance.theme) ----
    property color cBarBg: isDark ? "#09090b" : "#fafafa"        // zinc-950/50, solid
    property color cHover: effDark ? "#40272a2e" : "#40d4d4d8"    // zinc-800/300 hover overlay
    property color cDivider: effDark ? "#33ffffff" : "#33000000"
    property color cText: effDark ? "#f4f4f5" : "#18181b"         // zinc-100/900
    property color cTextMuted: effDark ? "#a1a1aa" : "#52525b"    // zinc-400/600
    property color cAccent: "#2563eb"           // Vamora blue-600, same in both themes
    // Theme colors fade instead of jumping when the theme or panel style changes.
    Behavior on cBarBg { ColorAnimation { duration: 220 } }
    Behavior on cHover { ColorAnimation { duration: 220 } }
    Behavior on cDivider { ColorAnimation { duration: 220 } }
    Behavior on cText { ColorAnimation { duration: 220 } }
    Behavior on cTextMuted { ColorAnimation { duration: 220 } }
    Behavior on cAccent { ColorAnimation { duration: 220 } }

    property date currentTime: new Date()
    property int iconSize: 17
    // Phones get a larger hit area inside the (taller) bar.
    property int trayBtnSize: phoneOrTablet ? 36 : 28

    // Places a popup window. x/y position it on X11; on Wayland the
    // compositor owns window positions (Qt resets x/y to 0), so the popups
    // take posX/posY as layer-shell margins instead.
    function placePopup(item, px, py) {
        item.x = px
        item.y = py
        item.posX = px
        item.posY = py
    }

    function closePanels() {
        calendarLoader.active = false
        quickSettingsLoader.active = false
        notificationLoader.active = false
        trayLoader.active = false
    }

    // mode: "popup" (under the Vamora button), "center" or "maximized".
    // True while the menu window is up and not already on its way out. A menu
    // that closed itself leaves the Loader active with a hidden window, so
    // `startMenu.active` alone can not tell open from closed.
    readonly property bool startMenuShown: startMenu.active && startMenu.item !== null
        && startMenu.item.visible && !startMenu.item.closing

    function toggleStartMenu() {
        if (startMenuShown) startMenu.item.closeAnimated()
        else openStartMenu("popup")
    }

    function openStartMenu(mode) {
        closePanels()
        startMenu.active = false   // always a fresh instance, so it plays its open animation
        startMenu.active = true
        var m = startMenu.item
        if (mode === "center")
            placePopup(m, Math.round((Screen.width - m.panelW) / 2), Math.round((Screen.height - m.panelH) / 2))
        else
            placePopup(m, window.x + 8, window.y + window.height + 6)
        if (mode === "maximized") {
            m.statusBarHeight = window.height
            m.toggleMaximize()
        }
        m.requestActivate()
    }

    MenuApi { id: menuApi }
    // Colour an app asked for over D-Bus (service.vamora.althyn.statusbar); "" = shell default.
    property string overrideColor: ""
    readonly property bool hasOverride: overrideColor !== "" && !panelOpen
    readonly property bool overrideDark: {
        if (overrideColor === "") return false
        var c = Qt.color(overrideColor)
        return (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) < 0.5
    }

    Timer {
        interval: 150
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            var bar = String(menuApi.takeBar())
            if (bar !== "") {
                var bp = bar.split(" ")
                if (bp[0] === "panel") { window.externalPanel = bp[1] === "1"; panelExpiry.restart() }
                else window.overrideColor = bp[0] === "color" ? bp[1] : ""
            }
            var request = String(menuApi.take())
            if (request === "")
                return
            var parts = request.split(" ")
            if (parts[0] === "close") {
                if (startMenuShown) startMenu.item.closeAnimated()
                else startMenu.active = false
            } else if (parts[0] === "toggle" && startMenuShown)
                startMenu.item.closeAnimated()
            else
                openStartMenu(parts[1])
        }
    }

    function openQuickSettings() {
        if (quickSettingsLoader.active) {
            quickSettingsLoader.active = false
        } else {
            startMenu.active = false
            calendarLoader.active = false
            notificationLoader.active = false
            trayLoader.active = false
            quickSettingsLoader.active = true
            var full = quickSettingsLoader.item.fullscreen
            placePopup(quickSettingsLoader.item,
                full ? 0 : window.x + window.width - quickSettingsLoader.item.width - window.sideInset,
                full ? window.y + window.height : window.y + window.height + 6)
        }
    }

    // Notification centre. On phones/tablets there is no bell button, so it
    // opens at the left edge (swipe down from the top-left half of the bar).
    function openNotifications() {
        if (notificationLoader.active) {
            notificationLoader.active = false
        } else {
            startMenu.active = false
            calendarLoader.active = false
            quickSettingsLoader.active = false
            trayLoader.active = false
            notificationLoader.active = true
            var px = window.phoneOrTablet
                ? window.sideInset : notificationButton.mapToItem(window.contentItem, 0, 0).x
            placePopup(notificationLoader.item, window.x + px, window.y + window.height + 6)
        }
    }

    UserInfo {
        id: userInfo
    }

    ThemeManager {
        id: themeManager
    }

    // Form factor comes from VamoraSys (`vamorasys device get form_factor`).
    DeviceInfo {
        id: deviceInfo
    }

    // Same check the dock uses for auto-hide: is a (non-homescreen) app maximized?
    // With none, the bar is fully transparent (wallpaper shows through).
    BarMaximized {
        id: barMax
    }
    property bool appMaximized: false
    Timer {
        interval: 60
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: window.appMaximized = barMax.appMaximized()
    }

    // While transparent, the clock/icons follow the brightness of whatever is
    // under the bar (sampled from the real screen pixels, X11): black on light,
    // white on dark. With a maximized app the themed solid bar + theme colours
    // are used. Hysteresis (0.42 / 0.58) stops flicker near mid-grey and keeps
    // the bar's own glyph pixels from flipping the decision.
    BarLuma {
        id: barLuma
    }
    property bool underDark: false
    // Full-screen control center (phones): the bar stays visible on top of the same blurred backdrop.
    readonly property bool ccOpen: quickSettingsLoader.item !== null
        && quickSettingsLoader.item.visible && quickSettingsLoader.item.fullscreen
    readonly property bool menuMax: startMenu.item !== null && startMenu.item.isMaximized
    // A full-screen panel is open under the bar: the bar shows the same backdrop.
    property bool externalPanel: false
    // The owner re-sends SetPanel(true) every second; if it dies the bar lets go.
    Timer { id: panelExpiry; interval: 3500; onTriggered: window.externalPanel = false }
    readonly property bool panelOpen: ccOpen || menuMax || externalPanel
    readonly property bool effDark: window.hasOverride ? window.overrideDark : ((window.panelOpen || window.appMaximized) ? isDark : window.underDark)
    Timer {
        interval: 500
        running: !window.appMaximized
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            var r = Screen.devicePixelRatio
            var l = barLuma.luminance(0, 0, Math.round(window.width * r),
                                      Math.round(window.height * r))
            if (l < 0) return
            if (window.underDark) { if (l > 0.58) window.underDark = false }
            else if (l < 0.42) window.underDark = true
        }
    }

    // Phones and tablets (incl. foldables): no start-menu button.
    property bool phoneOrTablet: false
    Timer {
        interval: 30000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            window.phoneOrTablet = deviceInfo.isPhoneOrTablet()
            window.cornerPadding = deviceInfo.cornerPadding()
        }
    }

    // Side margins: 8 dp on a plain rectangular screen; on rounded screens the
    // larger rounded-corner padding (VamoraSys statusbar.corner_padding, or the
    // per-form-factor default) wins — same rule as Android's status bar.
    property int cornerPadding: 0
    readonly property real sideInset: Math.max(8, window.cornerPadding)

    // Date next to the clock only when there is room: below 600 dp wide
    // (Android's "compact" width class — phones) the clock is just "09:45".
    readonly property bool compactClock: window.width < 600

    // Local QML-native mirror of themeManager.darkMode. Reading the C++/Rust
    // property directly in bindings depends on cxx-qt correctly registering
    // a NOTIFY signal for it — assigning it into a plain QML property here
    // sidesteps that entirely, since QML's own property system always
    // notifies dependents on assignment, regardless of what's happening on
    // the Rust side.
    property bool isDark: true
    property string panelStyle: "tint"
    property color accentColor: "#2563eb"

    // Same trick for the network indicators: mirror the Rust values into
    // plain QML properties on every refresh so the icons always update.
    property bool netWifiOn: false
    property int netWifiBars: 0
    property bool netBluetoothOn: false
    property bool batPresent: false
    property int batPercent: 100
    property bool batCharging: false
    property int batType: 1   // statusbar.battery_type: 1 % beside, 2 % inside, 3 no %
    property int volLevel: 100
    property bool volMuted: false
    function syncNetwork() {
        userInfo.refresh()
        netWifiOn = userInfo.wifi_enabled
        netWifiBars = userInfo.wifi_strength
        netBluetoothOn = userInfo.bluetooth_on
        batPresent = userInfo.battery_present
        batPercent = userInfo.battery_percent
        batCharging = userInfo.battery_charging
        batType = userInfo.battery_type
        volLevel = userInfo.volume_level
        volMuted = userInfo.volume_muted
    }

    function syncVolume() {
        userInfo.refreshVolume()
        volLevel = userInfo.volume_level
        volMuted = userInfo.volume_muted
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: currentTime = new Date()
    }

    Timer {
        interval: 5000
        running: true
        repeat: true
        onTriggered: syncNetwork()
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: syncVolume()
    }

    // Statusbar never closes, so it can't pick up appearance.theme changes
    // on relaunch like other apps do — poll instead.
    // Re-read on the VamoraSys change signal (about 0.1 s), so theme changes show live.
    ThemeWatcher {
        onChanged: {
            isDark = themeManager.refresh()
            panelStyle = themeManager.panelStyle()
            accentColor = themeManager.accentColor()
        }
    }

    Rectangle {
        id: dock
        anchors.fill: parent
        // Bar states: see statusbar/README.md ("Status bar states"). While a panel is open the
        // base stays transparent and the panel overlay below paints the bar, so it can never
        // look like a separate component.
        color: window.hasOverride ? window.overrideColor : ((window.appMaximized && !window.panelOpen) ? cBarBg : "transparent")
        Behavior on color { ColorAnimation { duration: 120 } }
        radius: 0
        border.width: 0

        GlassBackdrop {
            anchors.fill: parent
            visible: window.panelOpen && panelStyle !== "normal"
            opacity: window.menuMax ? startMenu.item.openProgress : 1
            tinted: panelStyle === "tint" || panelStyle === "accent"
            accent: panelStyle === "accent" ? accentColor : "transparent"
            dark: isDark
            source: "file://" + deviceInfo.wallpaperPath()
            blurApi: themeManager
            blurActive: window.menuMax ? startMenu.item.openProgress >= 0.999 : true
        }
        // Panel open (maximized start menu / full-screen control centre): the bar wears the
        // panel's own top colour. Phone: the panel is one flat colour, so the bar is that colour.
        // Desktop start menu: the menu's title-bar colour. Fades in with the panel's slide-up.
        Rectangle {
            anchors.fill: parent
            visible: window.panelOpen
            opacity: window.menuMax ? startMenu.item.openProgress : 1
            color: window.phoneOrTablet
                ? (panelStyle !== "normal" ? "transparent" : (isDark ? "#18181b" : "#fafafa"))
                : (panelStyle !== "normal" ? "transparent" : (isDark ? "#18181b" : "#fafafa"))
            Behavior on color { ColorAnimation { duration: 220 } }
        }

        // Touch-first devices: swipe down from the top edge — left half opens
        // the notification centre, right half opens the control centre.
        DragHandler {
            id: swipeDown
            target: null
            enabled: window.phoneOrTablet
            property bool fired: false
            onActiveChanged: if (!active) fired = false
            onTranslationChanged: {
                if (!fired && translation.y > 20
                        && translation.y > Math.abs(translation.x)) {
                    fired = true
                    if (centroid.pressPosition.x < window.width / 2) {
                        if (!notificationLoader.active) window.openNotifications()
                    } else {
                        if (!quickSettingsLoader.active) window.openQuickSettings()
                    }
                }
            }
        }

        Item {
            anchors.fill: parent
            anchors.leftMargin: window.sideInset
            anchors.rightMargin: window.sideInset

            // LEFT SIDE
            Row {
                id: leftRow
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6

                Button { // start button (hidden on phones and tablets)
                    id: startBtn
                    visible: !window.phoneOrTablet
                    width: trayBtnSize
                    height: trayBtnSize
                    padding: 0
                    hoverEnabled: true

                    // Press dips the logo, release springs it back.
                    scale: down ? 0.84 : 1
                    Behavior on scale { NumberAnimation { duration: 130; easing.type: Easing.OutBack; easing.overshoot: 2 } }

                    background: Rectangle {
                        radius: 8
                        color: (startBtn.down || startBtn.hovered || window.startMenuShown) ? cHover : "#00000000"
                        Behavior on color { ColorAnimation { duration: 140 } }
                    }

                    Accessible.name: window.startMenuShown ? "Close Start menu" : "Open Start menu"
                    onClicked: window.toggleStartMenu()

                    Image {
                        anchors.centerIn: parent
                        width: parent.width - 8
                        height: parent.height - 8
                        source: "../../assets/Vamora.svg"
                        // Logo lifts a little while the menu is open.
                        opacity: startBtn.down ? 0.75 : 1
                        scale: window.startMenuShown ? 1.08 : 1
                        Behavior on opacity { NumberAnimation { duration: 100 } }
                        Behavior on scale { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
                    }
                }

                DividerV {
                    visible: !window.phoneOrTablet
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 4
                    color: window.cDivider
                }

                Button { // time
                    width: window.compactClock ? time.implicitWidth + 20 : 118
                    height: trayBtnSize
                    padding: 0

                    background: Rectangle {
                        color: "#00000000"
                        radius: 8
                        MouseArea {
                            anchors.fill: parent
                            hoverEnabled: true
                            onEntered: parent.color = cHover
                            onExited: parent.color = "#00000000"
                        }
                    }

                    Accessible.name: "Open calendar"
                    onClicked: { // time / clock button
                        if ( calendarLoader.active ) {
                            calendarLoader.active = false;
                        } else {
                            startMenu.active = false;   // force the other one shut first
                            quickSettingsLoader.active = false;
                            notificationLoader.active = false;
                            trayLoader.active = false;
                            calendarLoader.active = true;
                            placePopup(calendarLoader.item, window.x + 8, window.y + window.height + 6)
                        }
                    }
                    Text {
                        id: time
                        anchors.centerIn: parent
                        text: Qt.formatDateTime(currentTime, window.compactClock ? "hh:mm" : "hh:mm  ddd, d MMM")
                        color: cText
                        font.weight: Font.Medium
                        font.pixelSize: 13
                        font.family: "Instrument Sans"
                    }
                }

                Button { // notification (hidden on phones/tablets: swipe down from the top-left instead)
                    id: notificationButton
                    property int unread: 0
                    NotificationStore { id: barNotifications }
                    Timer {
                        interval: 3000; repeat: true; running: true; triggeredOnStart: true
                        onTriggered: {
                            try { notificationButton.unread = JSON.parse(barNotifications.json()).length } catch (e) { notificationButton.unread = 0 }
                        }
                    }
                    visible: !window.phoneOrTablet
                    width: trayBtnSize
                    height: trayBtnSize
                    padding: 0

                    background: Rectangle {
                        color: "#00000000"
                        radius: 8
                        MouseArea {
                            anchors.fill: parent
                            hoverEnabled: true
                            onEntered: parent.color = cHover
                            onExited: parent.color = "#00000000"
                        }
                    }

                    Image {
                        anchors.centerIn: parent
                        width: iconSize
                        height: iconSize
                        source: notificationButton.unread > 0 ? "../../assets/icons/notification/bell-dot.svg" : "../../assets/icons/notification/bell.svg"
                        layer.enabled: true
                        layer.effect: ColorOverlay {
                            color: cText
                        }
                    }

                    Accessible.name: "Open notifications"
                    onClicked: window.openNotifications()
                }
            }

            // RIGHT SIDE
            Row {
                id: rightRow
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2

                Button {
                    id: trayButton
                    width: trayBtnSize
                    height: trayBtnSize
                    padding: 0
                    background: Rectangle {
                        color: "#00000000"
                        radius: 8
                        MouseArea {
                            anchors.fill: parent
                            hoverEnabled: true
                            onEntered: parent.color = cHover
                            onExited: parent.color = "#00000000"
                        }
                    }
                    Image {
                        anchors.centerIn: parent
                        width: iconSize
                        height: iconSize
                        source: "../../assets/icons/arrows/arrowdown.svg"
                        layer.enabled: true
                        layer.effect: ColorOverlay {
                            color: cText
                        }
                    }

                    Accessible.name: trayLoader.active ? "Close system tray" : "Open system tray"
                    onClicked: {
                        if (trayLoader.active) {
                            trayLoader.active = false
                        } else {
                            startMenu.active = false
                            calendarLoader.active = false
                            quickSettingsLoader.active = false
                            notificationLoader.active = false
                            trayLoader.active = true
                            var point = trayButton.mapToItem(
                                window.contentItem, 0, 0)
                            placePopup(trayLoader.item,
                                window.x + point.x - trayLoader.item.width + trayButton.width,
                                window.y + window.height + 6)
                        }
                    }
                }

                // These indicators remain visible, but form one control-center
                // button. The single hover surface spans all three icons.
                Button {
                    id: controlCenterButton
                    Accessible.name: "Open quick settings"
                    // fit the icons (+4dp each side) so the cluster sits flush with the bar's right margin
                    width: ccIcons.width + 8
                    height: trayBtnSize
                    padding: 0

                    background: Rectangle {
                        radius: 8
                        color: controlCenterMouse.containsMouse
                            ? cHover : "#00000000"
                    }

                    Row {
                        id: ccIcons
                        anchors.centerIn: parent
                        spacing: 7

                        Image {
                            width: iconSize
                            height: iconSize
                            source: (volMuted || volLevel <= 0)
                                ? "../../assets/icons/volume-x.svg"
                                : (volLevel < 50
                                    ? "../../assets/icons/volume-1.svg"
                                    : "../../assets/icons/volume-2.svg")
                            layer.enabled: true
                            layer.effect: ColorOverlay { color: cText }
                        }

                        // Only while Bluetooth is powered on.
                        Image {
                            width: iconSize
                            height: iconSize
                            visible: netBluetoothOn
                            source: "../../assets/icons/bluetooth.svg"
                            layer.enabled: true
                            layer.effect: ColorOverlay { color: cText }
                        }

                        // Hidden entirely while Wi-Fi is off or there is no Wi-Fi device.
                        Image {
                            width: iconSize
                            height: iconSize
                            visible: netWifiOn
                            source: {
                                switch (netWifiBars) {
                                    case 4: return "../../assets/icons/wifi/wifi.svg"
                                    case 3: return "../../assets/icons/wifi/wifi-high.svg"
                                    case 2: return "../../assets/icons/wifi/wifi-low.svg"
                                    case 1: return "../../assets/icons/wifi/wifi-low.svg"
                                    default: return "../../assets/icons/wifi/wifi-zero.svg"
                                }
                            }
                            layer.enabled: true
                            layer.effect: ColorOverlay { color: cText }
                        }

                        // Battery: "74%" next to a plain level icon; a bolt over the icon while
                        // charging. Hidden on machines without a battery.
                        Row {
                            id: battery
                            visible: batPresent
                            spacing: 4
                            height: iconSize
                            readonly property color levelColor: batCharging ? "#34d399"
                                : (batPercent <= 20 ? "#ef4444" : cText)

                            Text {
                                visible: batType === 1
                                height: iconSize
                                verticalAlignment: Text.AlignVCenter
                                text: batPercent + "%"
                                color: cText
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }

                            Item {
                                width: batType === 2 ? 32 : 28
                                height: iconSize

                                Rectangle {
                                    id: batBody
                                    readonly property bool inside: batType === 2
                                    y: (parent.height - height) / 2
                                    width: inside ? 28 : 24
                                    height: inside ? 15 : 12
                                    radius: inside ? 5 : 4
                                    color: "transparent"
                                    border.width: 1.5
                                    border.color: Qt.rgba(cText.r, cText.g, cText.b, 0.6)

                                    Rectangle {
                                        x: 2; y: 2
                                        height: parent.height - 4
                                        width: Math.max(batPercent > 0 ? 3 : 0, (parent.width - 4) * batPercent / 100)
                                        radius: 2
                                        color: battery.levelColor
                                        opacity: batBody.inside ? 0.4 : 1
                                    }

                                    // Style 2: percentage inside, with a small bolt while charging.
                                    Row {
                                        visible: batBody.inside
                                        anchors.centerIn: parent
                                        spacing: 1
                                        Image {
                                            visible: batCharging
                                            width: 7; height: 10
                                            anchors.verticalCenter: parent.verticalCenter
                                            source: "../../assets/icons/battery/bolt.svg"
                                            layer.enabled: true
                                            layer.effect: ColorOverlay { color: cText }
                                        }
                                        Text {
                                            text: batPercent
                                            color: cText
                                            font.pixelSize: 11
                                            font.bold: true
                                        }
                                    }
                                }
                                Rectangle {
                                    x: batBody.width + 1; width: 2; height: 4
                                    anchors.verticalCenter: batBody.verticalCenter
                                    radius: 1
                                    color: Qt.rgba(cText.r, cText.g, cText.b, 0.6)
                                }

                                // Charging bolt: a little taller than the battery, with a
                                // contrasting rim so it reads on top of the fill.
                                Item {
                                    visible: batCharging && !batBody.inside
                                    width: 16; height: 18
                                    x: batBody.x + (batBody.width - width) / 2
                                    y: (parent.height - height) / 2
                                    Image {
                                        anchors.centerIn: parent
                                        width: 18; height: 20
                                        source: "../../assets/icons/battery/bolt.svg"
                                        layer.enabled: true
                                        layer.effect: ColorOverlay { color: effDark ? "#18181b" : "#fafafa" }
                                    }
                                    Image {
                                        anchors.centerIn: parent
                                        width: 15; height: 17
                                        source: "../../assets/icons/battery/bolt.svg"
                                        layer.enabled: true
                                        layer.effect: ColorOverlay { color: effDark ? "#f4f4f5" : "#18181b" }
                                    }
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: controlCenterMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: window.openQuickSettings()
                    }
                }
            }
        }
    }

    Loader {
        id: startMenu
        source: "../startmenu/window.qml"
        active: false
    }

    // Once the menu window has closed (exit animation done, click-outside,
    // Escape...), unload it so the next click opens it instead of "closing" it.
    Connections {
        target: startMenu.item
        ignoreUnknownSignals: true
        function onVisibleChanged() {
            Qt.callLater(function() {
                if (startMenu.item && !startMenu.item.visible)
                    startMenu.active = false
            })
        }
    }

    Loader {
        id: calendarLoader
        source: "../calendar/window.qml"
        active: false
    }

    Loader {
        id: quickSettingsLoader
        source: "../quicksettings/window.qml"
        active: false
    }

    Loader {
        id: notificationLoader
        source: "../notifications/window.qml"
        active: false
    }

    // Volume indicator (volume keys): a window that only exists while it is showing.
    Loader {
        id: osdLoader
        source: "../osd/window.qml"
        active: true
        onLoaded: item.suppressed = Qt.binding(function() { return quickSettingsLoader.active })
    }

    Loader {
        id: trayLoader
        source: "../tray/window.qml"
        active: false
    }
}

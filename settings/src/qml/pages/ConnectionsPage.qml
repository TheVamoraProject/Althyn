import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt5Compat.GraphicalEffects
import dev.vamoraos.SysInfo 1.0
import "../components"

Item {
    id: connectionsPage

    property string activeSection: "overview"

    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 24

    property string currentTheme: {
        var value = SysInfo.getAppearanceTheme()
        return value === "light" || value === "dark" ? value : "dark"
    }

    property string accentColor: {
        var value = SysInfo.getAccentColor()
        return value.indexOf("error") !== 0 ? value : "#3b82f6"
    }

    readonly property color pageCard:
        currentTheme === "light" ? "#ffffff" : "#18181b"

    readonly property color pageText:
        currentTheme === "light" ? "#18181b" : "#f4f4f5"

    readonly property color pageMuted:
        currentTheme === "light" ? "#71717a" : "#a1a1aa"

    readonly property color pageBorder:
        currentTheme === "light" ? "#e4e4e7" : "#27272a"

    readonly property color pageHover:
        currentTheme === "light" ? "#f4f4f5" : "#27272a"

    // Live state, read from the system (NetworkManager, BlueZ, rfkill) and
    // refreshed by statusTimer below. "on" / "off" / "absent" (no such radio).
    property string wifiState: SysInfo.radioState("wifi")
    property string bluetoothState: SysInfo.radioState("bluetooth")
    property bool airplaneMode: SysInfo.airplaneMode()
    property var ethernet: parseJson(SysInfo.ethernetInfo(), {
        present: false, connected: false, device: "", connection: "",
        ip: "", speed: 0, managed: false
    })

    readonly property bool wifiEnabled: wifiState === "on"
    readonly property bool bluetoothEnabled: bluetoothState === "on"
    readonly property bool ethernetConnected: ethernet.connected

    property var wifiList: []
    property var bluetoothList: []

    // The lists are kept in models that are updated in place (by SSID / address), so
    // rows are not rebuilt every poll: the page keeps its scroll position and nothing flickers.
    ListModel { id: wifiModel }
    ListModel { id: bluetoothModel }

    // Last error from the system, shown at the top of the section.
    property string notice: ""
    // Things that were started in the background and have not finished yet.
    property string pendingSsid: ""
    property string pendingMac: ""
    property string passwordFor: ""
    property bool bluetoothScanning: false
    property bool wifiScanning: false

    // What we are connected to, for the overview ("" = nothing).
    property string wifiName: ""
    property string bluetoothNames: ""

    property bool vpnConnected: false
    property bool privateDnsEnabled: false
    property bool printingEnabled: true

    function parseJson(text, fallback) {
        try {
            return JSON.parse(text)
        } catch (e) {
            return fallback
        }
    }

    // Make `model` match `list`: remove what is gone, update, insert and reorder the rest.
    function syncModel(model, list, key) {
        for (let i = model.count - 1; i >= 0; i--) {
            let still = false
            for (let j = 0; j < list.length; j++) {
                if (list[j][key] === model.get(i)[key]) { still = true; break }
            }
            if (!still)
                model.remove(i)
        }
        for (let i = 0; i < list.length; i++) {
            let found = -1
            for (let j = i; j < model.count; j++) {
                if (model.get(j)[key] === list[i][key]) { found = j; break }
            }
            if (found === -1) {
                model.insert(i, list[i])
            } else {
                if (found !== i)
                    model.move(found, i, 1)
                model.set(i, list[i])
            }
        }
    }

    function refreshStatus() {
        wifiState = SysInfo.radioState("wifi")
        bluetoothState = SysInfo.radioState("bluetooth")
        airplaneMode = SysInfo.airplaneMode()
        ethernet = parseJson(SysInfo.ethernetInfo(), ethernet)
        wifiName = wifiEnabled ? SysInfo.wifiActiveSsid() : ""
        bluetoothNames = bluetoothEnabled ? SysInfo.bluetoothConnectedNames() : ""
    }

    function refreshWifi() {
        var list = wifiEnabled ? parseJson(SysInfo.wifiNetworks(), []) : []
        for (let i = 0; i < list.length; i++) {
            if (list[i].active && list[i].ssid === pendingSsid)
                pendingSsid = ""
        }
        wifiList = list
        syncModel(wifiModel, list, "ssid")
    }

    function refreshBluetooth() {
        var list = bluetoothEnabled ? parseJson(SysInfo.bluetoothDevices(), []) : []
        for (let i = 0; i < list.length; i++) {
            if (list[i].connected && list[i].mac === pendingMac)
                pendingMac = ""
        }
        // Connected first, then paired, then everything else found nearby.
        list.sort(function(a, b) {
            return (b.connected - a.connected) || (b.paired - a.paired)
                    || a.name.localeCompare(b.name)
        })
        bluetoothList = list
        syncModel(bluetoothModel, list, "mac")
    }

    // Show the new section's list right away instead of at the next poll.
    onActiveSectionChanged: {
        notice = ""
        passwordFor = ""
        refreshLists()
    }

    function refreshLists() {
        if (activeSection === "wifi")
            refreshWifi()
        else if (activeSection === "bluetooth")
            refreshBluetooth()
    }

    // Every action the system can refuse comes back as "ok" or "error: ...".
    function report(result) {
        notice = result.indexOf("error:") === 0 ? result.substring(7) : ""
        settleTimer.restart()
        return notice === ""
    }

    function setWifi(on) {
        wifiState = on ? "on" : "off"
        report(SysInfo.setRadio("wifi", on))
    }

    function setBluetooth(on) {
        bluetoothState = on ? "on" : "off"
        report(SysInfo.setRadio("bluetooth", on))
    }

    function setAirplane(on) {
        airplaneMode = on
        report(SysInfo.setAirplaneMode(on))
    }

    function setEthernet(on) {
        report(SysInfo.setEthernet(on))
    }

    function connectWifi(ssid, password) {
        passwordFor = ""
        pendingSsid = ssid
        if (report(SysInfo.wifiConnect(ssid, password)))
            connectTimeout.restart()
        else
            pendingSsid = ""
    }

    function connectBluetooth(mac, paired) {
        pendingMac = mac
        var result = paired ? SysInfo.bluetoothConnect(mac)
                            : SysInfo.bluetoothPair(mac)
        if (report(result))
            connectTimeout.restart()
        else
            pendingMac = ""
    }

    function scanWifi() {
        if (report(SysInfo.wifiScan())) {
            wifiScanning = true
            wifiScanTimeout.restart()
        }
    }

    function scanBluetooth() {
        if (report(SysInfo.bluetoothScan())) {
            bluetoothScanning = true
            scanTimeout.restart()
        }
    }

    function signalIcon(signal) {
        if (signal >= 75) return "wifi/four"
        if (signal >= 50) return "wifi/three"
        if (signal >= 25) return "wifi/two"
        if (signal >= 1) return "wifi/one"
        return "wifi/zero"
    }

    Timer {
        id: statusTimer
        interval: 2000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            connectionsPage.refreshStatus()
            connectionsPage.refreshLists()
        }
    }

    // Re-read shortly after an action so the page shows what really happened.
    Timer {
        id: settleTimer
        interval: 700
        onTriggered: {
            connectionsPage.refreshStatus()
            connectionsPage.refreshLists()
        }
    }

    // A connect or pair that has not finished by now did not work.
    Timer {
        id: connectTimeout
        interval: 30000
        onTriggered: {
            if (connectionsPage.pendingSsid !== "")
                connectionsPage.notice = "Could not connect to " + connectionsPage.pendingSsid
            if (connectionsPage.pendingMac !== "")
                connectionsPage.notice = "Could not connect to the device"
            connectionsPage.pendingSsid = ""
            connectionsPage.pendingMac = ""
        }
    }

    Timer {
        id: wifiScanTimeout
        interval: 4000
        onTriggered: connectionsPage.wifiScanning = false
    }

    Timer {
        id: scanTimeout
        interval: 10000
        onTriggered: connectionsPage.bluetoothScanning = false
    }

    function refreshTheme() {
        var theme = SysInfo.getAppearanceTheme()

        if (theme === "light" || theme === "dark")
            connectionsPage.currentTheme = theme

        var accent = SysInfo.getAccentColor()

        if (accent.indexOf("error") !== 0)
            connectionsPage.accentColor = accent
    }

    Connections {
        target: SysInfo
        function onSettingsChanged() { connectionsPage.refreshTheme() }
    }

    // Safety net for when the daemon is not running; normal updates are pushed.
    Timer {
        interval: 5000
        running: true
        repeat: true
        onTriggered: connectionsPage.refreshTheme()
    }

    component Card: Rectangle {
        default property alias contentData: cardContent.data

        Layout.fillWidth: true
        radius: 14
        color: connectionsPage.pageCard
        border.color: connectionsPage.pageBorder
        border.width: 1
        clip: true

        implicitHeight: cardContent.implicitHeight

        Column {
            id: cardContent

            anchors.left: parent.left
            anchors.right: parent.right

            spacing: 0
        }
    }

    component Glyph: Item {
        property string name: ""
        property color tint: connectionsPage.pageText

        width: 24
        height: 24

        Image {
            id: glyphSource

            anchors.fill: parent
            source: "../assets/icons/" + parent.name + ".svg"
            sourceSize: Qt.size(48, 48)
            visible: false
        }

        ColorOverlay {
            anchors.fill: glyphSource
            source: glyphSource
            color: parent.tint
        }
    }

    // One Wi-Fi network or Bluetooth device. Same look as SettingsRow.
    component DeviceRow: Rectangle {
        id: deviceRow

        property string title: ""
        property string subtitle: ""
        property string icon: ""
        property string actionLabel: ""
        property bool active: false
        property bool isFirst: false
        property bool isLast: false

        signal clicked
        signal actionClicked

        width: parent ? parent.width : 0
        height: 60

        color: rowArea.containsMouse ? connectionsPage.pageHover : "transparent"

        topLeftRadius: isFirst ? 14 : 0
        topRightRadius: isFirst ? 14 : 0
        bottomLeftRadius: isLast ? 14 : 0
        bottomRightRadius: isLast ? 14 : 0

        Rectangle {
            visible: !deviceRow.isFirst

            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.leftMargin: 16

            height: 1
            color: connectionsPage.pageBorder
        }

        MouseArea {
            id: rowArea

            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor

            onClicked: deviceRow.clicked()
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 14

            spacing: 12

            Glyph {
                name: deviceRow.icon
                tint: deviceRow.active ? connectionsPage.accentColor
                                       : connectionsPage.pageText
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: deviceRow.title
                    elide: Text.ElideRight
                    color: connectionsPage.pageText
                    font.pixelSize: 14
                }

                Label {
                    Layout.fillWidth: true
                    visible: text.length > 0
                    text: deviceRow.subtitle
                    elide: Text.ElideRight
                    color: connectionsPage.pageMuted
                    font.pixelSize: 12
                }
            }

            Rectangle {
                visible: deviceRow.actionLabel.length > 0

                Layout.preferredWidth: actionText.implicitWidth + 24
                Layout.preferredHeight: 32

                radius: 16
                color: actionArea.containsMouse ? connectionsPage.pageBorder
                                                : "transparent"
                border.width: 1
                border.color: connectionsPage.pageBorder

                Label {
                    id: actionText

                    anchors.centerIn: parent
                    text: deviceRow.actionLabel
                    color: connectionsPage.pageText
                    font.pixelSize: 12
                }

                MouseArea {
                    id: actionArea

                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor

                    onClicked: deviceRow.actionClicked()
                }
            }
        }
    }

    component ConnectionToggleRow: Item {
        id: connectionRow

        property string rowLabel: ""
        property string rowSub: ""
        property bool rowOn: false
        property bool rowAvailable: true
        property bool isFirst: false
        property string targetSection: ""

        signal userToggled(bool value)

        width: parent ? parent.width : 0
        height: toggleRow.height

        ToggleRow {
            id: toggleRow

            width: parent.width

            rowLabel: connectionRow.rowLabel
            rowSub: connectionRow.rowSub
            on_: connectionRow.rowOn
            isFirst: connectionRow.isFirst

            enabled: connectionRow.rowAvailable
            opacity: connectionRow.rowAvailable ? 1 : 0.5

            onToggled: function(value) {
                connectionRow.userToggled(value)
            }
        }

        MouseArea {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.right: parent.right
            anchors.rightMargin: 70

            cursorShape: Qt.PointingHandCursor

            onClicked: {
                connectionsPage.activeSection =
                        connectionRow.targetSection
            }
        }
    }

    // "AVAILABLE NETWORKS" with a small grey refresh icon at the right end of the same line.
    component ListHeader: RowLayout {
        id: listHeader

        property string label: ""
        property bool spinning: false

        signal refresh

        Layout.fillWidth: true

        SectionHeader {
            Layout.fillWidth: true
            label: listHeader.label
        }

        Item {
            Layout.preferredWidth: 28
            Layout.preferredHeight: 28
            Layout.alignment: Qt.AlignBottom
            Layout.bottomMargin: 1

            Item {
                id: spinner

                anchors.centerIn: parent
                width: 14
                height: 14

                Image {
                    id: refreshSource

                    anchors.fill: parent
                    source: "../assets/icons/refresh.svg"
                    sourceSize: Qt.size(28, 28)
                    visible: false
                }

                // Same grey as the header text.
                ColorOverlay {
                    anchors.fill: refreshSource
                    source: refreshSource
                    color: connectionsPage.currentTheme === "light" ? "#71717a" : "#a1a1aa"
                }

                NumberAnimation on rotation {
                    running: listHeader.spinning
                    from: 0
                    to: 360
                    duration: 900
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) spinner.rotation = 0
                }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: listHeader.refresh()
            }
        }
    }

    // Error line shown above a section's lists.
    component Notice: Label {
        Layout.fillWidth: true
        visible: connectionsPage.notice !== ""
        text: connectionsPage.notice
        wrapMode: Text.WordWrap
        color: "#ef4444"
        font.pixelSize: 13
    }

    readonly property string activeSectionTitle: sectionTitle()

    function goBack() {
        activeSection = "overview"
    }

    function sectionTitle() {
        switch (activeSection) {
        case "wifi":
            return "Wi-Fi"

        case "bluetooth":
            return "Bluetooth"

        case "vpn":
            return "VPN"

        case "privateDns":
            return "Private DNS"

        case "printing":
            return "Printing"

        case "airplane":
            return "Airplane Mode"

        case "ethernet":
            return "Ethernet"

        default:
            return "Connections"
        }
    }

    ColumnLayout {
        anchors {
            fill: parent
            leftMargin: connectionsPage.pageMargin
            rightMargin: connectionsPage.pageMargin
            topMargin: connectionsPage.isMobile ? 10 : 24
            bottomMargin: connectionsPage.isMobile ? 0 : 24
        }

        spacing: connectionsPage.isMobile ? 0 : 18

        // ================================================================
        // HEADER
        // ================================================================

        // The app-level mobile header (in main.qml) already shows this
        // page's title and back button on mobile, so this in-page header
        // would just duplicate it. Only render it in the wide desktop
        // layout — same pattern as AboutPage and VamifyPage.
        RowLayout {
            visible: !connectionsPage.isMobile
            Layout.fillWidth: true
            spacing: 12

            ToolButton {
                id: backButton

                visible: connectionsPage.activeSection !== "overview"

                text: "‹"

                font.pixelSize: 32
                font.bold: false

                implicitWidth: 42
                implicitHeight: 42

                contentItem: Text {
                    text: backButton.text

                    color: connectionsPage.pageText

                    font: backButton.font

                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }

                background: Rectangle {
                    color: backButton.hovered
                           ? connectionsPage.pageHover
                           : "transparent"

                    radius: 10
                }

                onClicked: {
                    connectionsPage.activeSection = "overview"
                }
            }

            Label {
                Layout.fillWidth: true

                text: connectionsPage.sectionTitle()

                color: connectionsPage.pageText

                font.pixelSize: 26
                font.bold: true
            }
        }

        // ================================================================
        // PAGES
        // ================================================================

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true

            currentIndex: {
                switch (connectionsPage.activeSection) {
                case "wifi":
                    return 1

                case "bluetooth":
                    return 2

                case "vpn":
                    return 3

                case "privateDns":
                    return 4

                case "printing":
                    return 5

                case "airplane":
                    return 6

                case "ethernet":
                    return 7

                default:
                    return 0
                }
            }

            // ============================================================
            // OVERVIEW
            // ============================================================

            Flickable {
                id: scroller1
                SmoothScroll { target: scroller1 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: overviewColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: overviewColumn

                    width: parent.width
                    spacing: 14

                    // ----------------------------------------------------
                    // Main connections
                    // ----------------------------------------------------

                    Card {

                        ConnectionToggleRow {
                            isFirst: true
                            rowLabel: "Wi-Fi"

                            rowSub: connectionsPage.wifiState === "absent"
                                    ? "Not available"
                                    : connectionsPage.wifiEnabled
                                      ? (connectionsPage.wifiName !== "" ? connectionsPage.wifiName : "On")
                                      : "Off"

                            rowOn: connectionsPage.wifiEnabled
                            rowAvailable: connectionsPage.wifiState !== "absent"

                            targetSection: "wifi"

                            onUserToggled: function(value) {
                                connectionsPage.setWifi(value)
                            }
                        }

                        ConnectionToggleRow {
                            rowLabel: "Bluetooth"

                            rowSub: connectionsPage.bluetoothState === "absent"
                                    ? "Not available"
                                    : connectionsPage.bluetoothEnabled
                                      ? (connectionsPage.bluetoothNames !== "" ? connectionsPage.bluetoothNames : "On")
                                      : "Off"

                            rowOn: connectionsPage.bluetoothEnabled
                            rowAvailable: connectionsPage.bluetoothState !== "absent"

                            targetSection: "bluetooth"

                            onUserToggled: function(value) {
                                connectionsPage.setBluetooth(value)
                            }
                        }

                        ConnectionToggleRow {
                            rowLabel: "Ethernet"

                            rowSub: !connectionsPage.ethernet.present
                                    ? "Not available"
                                    : connectionsPage.ethernet.connected
                                      ? "Connected" : "Not connected"

                            rowOn: connectionsPage.ethernet.connected
                            rowAvailable: connectionsPage.ethernet.present
                                          && connectionsPage.ethernet.managed

                            targetSection: "ethernet"

                            onUserToggled: function(value) {
                                connectionsPage.setEthernet(value)
                            }
                        }

                        ToggleRow {
                            width: parent.width

                            rowLabel: "Airplane Mode"

                            rowSub: connectionsPage.airplaneMode
                                     ? "On"
                                     : "Off"

                            on_: connectionsPage.airplaneMode

                            onToggled: function(value) {
                                connectionsPage.setAirplane(value)
                            }
                        }
                    }

                    // ----------------------------------------------------
                    // Other connections
                    // ----------------------------------------------------

                    Card {

                        SettingsRow {
                            width: parent.width

                            rowLabel: "VPN"

                            isFirst: true

                            rowValue: connectionsPage.vpnConnected
                                      ? "Connected"
                                      : "Not connected"

                            rowIcon: "shield-check"

                            tappable: true

                            onTapped: {
                                connectionsPage.activeSection = "vpn"
                            }
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Private DNS"

                            rowValue: connectionsPage.privateDnsEnabled
                                      ? "Enabled"
                                      : "Automatic"

                            rowIcon: "settings"

                            tappable: true

                            onTapped: {
                                connectionsPage.activeSection =
                                        "privateDns"
                            }
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Printing"

                            isLast: true

                            rowValue: connectionsPage.printingEnabled
                                      ? "On"
                                      : "Off"

                            rowIcon: "hard-drive"

                            tappable: true

                            onTapped: {
                                connectionsPage.activeSection =
                                        "printing"
                            }
                        }
                    }
                }
            }

            // ============================================================
            // WI-FI
            // ============================================================

            Flickable {
                id: scroller2
                SmoothScroll { target: scroller2 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: wifiColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: wifiColumn

                    width: parent.width
                    spacing: 14

                    Notice {}

                    Card {

                        ToggleRow {
                            width: parent.width

                            rowLabel: "Wi-Fi"

                            rowSub: connectionsPage.wifiState === "absent"
                                    ? "No Wi-Fi adapter found"
                                    : connectionsPage.wifiEnabled
                                      ? "Enabled" : "Disabled"

                            on_: connectionsPage.wifiEnabled
                            enabled: connectionsPage.wifiState !== "absent"
                            opacity: enabled ? 1 : 0.5

                            isFirst: true

                            onToggled: function(value) {
                                connectionsPage.setWifi(value)
                            }
                        }
                    }

                    // Password for a new secured network
                    Card {
                        visible: connectionsPage.passwordFor !== ""

                        Column {
                            width: parent.width
                            padding: 16
                            spacing: 12

                            Label {
                                width: parent.width - 32
                                text: "Password for " + connectionsPage.passwordFor
                                elide: Text.ElideRight
                                color: connectionsPage.pageText
                                font.pixelSize: 14
                            }

                            TextField {
                                id: wifiPassword

                                width: parent.width - 32
                                echoMode: TextInput.Password
                                placeholderText: "Password"
                                color: connectionsPage.pageText
                                placeholderTextColor: connectionsPage.pageMuted
                                selectByMouse: true

                                background: Rectangle {
                                    radius: 12
                                    color: connectionsPage.pageHover
                                    border.width: 1
                                    border.color: wifiPassword.activeFocus
                                                  ? connectionsPage.accentColor
                                                  : connectionsPage.pageBorder
                                }

                                onAccepted: if (text.length > 0) {
                                    connectionsPage.connectWifi(connectionsPage.passwordFor, text)
                                    text = ""
                                }
                            }

                            Row {
                                spacing: 8

                                Rectangle {
                                    width: connectLabel.implicitWidth + 32
                                    height: 36
                                    radius: 18
                                    color: connectionsPage.pageText
                                    opacity: wifiPassword.text.length > 0 ? 1 : 0.4

                                    Label {
                                        id: connectLabel

                                        anchors.centerIn: parent
                                        text: "Connect"
                                        color: connectionsPage.currentTheme === "light"
                                               ? "#ffffff" : "#18181b"
                                        font.pixelSize: 13
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: wifiPassword.text.length > 0
                                        cursorShape: Qt.PointingHandCursor

                                        onClicked: {
                                            connectionsPage.connectWifi(connectionsPage.passwordFor, wifiPassword.text)
                                            wifiPassword.text = ""
                                        }
                                    }
                                }

                                Rectangle {
                                    width: cancelLabel.implicitWidth + 32
                                    height: 36
                                    radius: 18
                                    color: "transparent"
                                    border.width: 1
                                    border.color: connectionsPage.pageBorder

                                    Label {
                                        id: cancelLabel

                                        anchors.centerIn: parent
                                        text: "Cancel"
                                        color: connectionsPage.pageText
                                        font.pixelSize: 13
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor

                                        onClicked: {
                                            wifiPassword.text = ""
                                            connectionsPage.passwordFor = ""
                                        }
                                    }
                                }
                            }
                        }
                    }

                    ListHeader {
                        visible: connectionsPage.wifiEnabled
                        label: "Available networks"
                        spinning: connectionsPage.wifiScanning
                        onRefresh: connectionsPage.scanWifi()
                    }

                    Card {
                        visible: connectionsPage.wifiEnabled

                        Label {
                            visible: connectionsPage.wifiList.length === 0
                            width: parent.width
                            padding: 16
                            text: connectionsPage.wifiScanning ? "Scanning…" : "No networks found"
                            color: connectionsPage.pageMuted
                            font.pixelSize: 14
                        }

                        Repeater {
                            model: wifiModel

                            DeviceRow {
                                required property var model
                                required property int index

                                isFirst: index === 0
                                isLast: index === connectionsPage.wifiList.length - 1

                                title: model.ssid
                                icon: connectionsPage.signalIcon(model.signal)
                                active: model.active

                                subtitle: model.active ? "Connected"
                                          : connectionsPage.pendingSsid === model.ssid
                                            ? "Connecting…"
                                          : model.saved ? "Saved"
                                          : model.secured ? "Secured" : "Open"

                                actionLabel: model.active ? "Disconnect"
                                             : model.saved ? "Forget" : ""

                                onClicked: {
                                    if (model.active)
                                        return

                                    if (model.saved || !model.secured)
                                        connectionsPage.connectWifi(model.ssid, "")
                                    else
                                        connectionsPage.passwordFor = model.ssid
                                }

                                onActionClicked: {
                                    if (model.active)
                                        connectionsPage.report(SysInfo.wifiDisconnect())
                                    else
                                        connectionsPage.report(SysInfo.wifiForget(model.ssid))
                                }
                            }
                        }
                    }
                }
            }

            // ============================================================
            // BLUETOOTH
            // ============================================================

            Flickable {
                id: scroller3
                SmoothScroll { target: scroller3 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: bluetoothColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: bluetoothColumn

                    width: parent.width
                    spacing: 14

                    Notice {}

                    Card {

                        ToggleRow {
                            width: parent.width

                            rowLabel: "Bluetooth"

                            rowSub: connectionsPage.bluetoothState === "absent"
                                    ? "No Bluetooth adapter found"
                                    : connectionsPage.bluetoothEnabled
                                      ? "Enabled" : "Disabled"

                            on_: connectionsPage.bluetoothEnabled
                            enabled: connectionsPage.bluetoothState !== "absent"
                            opacity: enabled ? 1 : 0.5

                            isFirst: true

                            onToggled: function(value) {
                                connectionsPage.setBluetooth(value)
                            }
                        }
                    }

                    ListHeader {
                        visible: connectionsPage.bluetoothEnabled
                        label: "Devices"
                        spinning: connectionsPage.bluetoothScanning
                        onRefresh: connectionsPage.scanBluetooth()
                    }

                    Card {
                        visible: connectionsPage.bluetoothEnabled

                        Label {
                            visible: connectionsPage.bluetoothList.length === 0
                            width: parent.width
                            padding: 16
                            text: connectionsPage.bluetoothScanning ? "Scanning…" : "No devices found"
                            color: connectionsPage.pageMuted
                            font.pixelSize: 14
                        }

                        Repeater {
                            model: bluetoothModel

                            DeviceRow {
                                required property var model
                                required property int index

                                isFirst: index === 0
                                isLast: index === connectionsPage.bluetoothList.length - 1

                                title: model.name
                                icon: "bluetooth"
                                active: model.connected

                                subtitle: model.connected ? "Connected"
                                          : connectionsPage.pendingMac === model.mac
                                            ? "Connecting…"
                                          : model.paired ? "Paired"
                                          : "Tap to pair"

                                actionLabel: model.connected ? "Disconnect"
                                             : model.paired ? "Forget" : ""

                                onClicked: {
                                    if (!model.connected)
                                        connectionsPage.connectBluetooth(model.mac, model.paired)
                                }

                                onActionClicked: {
                                    if (model.connected)
                                        connectionsPage.report(SysInfo.bluetoothDisconnect(model.mac))
                                    else
                                        connectionsPage.report(SysInfo.bluetoothRemove(model.mac))
                                }
                            }
                        }
                    }
                }
            }

            // ============================================================
            // VPN
            // ============================================================

            Flickable {
                id: scroller4
                SmoothScroll { target: scroller4 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: vpnColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: vpnColumn

                    width: parent.width
                    spacing: 14

                    Card {

                        ToggleRow {
                            width: parent.width

                            rowLabel: "VPN"

                            rowSub: connectionsPage.vpnConnected
                                     ? "Connected"
                                     : "Not connected"

                            on_: connectionsPage.vpnConnected

                            isFirst: true

                            onToggled: function(value) {
                                connectionsPage.vpnConnected = value
                            }
                        }
                    }

                    Card {

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Add VPN"
                            isFirst: true
                            rowValue: ""
                            rowIcon: ""

                            tappable: true
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "VPN preferences"
                            isLast: true
                            rowValue: ""
                            rowIcon: "settings"

                            tappable: true
                        }
                    }
                }
            }

            // ============================================================
            // PRIVATE DNS
            // ============================================================

            Flickable {
                id: scroller5
                SmoothScroll { target: scroller5 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: privateDnsColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: privateDnsColumn

                    width: parent.width
                    spacing: 14

                    Card {

                        ToggleRow {
                            width: parent.width

                            rowLabel: "Private DNS"

                            rowSub: connectionsPage.privateDnsEnabled
                                     ? "Enabled"
                                     : "Automatic"

                            on_: connectionsPage.privateDnsEnabled

                            isFirst: true

                            onToggled: function(value) {
                                connectionsPage.privateDnsEnabled = value
                            }
                        }
                    }

                    Card {

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Private DNS mode"

                            isFirst: true

                            rowValue: connectionsPage.privateDnsEnabled
                                      ? "Provider"
                                      : "Automatic"

                            rowIcon: "settings"

                            tappable: true
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "DNS provider"

                            isLast: true

                            rowValue: ""
                            rowIcon: ""

                            tappable: true
                        }
                    }
                }
            }

            // ============================================================
            // PRINTING
            // ============================================================

            Flickable {
                id: scroller6
                SmoothScroll { target: scroller6 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: printingColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: printingColumn

                    width: parent.width
                    spacing: 14

                    Card {

                        ToggleRow {
                            width: parent.width

                            rowLabel: "Printing"

                            rowSub: connectionsPage.printingEnabled
                                     ? "Enabled"
                                     : "Disabled"

                            on_: connectionsPage.printingEnabled

                            isFirst: true

                            onToggled: function(value) {
                                connectionsPage.printingEnabled = value
                            }
                        }
                    }

                    Card {

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Default printer"

                            isFirst: true

                            rowValue: "None"

                            rowIcon: "hard-drive"

                            tappable: true
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Add printer"

                            isLast: true

                            rowValue: ""
                            rowIcon: ""

                            tappable: true
                        }
                    }
                }
            }

            // ============================================================
            // AIRPLANE MODE
            // ============================================================

            Flickable {
                id: scroller7
                SmoothScroll { target: scroller7 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: airplaneColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: airplaneColumn

                    width: parent.width
                    spacing: 14

                    Notice {}

                    Card {

                        ToggleRow {
                            width: parent.width

                            rowLabel: "Airplane Mode"

                            rowSub: connectionsPage.airplaneMode
                                     ? "On"
                                     : "Off"

                            on_: connectionsPage.airplaneMode

                            isFirst: true

                            onToggled: function(value) {
                                connectionsPage.setAirplane(value)
                            }
                        }
                    }

                    Card {

                        Label {
                            width: parent.width
                            padding: 18

                            text: "Airplane Mode turns off Wi-Fi, Bluetooth and mobile data. You can turn Wi-Fi or Bluetooth back on while it is active."

                            wrapMode: Text.WordWrap

                            color: connectionsPage.pageMuted

                            font.pixelSize: 14
                        }
                    }
                }
            }

            // ============================================================
            // ETHERNET
            // ============================================================

            Flickable {
                id: scroller8
                SmoothScroll { target: scroller8 }

                bottomMargin: Window.window ? Window.window.navInset : 0
                contentWidth: width
                contentHeight: ethernetColumn.implicitHeight

                clip: true

                ScrollBar.vertical: ScrollBar {}

                ColumnLayout {
                    id: ethernetColumn

                    width: parent.width
                    spacing: 14

                    Notice {}

                    Card {

                        ToggleRow {
                            width: parent.width

                            rowLabel: "Ethernet"

                            rowSub: !connectionsPage.ethernet.present
                                    ? "No Ethernet port found"
                                    : !connectionsPage.ethernet.managed
                                      ? "NetworkManager is not running"
                                    : connectionsPage.ethernet.connected
                                      ? "Connected" : "Not connected"

                            on_: connectionsPage.ethernet.connected
                            enabled: connectionsPage.ethernet.present
                                     && connectionsPage.ethernet.managed
                            opacity: enabled ? 1 : 0.5

                            isFirst: true

                            onToggled: function(value) {
                                connectionsPage.setEthernet(value)
                            }
                        }
                    }

                    Card {
                        visible: connectionsPage.ethernet.connected

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Network"
                            isFirst: true
                            rowValue: connectionsPage.ethernet.connection
                            visible: connectionsPage.ethernet.connection !== ""
                            height: visible ? 52 : 0
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "IP address"
                            rowValue: connectionsPage.ethernet.ip
                            visible: connectionsPage.ethernet.ip !== ""
                            height: visible ? 52 : 0
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Link speed"
                            rowValue: connectionsPage.ethernet.speed > 0
                                      ? connectionsPage.ethernet.speed + " Mbps" : ""
                            visible: connectionsPage.ethernet.speed > 0
                            height: visible ? 52 : 0
                        }

                        SettingsRow {
                            width: parent.width

                            rowLabel: "Port"
                            isLast: true
                            rowValue: connectionsPage.ethernet.device
                            height: 52
                        }
                    }
                }
            }
        }
    }
}

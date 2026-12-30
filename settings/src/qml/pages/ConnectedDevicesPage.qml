import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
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

    property var snapshot: ({ devices: [], prompts: [], transfers: [], settings: {}, errors: [] })
    property bool snapshotReady: false
    property bool loading: true
    property string errorText: ""
    property string notice: ""
    property bool noticeIsError: false
    property bool opening: false
    property string pairingKey: ""

    readonly property var devices: snapshot && snapshot.devices ? snapshot.devices : []
    readonly property var prompts: snapshot && snapshot.prompts ? snapshot.prompts : []
    readonly property var transfers: snapshot && snapshot.transfers ? snapshot.transfers : []
    readonly property var activeTransfers: transfers.filter(function(t) {
        return t && (t.state === "waiting" || t.state === "active")
    })
    readonly property var mine: devices.filter(function(d) {
        return d && (d.paired === true || d.mine === true)
    })
    readonly property var nearby: devices.filter(function(d) {
        return d && !(d.paired === true || d.mine === true)
    })

    function extractError(result) {
        var text = String(result || "")
        return text.indexOf("error:") === 0 ? text.substring(6).trim() : text
    }

    function setNotice(message, isError) {
        notice = String(message || "")
        noticeIsError = !!isError
        if (notice !== "")
            noticeTimer.restart()
    }

    function refresh() {
        var raw = SysInfo.connectedDevicesSnapshot()
        var parsed
        try {
            parsed = JSON.parse(raw)
        } catch (e) {
            errorText = "Invalid response from Althyn Interconnectivity"
            loading = false
            return
        }
        if (parsed && parsed.starting) {
            if (!snapshotReady)
                loading = true
            return
        }
        if (parsed && parsed.error) {
            errorText = String(parsed.error)
            loading = false
            snapshotReady = false
            return
        }
        errorText = ""
        snapshot = parsed
        loading = false
        snapshotReady = true
        if (pairingKey !== "") {
            var current = parsed.devices || []
            for (var i = 0; i < current.length; i++) {
                if (current[i].key === pairingKey && current[i].paired) {
                    pairingKey = ""
                    break
                }
            }
        }
    }

    function openApp() {
        opening = true
        var result = SysInfo.openInterconnectivity()
        if (result !== "ok") {
            opening = false
            setNotice(extractError(result), true)
            return
        }
        setNotice("Opening Althyn Interconnectivity…", false)
        openingTimer.restart()
        refreshTimer.restart()
    }

    function pairDevice(key) {
        var result = SysInfo.connectedDevicesPair(String(key))
        if (result !== "ok") {
            setNotice(extractError(result), true)
            return
        }
        pairingKey = String(key)
        pairingTimer.restart()
        refresh()
    }

    function answerPrompt(id, yes) {
        var result = SysInfo.connectedDevicesAnswer(id, yes)
        if (result !== "ok") {
            setNotice(extractError(result), true)
            return
        }
        refresh()
    }

    function cancelTransfer(id) {
        var result = SysInfo.connectedDevicesCancel(id)
        if (result !== "ok") {
            setNotice(extractError(result), true)
            return
        }
        refresh()
    }

    function kindLabel(kind) {
        switch (String(kind || "")) {
        case "phone": return "Phone"
        case "tablet": return "Tablet"
        case "laptop": return "Laptop"
        case "desktop": return "Desktop"
        case "tv": return "TV"
        default: return "Device"
        }
    }

    function iconForKind(kind) {
        switch (String(kind || "")) {
        case "phone":
        case "tablet":
            return "app-window"
        case "laptop":
        case "desktop":
            return "computer"
        case "tv":
            return "monitor"
        default:
            return "unknown"
        }
    }

    function deviceSubtitle(device, own) {
        if (!device)
            return ""
        if (!device.online)
            return own ? "Offline · paired" : "Offline"
        var parts = []
        if (own)
            parts.push(device.mine ? "Yours" : "Paired")
        else
            parts.push(kindLabel(device.kind))
        if (device.transport)
            parts.push(String(device.transport))
        if (device.best)
            parts.push(String(device.best))
        else if (device.why)
            parts.push(String(device.why))
        return parts.join(" · ")
    }

    function appSubtitle() {
        var settings = snapshot && snapshot.settings ? snapshot.settings : ({})
        if (snapshotReady && settings.name) {
            var visibility = settings.visibility === "paired"
                    ? "visible to paired devices"
                    : settings.visibility === "hidden"
                      ? "hidden"
                      : "visible to nearby devices"
            return "This device is “" + settings.name + "” · " + visibility
        }
        return "Nearby devices, file sharing and casting on VamoraOS."
    }

    function formatBytes(bytes) {
        var n = Number(bytes || 0)
        var units = ["B", "KB", "MB", "GB", "TB"]
        var index = 0
        while (n >= 1000 && index < units.length - 1) {
            n /= 1000
            index++
        }
        return (index > 0 ? n.toFixed(1) : String(Math.round(n))) + " " + units[index]
    }

    function transferFraction(transfer) {
        if (!transfer || !(transfer.bytes > 0))
            return 0
        return Math.min(1, Math.max(0, Number(transfer.done || 0) / Number(transfer.bytes)))
    }

    function transferState(transfer) {
        if (!transfer)
            return ""
        if (transfer.state === "waiting")
            return transfer.incoming ? "Waiting for your approval" : "Waiting for the other device"
        if (transfer.state === "active") {
            var percent = transfer.bytes > 0
                    ? " " + Math.round(transferFraction(transfer) * 100) + "%"
                    : ""
            return (transfer.incoming ? "Receiving" : "Sending") + percent
        }
        return String(transfer.state || "")
    }

    function promptTitle(prompt) {
        if (!prompt)
            return ""
        if (prompt.type === "pair")
            return "Pair with " + (prompt.from || "nearby device")
        return String(prompt.from || "Nearby device")
    }

    function promptDescription(prompt) {
        if (!prompt)
            return ""
        if (prompt.type === "pair")
            return "Check that both devices show this code, then confirm."
        if (prompt.type === "cast")
            return "Wants to show its screen on this device."
        if (prompt.type === "receive") {
            var count = Number(prompt.count || 0)
            var filesLabel = count === 1 ? "1 file" : count + " files"
            var size = prompt.bytes > 0 ? " · " + formatBytes(prompt.bytes) : ""
            var via = prompt.protocolLabel ? " via " + prompt.protocolLabel : ""
            var first = ""
            if (prompt.files && prompt.files.length > 0) {
                first = " — " + prompt.files[0]
                if (prompt.files.length > 1)
                    first += " +" + (prompt.files.length - 1)
            }
            return "Wants to send " + filesLabel + size + via + first
        }
        return ""
    }

    function promptIcon(prompt) {
        if (!prompt)
            return "info"
        if (prompt.type === "pair")
            return "pin"
        if (prompt.type === "cast")
            return "Cast"
        return "download"
    }

    Timer {
        id: refreshTimer
        interval: 700
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: page.refresh()
    }

    Timer {
        id: noticeTimer
        interval: 5000
        onTriggered: page.notice = ""
    }

    Timer {
        id: openingTimer
        interval: 2600
        onTriggered: page.opening = false
    }

    Timer {
        id: pairingTimer
        interval: 60000
        onTriggered: page.pairingKey = ""
    }

    Component.onCompleted: {
        page.refresh()
        var result = SysInfo.connectedDevicesSetSearching(true)
        if (result !== "ok")
            page.setNotice(page.extractError(result), true)
    }

    Component.onDestruction: SysInfo.releaseInterconnectivity()

    component Glyph: Item {
        id: glyph
        property string name: ""
        property int glyphSize: 18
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

    component GlyphBox: Rectangle {
        id: box
        property string name: ""
        property color tint: page.pageText
        implicitWidth: 36
        implicitHeight: 36
        radius: 10
        color: page.dark ? "#27272a" : "#eef0f3"
        Glyph {
            anchors.centerIn: parent
            name: box.name
            glyphSize: 18
            tint: box.tint
        }
    }

    component PillButton: Rectangle {
        id: button
        property string label: ""
        property bool primary: false
        property bool destructive: false
        property bool compact: false
        signal clicked()

        readonly property bool hovered: buttonMouse.containsMouse
        implicitWidth: buttonText.implicitWidth + (compact ? 24 : 32)
        implicitHeight: compact ? 30 : 36
        radius: height / 2
        opacity: enabled ? 1 : 0.55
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
            id: buttonText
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

    component DeviceRow: Rectangle {
        id: row
        property var device: ({})
        property bool isFirst: false
        property bool isLast: false
        readonly property bool online: !!device && device.online === true
        readonly property bool own: !!device && (device.paired === true || device.mine === true)
        readonly property bool canPair: !!device && device.pairable === true && device.paired !== true && online
        readonly property bool pairing: !!device && page.pairingKey === device.key
        signal pairRequested()

        width: parent ? parent.width : 0
        implicitHeight: 64
        height: 64
        color: "transparent"
        topLeftRadius: isFirst ? 14 : 0
        topRightRadius: isFirst ? 14 : 0
        bottomLeftRadius: isLast ? 14 : 0
        bottomRightRadius: isLast ? 14 : 0

        Rectangle {
            visible: !row.isFirst
            anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
            height: 1
            color: page.pageBorder
        }

        RowLayout {
            anchors { fill: parent; leftMargin: 16; rightMargin: 14 }
            spacing: 12

            GlyphBox {
                name: page.iconForKind(row.device ? row.device.kind : "unknown")
                tint: row.online ? page.pageText : page.pageMuted
                opacity: row.online ? 1 : 0.65
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Text {
                    Layout.fillWidth: true
                    text: row.device ? String(row.device.name || "Unnamed device") : ""
                    color: row.online ? page.pageText : page.pageMuted
                    font.pixelSize: 14
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 5

                    Rectangle {
                        visible: row.own
                        width: 7
                        height: 7
                        radius: 4
                        color: row.online ? "#22c55e" : page.pageMuted
                        opacity: row.online ? 1 : 0.7
                    }

                    Text {
                        Layout.fillWidth: true
                        text: page.deviceSubtitle(row.device, row.own)
                        color: page.pageMuted
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }
                }
            }

            PillButton {
                visible: row.canPair
                compact: true
                label: row.pairing ? "Pairing…" : "Pair"
                enabled: !row.pairing
                onClicked: row.pairRequested()
            }
        }
    }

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
                text: "Connected Devices"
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
                text: "Nearby devices and sharing, powered by Althyn Interconnectivity."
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

                // ── App card ─────────────────────────────────────────────
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: appRow.implicitHeight + 28
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1

                    GridLayout {
                        id: appRow
                        x: 16
                        y: 14
                        width: parent.width - 32
                        columns: page.isMobile ? 2 : 3
                        spacing: 12

                        Rectangle {
                            Layout.row: 0
                            Layout.column: 0
                            Layout.preferredWidth: 44
                            Layout.preferredHeight: 44
                            radius: 12
                            color: page.accentTint

                            Glyph {
                                anchors.centerIn: parent
                                name: "usb"
                                glyphSize: 21
                                tint: page.accentColor
                            }
                        }

                        ColumnLayout {
                            Layout.row: 0
                            Layout.column: 1
                            Layout.fillWidth: true
                            spacing: 2

                            Text {
                                Layout.fillWidth: true
                                text: "Althyn Interconnectivity"
                                color: page.pageText
                                font.pixelSize: 14
                                font.weight: Font.Medium
                                elide: Text.ElideRight
                            }

                            Text {
                                Layout.fillWidth: true
                                text: page.appSubtitle()
                                color: page.pageMuted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }

                        PillButton {
                            Layout.row: page.isMobile ? 1 : 0
                            Layout.column: page.isMobile ? 1 : 2
                            Layout.alignment: Qt.AlignLeft | Qt.AlignVCenter
                            label: page.opening ? "Opening…" : "Open app"
                            primary: true
                            enabled: !page.opening
                            onClicked: page.openApp()
                        }
                    }
                }

                // ── Transient notice ─────────────────────────────────────
                Rectangle {
                    visible: page.notice !== ""
                    Layout.fillWidth: true
                    implicitHeight: noticeRow.implicitHeight + 24
                    radius: 12
                    color: page.noticeIsError
                           ? (page.dark ? "#2a1515" : "#fef2f2")
                           : page.pageCard
                    border.color: page.noticeIsError
                                  ? (page.dark ? "#7f1d1d" : "#fecaca")
                                  : page.pageBorder
                    border.width: 1

                    RowLayout {
                        id: noticeRow
                        x: 14
                        y: 12
                        width: parent.width - 28
                        spacing: 8

                        Glyph {
                            name: page.noticeIsError ? "exclamation" : "info"
                            glyphSize: 16
                            tint: page.noticeIsError
                                  ? (page.dark ? "#fca5a5" : "#b91c1c")
                                  : page.pageMuted
                        }

                        Text {
                            Layout.fillWidth: true
                            text: page.notice
                            color: page.noticeIsError
                                   ? (page.dark ? "#fecaca" : "#991b1b")
                                   : page.pageText
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                // ── Backend error ────────────────────────────────────────
                Rectangle {
                    visible: page.errorText !== ""
                    Layout.fillWidth: true
                    implicitHeight: errorRow.implicitHeight + 32
                    radius: 14
                    color: page.pageCard
                    border.color: page.dark ? "#7f1d1d" : "#fecaca"
                    border.width: 1

                    RowLayout {
                        id: errorRow
                        x: 16
                        y: 16
                        width: parent.width - 32
                        spacing: 12

                        GlyphBox {
                            name: "exclamation"
                            tint: page.dark ? "#fca5a5" : "#b91c1c"
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            Text {
                                Layout.fillWidth: true
                                text: "Althyn Interconnectivity is unavailable"
                                color: page.pageText
                                font.pixelSize: 14
                                font.weight: Font.Medium
                            }

                            Text {
                                Layout.fillWidth: true
                                text: page.errorText
                                color: page.pageMuted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }

                        PillButton {
                            label: "Retry"
                            onClicked: page.refresh()
                        }
                    }
                }

                // ── Loading ──────────────────────────────────────────────
                Rectangle {
                    visible: page.loading && !page.snapshotReady && page.errorText === ""
                    Layout.fillWidth: true
                    implicitHeight: loadingRow.implicitHeight + 32
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1

                    RowLayout {
                        id: loadingRow
                        x: 16
                        y: 16
                        width: parent.width - 32
                        spacing: 12

                        Rectangle {
                            width: 36
                            height: 36
                            radius: 10
                            color: page.accentTint

                            Rectangle {
                                id: loadingDot
                                anchors.centerIn: parent
                                width: 8
                                height: 8
                                radius: 4
                                color: page.accentColor
                                SequentialAnimation on opacity {
                                    running: parent.visible
                                    loops: Animation.Infinite
                                    NumberAnimation { from: 0.35; to: 1; duration: 650; easing.type: Easing.InOutSine }
                                    NumberAnimation { from: 1; to: 0.35; duration: 650; easing.type: Easing.InOutSine }
                                }
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            Text {
                                Layout.fillWidth: true
                                text: "Starting Althyn Interconnectivity…"
                                color: page.pageText
                                font.pixelSize: 14
                                font.weight: Font.Medium
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Connecting to the local sharing service."
                                color: page.pageMuted
                                font.pixelSize: 12
                            }
                        }
                    }
                }

                // ── Prompts ──────────────────────────────────────────────
                SectionHeader {
                    visible: page.snapshotReady && page.prompts.length > 0
                    label: "Needs your attention"
                }

                Repeater {
                    model: page.snapshotReady ? page.prompts : []

                    delegate: Rectangle {
                        required property var modelData
                        readonly property var prompt: modelData

                        Layout.fillWidth: true
                        implicitHeight: promptColumn.implicitHeight + 32
                        radius: 14
                        color: page.pageCard
                        border.color: page.dark ? "#3f3f46" : "#d4d4d8"
                        border.width: 1
                        clip: true

                        ColumnLayout {
                            id: promptColumn
                            x: 16
                            y: 16
                            width: parent.width - 32
                            spacing: 6

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                GlyphBox {
                                    name: page.promptIcon(prompt)
                                    tint: page.accentColor
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        Layout.fillWidth: true
                                        text: page.promptTitle(prompt)
                                        color: page.pageText
                                        font.pixelSize: 14
                                        font.weight: Font.Medium
                                        elide: Text.ElideRight
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: page.promptDescription(prompt)
                                        color: page.pageMuted
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }
                            }

                            Text {
                                visible: prompt.type === "pair"
                                Layout.fillWidth: true
                                Layout.topMargin: 4
                                text: prompt.type === "pair" ? String(prompt.code || "") : ""
                                color: page.pageText
                                font.pixelSize: 30
                                font.weight: Font.Bold
                                font.letterSpacing: 5
                                horizontalAlignment: Text.AlignHCenter
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                Layout.topMargin: 10
                                spacing: 8

                                Item { Layout.fillWidth: true }

                                PillButton {
                                    compact: true
                                    label: prompt.type === "pair" ? "Cancel" : "Decline"
                                    onClicked: page.answerPrompt(prompt.id, false)
                                }

                                PillButton {
                                    compact: true
                                    primary: true
                                    label: prompt.type === "pair" ? "Codes match" : "Accept"
                                    onClicked: page.answerPrompt(prompt.id, true)
                                }
                            }
                        }
                    }
                }

                // ── Active transfers ─────────────────────────────────────
                SectionHeader {
                    visible: page.snapshotReady && page.activeTransfers.length > 0
                    label: "Transfers"
                }

                Rectangle {
                    visible: page.snapshotReady && page.activeTransfers.length > 0
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: transferColumn.implicitHeight

                    Column {
                        id: transferColumn
                        anchors { left: parent.left; right: parent.right }

                        Repeater {
                            model: page.activeTransfers

                            delegate: Rectangle {
                                id: transferRow
                                required property var modelData
                                required property int index
                                readonly property var transfer: modelData

                                width: parent ? parent.width : 0
                                implicitHeight: 78
                                height: 78
                                color: "transparent"

                                Rectangle {
                                    visible: transferRow.index > 0
                                    anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
                                    height: 1
                                    color: page.pageBorder
                                }

                                RowLayout {
                                    anchors { fill: parent; leftMargin: 16; rightMargin: 14; topMargin: 10; bottomMargin: 10 }
                                    spacing: 12

                                    GlyphBox {
                                        name: transferRow.transfer.incoming ? "download" : "folder"
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 5

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 8

                                            Text {
                                                Layout.fillWidth: true
                                                text: String(transferRow.transfer.title || "File")
                                                color: page.pageText
                                                font.pixelSize: 13
                                                font.weight: Font.Medium
                                                elide: Text.ElideRight
                                            }

                                            PillButton {
                                                compact: true
                                                label: "Cancel"
                                                onClicked: page.cancelTransfer(transferRow.transfer.id)
                                            }
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: page.transferState(transferRow.transfer)
                                                  + " · " + (transferRow.transfer.incoming ? "From " : "To ")
                                                  + String(transferRow.transfer.device || "")
                                                  + (transferRow.transfer.protocolLabel
                                                     ? " · " + transferRow.transfer.protocolLabel : "")
                                            color: page.pageMuted
                                            font.pixelSize: 11
                                            elide: Text.ElideRight
                                        }

                                        Rectangle {
                                            Layout.fillWidth: true
                                            height: 4
                                            radius: 2
                                            color: page.pageBorder

                                            Rectangle {
                                                height: parent.height
                                                radius: 2
                                                color: page.accentColor
                                                width: parent.width * page.transferFraction(transferRow.transfer)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // ── My devices ───────────────────────────────────────────
                SectionHeader {
                    visible: page.snapshotReady
                    label: "My devices"
                }

                Rectangle {
                    visible: page.snapshotReady
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: page.mine.length > 0 ? mineColumn.implicitHeight : 76

                    Column {
                        id: mineColumn
                        anchors { left: parent.left; right: parent.right }

                        Repeater {
                            model: page.mine

                            delegate: DeviceRow {
                                required property var modelData
                                required property int index
                                device: modelData
                                isFirst: index === 0
                                isLast: index === page.mine.length - 1
                                onPairRequested: page.pairDevice(modelData.key)
                            }
                        }
                    }

                    RowLayout {
                        visible: page.mine.length === 0
                        anchors.fill: parent
                        anchors.leftMargin: 16
                        anchors.rightMargin: 16
                        spacing: 12

                        GlyphBox {
                            name: "account"
                            tint: page.pageMuted
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            Text {
                                Layout.fillWidth: true
                                text: "No paired devices yet"
                                color: page.pageText
                                font.pixelSize: 13
                                font.weight: Font.Medium
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Pair a nearby device to keep it in your list."
                                color: page.pageMuted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }

                // ── Nearby ───────────────────────────────────────────────
                SectionHeader {
                    visible: page.snapshotReady
                    label: "Nearby devices"
                }

                Rectangle {
                    visible: page.snapshotReady
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: page.nearby.length > 0 ? nearbyColumn.implicitHeight : 84

                    Column {
                        id: nearbyColumn
                        anchors { left: parent.left; right: parent.right }

                        Repeater {
                            model: page.nearby

                            delegate: DeviceRow {
                                required property var modelData
                                required property int index
                                device: modelData
                                isFirst: index === 0
                                isLast: index === page.nearby.length - 1
                                onPairRequested: page.pairDevice(modelData.key)
                            }
                        }
                    }

                    RowLayout {
                        visible: page.nearby.length === 0
                        anchors.fill: parent
                        anchors.leftMargin: 16
                        anchors.rightMargin: 16
                        spacing: 12

                        GlyphBox {
                            name: "search"
                            tint: page.pageMuted
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            Text {
                                Layout.fillWidth: true
                                text: "Looking for devices…"
                                color: page.pageText
                                font.pixelSize: 13
                                font.weight: Font.Medium
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Keep both devices on the same Wi-Fi network or turn Bluetooth on."
                                color: page.pageMuted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }

                Text {
                    visible: page.snapshotReady
                    Layout.fillWidth: true
                    Layout.topMargin: 2
                    text: "Open Althyn Interconnectivity to send files, sync your clipboard or cast a screen."
                    color: page.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Item { height: page.isMobile ? 64 : 28 }
            }
        }
    }
}

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt5Compat.GraphicalEffects
import dev.vamoraos.SysInfo 1.0
import "../components"

Item {
    id: aboutPage
    anchors.fill: parent
    property string activeSection: "overview"
    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 28
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"

    // ── Banner colors, derived from the accent color ────────────────────────
    // The banner used to be a hardcoded sky-blue gradient with dark navy
    // text baked in for that specific blue. Now it tracks whatever accent
    // color is set, and the text flips between dark and light depending on
    // the accent's luminance so it stays readable on any color.
    readonly property color bannerAccent: settingsWindow ? settingsWindow.accentColor : "#2563eb"
    readonly property real bannerLuminance: 0.2126 * bannerAccent.r + 0.7152 * bannerAccent.g + 0.0722 * bannerAccent.b
    readonly property bool bannerIsLight: bannerLuminance > 0.55
    // Keep the accent's own hue/saturation instead of falling back to flat
    // black/white — a light sky-blue banner gets a deep blue-black ink, a
    // pale lilac banner gets a deep plum-black, a dark violet banner gets a
    // soft lavender-white, etc. Saturation is floored on the dark side (so
    // washed-out accents still read as tinted, not gray) and damped on the
    // light side (so the near-white text doesn't turn pastel).
    readonly property real bannerHue: bannerAccent.hslHue
    readonly property real bannerSat: bannerAccent.hslSaturation
    readonly property color bannerText: bannerIsLight
        ? Qt.hsla(bannerHue, Math.max(bannerSat, 0.35), 0.14, 1.0)
        : Qt.hsla(bannerHue, bannerSat * 0.45, 0.95, 1.0)
    readonly property color bannerTextMuted: bannerIsLight
        ? Qt.hsla(bannerHue, Math.max(bannerSat, 0.35), 0.14, 0.68)
        : Qt.hsla(bannerHue, bannerSat * 0.45, 0.95, 0.72)
    property var hardwareRows: []
    property string hardwareError: ""
    // Opt-in manufacturer/device intro banner (off by default). Settings-only
    // key with no GUI toggle: `vamorasys settings set appearance.osbanner 1`.
    readonly property bool osBannerEnabled: textOr(SysInfo.getSetting("appearance.osbanner"), "0") === "1"
    property bool bannerIntroDone: !osBannerEnabled
    // 0 = intro layout, 1 = resting VamoraOS banner. The animation is driven
    // only by this value flipping once (osbanner = 1); it is never triggered
    // by layout/window changes, so osbanner = 0 has no movement at all.
    property real bannerTransition: bannerIntroDone ? 1 : 0
    Behavior on bannerTransition {
        enabled: aboutPage.osBannerEnabled
        NumberAnimation { duration: 1000; easing.type: Easing.InOutCubic }
    }
    // With osbanner off, the banner content simply fades in once at startup.
    property bool bannerRevealed: false
    readonly property string deviceModel: textOr(SysInfo.device, "Unknown Device")
    readonly property string manufacturerKey: {
        var model = str(SysInfo.device).trim().toLowerCase()
        if (model.indexOf("dell") !== -1)
            return "dell"
        if (model.indexOf("redmi") !== -1 || model.indexOf("xiaomi") !== -1)
            return "redmi"
        if (model === "hp" || model.indexOf("hp ") === 0 || model.indexOf("hewlett") !== -1)
            return "hp"
        return ""
    }
    readonly property string manufacturerLogo: {
        if (manufacturerKey === "dell")
            return "../assets/manufacturers/dell.png"
        if (manufacturerKey === "redmi")
            return "../assets/manufacturers/redmi.svg"
        if (manufacturerKey === "hp")
            return "../assets/manufacturers/hp.svg"
        return ""
    }
    // Logo artwork has different proportions (HP is a square badge, while the
    // Dell and Redmi marks are wide wordmarks), so keep every mark a common
    // optical height and let the width follow the artwork.
    readonly property real manufacturerLogoWidth: manufacturerKey === "hp" ? 28
        : (manufacturerKey === "redmi" ? 112 : 92)
    readonly property real manufacturerLogoHeight: 28
    // The manufacturer mark already carries the brand name, so do not repeat
    // it in the headline ("Dell" logo + "Latitude 5550").
    readonly property string bannerDeviceModel: stripManufacturer(deviceModel, manufacturerKey)
    readonly property bool isVamoraDesktop: {
        var environment = str(SysInfo.environment).trim().toLowerCase()
        return environment === "vamora" || environment === "althyn"
    }
    readonly property var deviceChildRows: {
        var rows = [
            {
                label: "Hardware Info",
                value: "CPU, GPU, memory, storage",
                icon: "hard-drive",
                section: "hardware"
            },
            {
                label: "About Vamora",
                value: "VamoraOS system information",
                icon: "info",
                section: "about-vamora"
            }
        ]
        if (isVamoraDesktop) {
            rows.push({
                label: "About Althyn",
                value: "Vamora desktop environment",
                icon: "monitor",
                section: "about-althyn"
            })
        }
        return rows
    }
    readonly property string activeSectionTitle: {
        var titles = {
            "overview": "About Device",
            "hardware": "Hardware Info",
            "about-vamora": "About Vamora",
            "about-althyn": "About Althyn",
            "licenses": "Open source licenses"
        }
        return titles[activeSection] || "About Device"
    }

    // System identity comes from /etc/VamoraSys/vamora-release (or
    // /etc/VamoraSys/vamora-release.vmf on older builds), read at runtime
    // by the Rust bridge. There is no bundled/compiled-in fallback file.
    // str() guards every SysInfo read: if the running vamora-settings binary
    // is older than this QML (e.g. it hasn't been rebuilt yet after new
    // qproperty fields were added to SysInfo), the newer property names come
    // back as `undefined` instead of an empty QString, and calling .length
    // on undefined threw on every one of these rows. Coercing to "" first
    // makes a stale bridge degrade to "row just doesn't show up" instead of
    // crashing the whole page.
    function str(value) {
        return typeof value === "string" ? value : ""
    }

    function textOr(value, fallback) {
        var text = str(value).trim()
        return text.length > 0 ? text : fallback
    }

    function stripManufacturer(model, key) {
        var text = str(model).trim()
        var names = []
        if (key === "dell") names = ["dell"]
        else if (key === "hp") names = ["hewlett-packard", "hewlett packard", "hp"]
        else if (key === "redmi") names = ["xiaomi", "redmi"]
        var lower = text.toLowerCase()
        for (var i = 0; i < names.length; i++) {
            var name = names[i]
            if (lower === name)
                return text
            if (lower.indexOf(name + " ") === 0)
                return text.slice(name.length).trim()
        }
        return text
    }

    function refreshHardwareInfo() {
        hardwareError = ""
        try {
            var raw = SysInfo.getHardwareInfo()
            var parsed = JSON.parse(raw)
            hardwareRows = parsed.filter(function (row) {
                return row && str(row.label).length > 0 && str(row.value).length > 0
            })
        } catch (error) {
            hardwareRows = []
            hardwareError = "Hardware information is unavailable."
        }
    }

    function refreshHardwareUsage() {
        if (activeSection !== "hardware")
            return

        try {
            var updates = JSON.parse(SysInfo.getHardwareUsage())
            var nextRows = hardwareRows.slice()
            updates.forEach(function (update) {
                if (!update || str(update.value).length === 0)
                    return
                for (var i = 0; i < nextRows.length; i++) {
                    if (nextRows[i].label === update.label) {
                        nextRows[i] = { label: update.label, value: update.value }
                        break
                    }
                }
            })
            hardwareRows = nextRows
        } catch (error) {
            // Keep the last successful readings visible if a later refresh fails.
        }
    }

    function goBack() {
        activeSection = "overview"
    }

    onActiveSectionChanged: {
        if (activeSection === "hardware")
            refreshHardwareInfo()
    }

    Timer {
        interval: 2000
        repeat: true
        running: aboutPage.activeSection === "hardware"
        onTriggered: aboutPage.refreshHardwareUsage()
    }

    Timer {
        id: bannerIntroTimer
        interval: 2000
        repeat: false
        running: aboutPage.activeSection === "overview"
            && aboutPage.osBannerEnabled
            && !aboutPage.bannerIntroDone
        onTriggered: aboutPage.bannerIntroDone = true
    }

    Timer {
        id: bannerRevealTimer
        interval: 60
        repeat: false
        running: !aboutPage.osBannerEnabled && !aboutPage.bannerRevealed
        onTriggered: aboutPage.bannerRevealed = true
    }

    readonly property var infoRows: {
        // Keep the required rows visible even when a release file does not
        // provide one of the optional fields. Previously the final filter
        // removed those rows entirely, making the UI disagree with this
        // list and hiding OS/version metadata.
        var rows = [
            ["Device",           textOr(SysInfo.device, "Unknown Device")],
            ["OS",               textOr(SysInfo.pretty_name, textOr(SysInfo.name, "VamoraOS"))],
            ["VamoraSys Version", textOr(SysInfo.vamorasys_version, "Not reported")],
            ["VMF Version",      textOr(SysInfo.vmf_version, "Not reported")],
            ["Environment",      textOr(SysInfo.environment, "Unknown")],
            ["Codename",         textOr(SysInfo.codename, "Unknown")],
            ["Architecture",     textOr(SysInfo.arch, "Unknown")],
            ["Kernel",           textOr(SysInfo.kernel, "Unknown")],
        ]
        if (str(SysInfo.build_id).length > 0) rows.push(["Build ID", str(SysInfo.build_id)])
        if (str(SysInfo.channel).length > 0) rows.push(["Channel", str(SysInfo.channel)])
        return rows
    }

    readonly property var linkRows: {
        var links = []
        if (str(SysInfo.home_url).length > 0)   links.push({ label: "Website",       url: str(SysInfo.home_url) })
        if (str(SysInfo.docs_url).length > 0)   links.push({ label: "Documentation", url: str(SysInfo.docs_url) })
        if (str(SysInfo.bug_url).length > 0)    links.push({ label: "Report a Bug",  url: str(SysInfo.bug_url) })
        if (str(SysInfo.source_url).length > 0) links.push({ label: "Source Code",   url: str(SysInfo.source_url) })
        return links
    }

    // Open source licenses: opened from the row at the bottom of the overview.
    Item {
        anchors.fill: parent
        visible: aboutPage.activeSection === "licenses"
        ToolButton {
            id: licBack
            visible: !aboutPage.settingsWindow || !aboutPage.settingsWindow.isMobile
            x: 20; y: 12; z: 2
            text: "‹"
            font.pixelSize: 32
            implicitWidth: 42; implicitHeight: 42
            contentItem: Text { text: licBack.text; color: aboutPage.pageText; font: licBack.font; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
            background: Rectangle { color: licBack.hovered ? aboutPage.pageHover : "transparent"; radius: 10 }
            onClicked: aboutPage.goBack()
        }
        Loader {
            anchors { fill: parent; topMargin: licBack.visible ? 52 : 0 }
            active: aboutPage.activeSection === "licenses"
            source: "LicensesPage.qml"
        }
    }

    ScrollView {
        id: pageScroll
        visible: aboutPage.activeSection !== "licenses"

        // Kinetic/touch scrolling: rubber-band overshoot + tuned flick
        // feel so dragging with a finger (VamoraFold, touch panels) works
        // like a native scroller, not just mouse-wheel/scrollbar drag.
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

            Item { height: aboutPage.isMobile ? 8 : 28 }

            ColumnLayout {
                visible: aboutPage.activeSection === "overview"
                Layout.fillWidth: true
                Layout.leftMargin: aboutPage.pageMargin
                Layout.rightMargin: aboutPage.pageMargin
                spacing: 14

                // ── Banner ────────────────────────────────────────────────────
                // Optional (appearance.osbanner = 1): centered hero with the
                // manufacturer mark up top, the device name below it, and a
                // small VamoraOS lockup anchored to the bottom. After two
                // seconds the lockup glides to the centre and scales into the
                // resting VamoraOS banner, while the device identity fades
                // away. With appearance.osbanner = 0 (default) the card and
                // its background are always visible; only its inner content
                // starts invisible and fades in once when the app starts.
                Rectangle {
                    id: bannerCard
                    Layout.fillWidth: true
                    height: 260
                    radius: 24
                    clip: true

                    readonly property real finalWordmarkWidth: Math.min(360, Math.max(120, aboutPage.width - 80))
                    readonly property real introWordmarkWidth: Math.max(96, Math.min(150, finalWordmarkWidth * 0.46))
                    readonly property real wordmarkAspect: 700 / 3079
                    readonly property real finalWordmarkHeight: finalWordmarkWidth * wordmarkAspect
                    readonly property real introWordmarkHeight: introWordmarkWidth * wordmarkAspect
                    readonly property real finalWordmarkY: Math.round((height - finalWordmarkHeight - 30) / 2)
                    readonly property real introWordmarkY: height - 20 - 30 - introWordmarkHeight
                    readonly property real wordmarkWidth: introWordmarkWidth
                        + (finalWordmarkWidth - introWordmarkWidth) * aboutPage.bannerTransition
                    readonly property real wordmarkHeight: wordmarkWidth * wordmarkAspect
                    readonly property real wordmarkY: introWordmarkY
                        + (finalWordmarkY - introWordmarkY) * aboutPage.bannerTransition

                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: Qt.lighter(aboutPage.bannerAccent, 1.55) }
                        GradientStop { position: 0.5; color: aboutPage.bannerAccent }
                        GradientStop { position: 1.0; color: Qt.darker(aboutPage.bannerAccent, 1.35) }
                    }

                    // Soft ambient rings rather than heavy decorative blobs.
                    Rectangle {
                        width: 220; height: 220; radius: 110
                        color: Qt.rgba(1, 1, 1, 0.05)
                        border.color: Qt.rgba(1, 1, 1, 0.07)
                        border.width: 1
                        anchors { right: parent.right; rightMargin: -74; top: parent.top; topMargin: -96 }
                    }
                    Rectangle {
                        width: 168; height: 168; radius: 84
                        color: Qt.rgba(1, 1, 1, 0.03)
                        border.color: Qt.rgba(1, 1, 1, 0.06)
                        border.width: 1
                        anchors { left: parent.left; leftMargin: -68; bottom: parent.bottom; bottomMargin: -82 }
                    }

                    // Light sheen along the top edge for a little depth.
                    Rectangle {
                        anchors { left: parent.left; right: parent.right; top: parent.top }
                        height: 112
                        topLeftRadius: 24; topRightRadius: 24
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.16) }
                            GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0.0) }
                        }
                    }

                    // Gentle bottom vignette so the lockup sits on the card.
                    Rectangle {
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                        height: 88
                        bottomLeftRadius: 24; bottomRightRadius: 24
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0) }
                            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, aboutPage.bannerIsLight ? 0.03 : 0.14) }
                        }
                    }

                    // Card content: hidden at first and faded in once on startup
                    // only when osbanner is off. The gradient above stays put.
                    Item {
                        id: bannerContent
                        anchors.fill: parent
                        opacity: aboutPage.osBannerEnabled || aboutPage.bannerRevealed ? 1 : 0

                        Behavior on opacity {
                            enabled: !aboutPage.osBannerEnabled
                            NumberAnimation { duration: 550; easing.type: Easing.Linear }
                        }

                    // Manufacturer mark floating directly on the card.
                    Item {
                        id: bannerBrandMark
                        visible: aboutPage.osBannerEnabled && aboutPage.manufacturerLogo.length > 0
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: aboutPage.manufacturerLogoWidth
                        height: aboutPage.manufacturerLogoHeight
                        y: 26 - 12 * aboutPage.bannerTransition
                        opacity: aboutPage.osBannerEnabled ? 1 - aboutPage.bannerTransition : 0
                        scale: 1 - 0.06 * aboutPage.bannerTransition

                        Image {
                            id: bannerManufacturerLogo
                            anchors.fill: parent
                            source: aboutPage.manufacturerLogo
                            sourceSize.width: Math.round(width * 2)
                            sourceSize.height: Math.round(height * 2)
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            mipmap: true
                            visible: false
                        }

                        ColorOverlay {
                            anchors.fill: bannerManufacturerLogo
                            source: bannerManufacturerLogo
                            color: aboutPage.bannerText
                        }
                    }

                    // Device model (without the repeated manufacturer name).
                    Text {
                        id: bannerDeviceName
                        readonly property real introY: aboutPage.manufacturerLogo.length > 0 ? 88 : 102
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: introY + (86 - introY) * aboutPage.bannerTransition
                        width: Math.min(parent.width - 48, 640)
                        horizontalAlignment: Text.AlignHCenter
                        text: aboutPage.bannerDeviceModel
                        color: aboutPage.bannerText
                        opacity: aboutPage.osBannerEnabled ? 1 - aboutPage.bannerTransition : 0
                        elide: Text.ElideRight
                        font {
                            pixelSize: Math.max(24, Math.min(33, Math.round(bannerCard.width / 11.5)))
                            weight: Font.DemiBold
                            letterSpacing: -0.5
                        }
                    }

                    // VamoraOS lockup: starts small at the bottom, then grows
                    // and rises to the centre. The version caption rides along.
                    Item {
                        id: bannerWordmarkBox
                        width: bannerCard.wordmarkWidth
                        height: bannerCard.wordmarkHeight
                        x: (bannerCard.width - width) / 2
                        y: bannerCard.wordmarkY

                        Image {
                            id: bannerWordmark
                            anchors.fill: parent
                            source: "../assets/text-branding/vamoraostext.png"
                            fillMode: Image.PreserveAspectFit
                            smooth: true
                            visible: false
                        }

                        ColorOverlay {
                            anchors.fill: bannerWordmark
                            source: bannerWordmark
                            color: aboutPage.bannerText
                        }
                    }

                    Text {
                        id: bannerVersion
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: bannerWordmarkBox.y + bannerWordmarkBox.height + 10
                        text: SysInfo.version
                        color: aboutPage.bannerTextMuted
                        font {
                            pixelSize: 13 + 2 * aboutPage.bannerTransition
                            italic: true
                            letterSpacing: 0.3
                        }
                    }
                    }

                    // Hairline inner stroke keeps the card crisp on any accent.
                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: "transparent"
                        border.width: 1
                        border.color: Qt.rgba(aboutPage.bannerText.r, aboutPage.bannerText.g, aboutPage.bannerText.b, 0.16)
                    }
                }

                // ── Info table ────────────────────────────────────────────────
                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: aboutPage.pageCard
                    border.color: aboutPage.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: infoRows.length * 50

                    Column {
                        id: infoCol
                        anchors { left: parent.left; right: parent.right }
                        height: infoRows.length * 50

                        Repeater {
                            model: infoRows
                            delegate: Item {
                                required property var modelData
                                required property int index
                                width: infoCol.width
                                height: 50

                                Rectangle {
                                    visible: index > 0
                                    anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
                                     height: 1; color: aboutPage.pageBorder
                                }

                                RowLayout {
                                    anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                                    spacing: 8

                                    Text {
                                        text: modelData[0]
                                        color: aboutPage.pageMuted
                                        font { pixelSize: 13 }
                                        elide: Text.ElideRight
                                        Layout.preferredWidth: aboutPage.isMobile ? 108 : 120
                                    }
                                    Text {
                                        text: modelData[1]
                                        color: aboutPage.pageText
                                        font { pixelSize: 13 }
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                    }
                                }
                            }
                        }
                    }
                }

                // Top-level navigation entries on the main About Device page:
                // Hardware Info, About Vamora, and (when applicable) About Althyn,
                // all grouped together in one card.
                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: aboutPage.pageCard
                    border.color: aboutPage.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: aboutPage.deviceChildRows.length * 52

                    Column {
                        anchors { left: parent.left; right: parent.right }

                        Repeater {
                            model: aboutPage.deviceChildRows
                            delegate: SettingsRow {
                                required property var modelData
                                required property int index
                                width: parent.width
                                rowLabel: aboutPage.str(modelData.label)
                                rowValue: aboutPage.str(modelData.value)
                                rowIcon: aboutPage.str(modelData.icon)
                                tappable: true
                                isFirst: index === 0
                                isLast: index === aboutPage.deviceChildRows.length - 1
                                onTapped: aboutPage.activeSection = modelData.section
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: aboutPage.pageCard
                    border.color: aboutPage.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: 52
                    SettingsRow {
                        width: parent.width
                        rowLabel: "Open source licenses"
                        rowValue: "Software VamoraOS is built on"
                        rowIcon: "code"
                        tappable: true
                        isFirst: true
                        isLast: true
                        onTapped: aboutPage.activeSection = "licenses"
                    }
                }

                Item { height: aboutPage.isMobile ? 64 : 28 }
            }

            // The app-level mobile header supplies its own back+title row.
            // On desktop, keep the subpage's back affordance inside this
            // page instead.
            RowLayout {
                visible: aboutPage.activeSection !== "overview" && !aboutPage.isMobile
                Layout.fillWidth: true
                Layout.leftMargin: aboutPage.pageMargin
                Layout.rightMargin: aboutPage.pageMargin
                height: 48
                spacing: 12

                ToolButton {
                    id: aboutBackButton
                    text: "‹"
                    font.pixelSize: 32
                    font.bold: false
                    implicitWidth: 42
                    implicitHeight: 42

                    contentItem: Text {
                        text: aboutBackButton.text
                        color: aboutPage.pageText
                        font: aboutBackButton.font
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    background: Rectangle {
                        color: aboutBackButton.hovered ? aboutPage.pageHover : "transparent"
                        radius: 10
                    }

                    onClicked: aboutPage.goBack()
                }

                Text {
                    text: aboutPage.activeSectionTitle
                    color: aboutPage.pageText
                    font.pixelSize: 26
                    font.bold: true
                    Layout.fillWidth: true
                }
            }

            ColumnLayout {
                visible: aboutPage.activeSection === "hardware"
                Layout.fillWidth: true
                Layout.leftMargin: aboutPage.pageMargin
                Layout.rightMargin: aboutPage.pageMargin
                spacing: 14

                Text {
                    text: "Hardware"
                    color: aboutPage.pageText
                    font { pixelSize: 18; weight: Font.DemiBold }
                    Layout.fillWidth: true
                    visible: !aboutPage.isMobile
                }

                Text {
                    text: "Live information collected from this device."
                    color: aboutPage.pageMuted
                    font.pixelSize: 12
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                }

                Rectangle {
                    visible: aboutPage.hardwareRows.length > 0
                    Layout.fillWidth: true
                    radius: 14
                    color: aboutPage.pageCard
                    border.color: aboutPage.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: aboutPage.hardwareRows.length * 52

                    Column {
                        anchors { left: parent.left; right: parent.right }
                        Repeater {
                            model: aboutPage.hardwareRows
                            delegate: SettingsRow {
                                required property var modelData
                                required property int index
                                width: parent.width
                                rowLabel: aboutPage.str(modelData.label)
                                rowValue: aboutPage.str(modelData.value)
                                isFirst: index === 0
                                isLast: index === aboutPage.hardwareRows.length - 1
                            }
                        }
                    }
                }

                Rectangle {
                    visible: aboutPage.hardwareRows.length === 0
                    Layout.fillWidth: true
                    radius: 14
                    color: aboutPage.pageCard
                    border.color: aboutPage.pageBorder
                    border.width: 1
                    implicitHeight: emptyHardwareText.implicitHeight + 32

                    Text {
                        id: emptyHardwareText
                        anchors {
                            left: parent.left
                            right: parent.right
                            margins: 16
                        }
                        text: aboutPage.hardwareError.length > 0
                              ? aboutPage.hardwareError
                              : "No hardware information was detected."
                        color: aboutPage.pageMuted
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }
                }

                Item { height: aboutPage.isMobile ? 64 : 28 }
            }

            ColumnLayout {
                visible: aboutPage.activeSection === "about-vamora"
                Layout.fillWidth: true
                Layout.leftMargin: aboutPage.pageMargin
                Layout.rightMargin: aboutPage.pageMargin
                spacing: 14

                // ── Identity ──────────────────────────────────────────────────
                // A plain Column with anchored children centers reliably
                // regardless of the outer ColumnLayout's actual width, unlike
                // Layout.alignment on fillWidth items which can end up
                // stretched edge-to-edge instead of centered.
                Column {
                    Layout.fillWidth: true
                    Layout.topMargin: 8
                    Layout.bottomMargin: 4
                    spacing: 12

                    Image {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 88; height: 88
                        source: "../assets/Vamora.svg"
                        sourceSize: Qt.size(88, 88)
                        fillMode: Image.PreserveAspectFit
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Vamora"
                        color: aboutPage.pageText
                        font { pixelSize: 22; weight: Font.Bold }
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.min(440, parent.width)
                        horizontalAlignment: Text.AlignHCenter
                        text: "Vamora is an open project building a connected ecosystem of software \u2014 from operating systems and apps to AI-powered tools \u2014 designed to feel unique and work together across every device."
                        color: aboutPage.pageMuted
                        font.pixelSize: 13
                        lineHeight: 1.3
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Open, beautiful software for every screen \ud83c\udf1f"
                        color: aboutPage.pageMuted
                        font { pixelSize: 12; italic: true }
                    }
                }

                // ── Links ─────────────────────────────────────────────────────
                Rectangle {
                    Layout.fillWidth: true
                    radius: 14; color: aboutPage.pageCard
                    border.color: aboutPage.pageBorder
                    border.width: 1
                    clip: true
                    visible: linkRows.length > 0
                    implicitHeight: linkRows.length * 50

                    Column {
                        id: linksCol
                        anchors { left: parent.left; right: parent.right }
                        height: linkRows.length * 50

                        Repeater {
                            model: linkRows
                            delegate: Rectangle {
                                required property var modelData
                                required property int index
                                width: linksCol.width; height: 50
                                color: lhov ? aboutPage.pageHover : "transparent"
                                Behavior on color { ColorAnimation { duration: 100 } }
                                property bool lhov: false

                                Rectangle {
                                    visible: index > 0
                                    anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
                                     height: 1; color: aboutPage.pageBorder
                                }

                                RowLayout {
                                    anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                                    Text {
                                         text: modelData.label; color: aboutPage.pageText
                                        font.pixelSize: 13; Layout.fillWidth: true
                                    }
                                    Text { text: "↗"; color: "#3b82f6"; font.pixelSize: 14 }
                                }

                                MouseArea {
                                    anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                    onEntered: parent.lhov = true; onExited: parent.lhov = false
                                    onClicked: Qt.openUrlExternally(modelData.url)
                                }
                            }
                        }
                    }
                }

                Item { height: aboutPage.isMobile ? 64 : 28 }
            }

            ColumnLayout {
                visible: aboutPage.activeSection === "about-althyn"
                Layout.fillWidth: true
                Layout.leftMargin: aboutPage.pageMargin
                Layout.rightMargin: aboutPage.pageMargin
                spacing: 14

                // ── Identity ──────────────────────────────────────────────────
                Column {
                    Layout.fillWidth: true
                    Layout.topMargin: 8
                    Layout.bottomMargin: 4
                    spacing: 12

                    Image {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 88; height: 88
                        source: "../assets/Althyn.png"
                        sourceSize: Qt.size(176, 176)
                        fillMode: Image.PreserveAspectFit
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Althyn"
                        color: aboutPage.pageText
                        font { pixelSize: 22; weight: Font.Bold }
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.min(440, parent.width)
                        horizontalAlignment: Text.AlignHCenter
                        text: "Althyn is the desktop shell that powers VamoraOS \u2014 the statusbar, homescreen, dock, and system UI you use every day."
                        color: aboutPage.pageMuted
                        font.pixelSize: 13
                        lineHeight: 1.3
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Part of the Vamora ecosystem"
                        color: aboutPage.pageMuted
                        font { pixelSize: 12; italic: true }
                    }
                }

                // ── Links ─────────────────────────────────────────────────────
                Rectangle {
                    Layout.fillWidth: true
                    radius: 14; color: aboutPage.pageCard
                    border.color: aboutPage.pageBorder
                    border.width: 1
                    clip: true
                    visible: linkRows.length > 0
                    implicitHeight: linkRows.length * 50

                    Column {
                        id: althynLinksCol
                        anchors { left: parent.left; right: parent.right }
                        height: linkRows.length * 50

                        Repeater {
                            model: linkRows
                            delegate: Rectangle {
                                required property var modelData
                                required property int index
                                width: althynLinksCol.width; height: 50
                                color: alhov ? aboutPage.pageHover : "transparent"
                                Behavior on color { ColorAnimation { duration: 100 } }
                                property bool alhov: false

                                Rectangle {
                                    visible: index > 0
                                    anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
                                    height: 1; color: aboutPage.pageBorder
                                }

                                RowLayout {
                                    anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                                    Text {
                                        text: modelData.label; color: aboutPage.pageText
                                        font.pixelSize: 13; Layout.fillWidth: true
                                    }
                                    Text { text: "\u2197"; color: "#3b82f6"; font.pixelSize: 14 }
                                }

                                MouseArea {
                                    anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                    onEntered: parent.alhov = true; onExited: parent.alhov = false
                                    onClicked: Qt.openUrlExternally(modelData.url)
                                }
                            }
                        }
                    }
                }

                Item { height: aboutPage.isMobile ? 64 : 28 }
            }
        }
    }
}

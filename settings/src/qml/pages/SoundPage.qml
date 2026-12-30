import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt5Compat.GraphicalEffects
import dev.vamoraos.SysInfo 1.0
import "../components"

Item {
    id: soundPage

    anchors.fill: parent

    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 28
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"
    readonly property color accent:
        settingsWindow && settingsWindow.accentColor !== undefined
        ? settingsWindow.accentColor : "#7dd3fc"

    // ── state ───────────────────────────────────────────────────────────
    // Volume is the audio server's. Everything else lives in VamoraSys
    // (settings.db, table "sound") so other parts of the shell can read it.
    property bool audioAvailable: false
    property int volume: 0
    property bool muted: false
    readonly property bool hasVibrator: SysInfo.vibratorPresent()

    property string soundMode: "sound"
    property bool notificationSounds: true
    property bool touchSounds: false
    property bool touchVibration: true
    property int vibrationIntensity: 50

    property string notice: ""

    function setting(key, fallback) {
        var value = SysInfo.getSetting("sound." + key)
        return (value === "" || value.indexOf("error") === 0) ? fallback : value
    }

    function save(key, value) {
        var result = SysInfo.setSetting("sound." + key, String(value))
        notice = result.indexOf("error") === 0 ? result.substring(7) : ""
    }

    function loadSettings() {
        var mode = setting("mode", "sound")
        soundMode = (mode === "sound" || mode === "vibrate" || mode === "silent")
                    ? mode : "sound"
        notificationSounds = setting("notification_sounds", "true") === "true"
        touchSounds = setting("touch_sounds", "false") === "true"
        touchVibration = setting("touch_vibration", "true") === "true"
        var level = parseInt(setting("vibration_intensity", "50"))
        vibrationIntensity = isNaN(level) ? 50 : Math.max(1, Math.min(100, level))
    }

    function refreshAudio() {
        var info
        try {
            info = JSON.parse(SysInfo.audioInfo())
        } catch (e) {
            return
        }
        audioAvailable = info.available
        // Do not fight the user's finger while the slider is being dragged.
        if (!volumeSlider.pressed && !volumeApply.running) {
            volume = info.volume
        }
        muted = info.muted
    }

    function volumeIcon() {
        if (muted || volume === 0) return "volume/mute"
        if (volume < 34) return "volume/low"
        return "volume/high"
    }

    function pulse() {
        var result = SysInfo.vibrate(150, vibrationIntensity)
        notice = result.indexOf("error") === 0 ? result.substring(7) : ""
    }

    Component.onCompleted: {
        loadSettings()
        refreshAudio()
    }

    // The system volume can change under us (keyboard keys, status bar).
    Timer {
        interval: 2000
        running: true
        repeat: true
        onTriggered: soundPage.refreshAudio()
    }

    // Dragging sends a burst of values; apply the latest one at most every 80 ms.
    Timer {
        id: volumeApply
        interval: 80
        onTriggered: SysInfo.setVolume(soundPage.volume)
    }

    // Used by the mode tiles.
    component ModeTile: Rectangle {
        id: tile

        property string modeId: ""
        property string label: ""
        property string icon: ""
        property bool available: true
        readonly property bool selected: soundPage.soundMode === modeId

        signal chosen

        Layout.fillWidth: true
        Layout.preferredHeight: 84

        radius: 14
        color: selected ? soundPage.pageHover : soundPage.pageCard
        border.width: selected ? 2 : 1
        border.color: selected ? soundPage.pageText : soundPage.pageBorder
        opacity: available ? 1 : 0.4

        Behavior on color { ColorAnimation { duration: 120 } }

        Column {
            anchors.centerIn: parent
            spacing: 8

            Item {
                width: 24
                height: 24
                anchors.horizontalCenter: parent.horizontalCenter

                Image {
                    id: tileGlyph

                    anchors.fill: parent
                    source: "../assets/icons/" + tile.icon + ".svg"
                    sourceSize: Qt.size(48, 48)
                    visible: false
                }

                ColorOverlay {
                    anchors.fill: tileGlyph
                    source: tileGlyph
                    color: soundPage.pageText
                }
            }

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: tile.label
                color: soundPage.pageText
                font.pixelSize: 13
                font.weight: tile.selected ? Font.DemiBold : Font.Normal
            }
        }

        MouseArea {
            anchors.fill: parent
            enabled: tile.available
            cursorShape: Qt.PointingHandCursor
            onClicked: tile.chosen()
        }
    }

    ScrollView {
        id: pageScroll
        // Kinetic/touch scrolling, same as the other pages.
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

            Item { height: soundPage.isMobile ? 8 : 28 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: soundPage.pageMargin
                Layout.rightMargin: soundPage.pageMargin
                text: "Sound and vibration"
                color: soundPage.pageText
                font.pixelSize: 26
                font.bold: true
                visible: !soundPage.isMobile
            }

            Item { height: soundPage.isMobile ? 4 : 14 }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: soundPage.pageMargin
                Layout.rightMargin: soundPage.pageMargin
                spacing: 14

                Text {
                    Layout.fillWidth: true
                    visible: soundPage.notice !== ""
                    text: soundPage.notice
                    wrapMode: Text.WordWrap
                    color: "#ef4444"
                    font.pixelSize: 13
                }

                // ── Sound mode ──────────────────────────────────────────
                SectionHeader { label: "Sound mode" }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    ModeTile {
                        modeId: "sound"
                        label: "Sound"
                        icon: "volume/high"
                        onChosen: {
                            soundPage.soundMode = "sound"
                            soundPage.save("mode", "sound")
                        }
                    }

                    ModeTile {
                        modeId: "vibrate"
                        label: "Vibrate"
                        icon: "vibrate"
                        available: soundPage.hasVibrator
                        onChosen: {
                            soundPage.soundMode = "vibrate"
                            soundPage.save("mode", "vibrate")
                            soundPage.pulse()
                        }
                    }

                    ModeTile {
                        modeId: "silent"
                        label: "Silent"
                        icon: "volume/mute"
                        onChosen: {
                            soundPage.soundMode = "silent"
                            soundPage.save("mode", "silent")
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    Layout.leftMargin: 2
                    wrapMode: Text.WordWrap
                    color: soundPage.pageMuted
                    font.pixelSize: 12
                    text: soundPage.soundMode === "sound"
                          ? "Notifications play a sound."
                          : soundPage.soundMode === "vibrate"
                            ? "Notifications vibrate and stay quiet."
                            : "Notifications make no sound and do not vibrate."
                }

                // ── Volume ──────────────────────────────────────────────
                SectionHeader { label: "Volume" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: soundPage.pageCard
                    clip: true
                    implicitHeight: volumeGroup.implicitHeight

                    Column {
                        id: volumeGroup

                        anchors.left: parent.left
                        anchors.right: parent.right

                        Item {
                            width: parent.width
                            height: 72

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 16
                                anchors.rightMargin: 16
                                spacing: 14

                                Item {
                                    Layout.preferredWidth: 28
                                    Layout.preferredHeight: 28

                                    Image {
                                        id: volumeGlyph

                                        anchors.fill: parent
                                        source: "../assets/icons/" + soundPage.volumeIcon() + ".svg"
                                        sourceSize: Qt.size(56, 56)
                                        visible: false
                                    }

                                    ColorOverlay {
                                        anchors.fill: volumeGlyph
                                        source: volumeGlyph
                                        color: soundPage.pageText
                                    }

                                    // The icon doubles as the mute button.
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: soundPage.audioAvailable
                                        cursorShape: Qt.PointingHandCursor

                                        onClicked: {
                                            soundPage.muted = !soundPage.muted
                                            SysInfo.setMuted(soundPage.muted)
                                        }
                                    }
                                }

                                StyledSlider {
                                    id: volumeSlider

                                    Layout.fillWidth: true
                                    from: 0
                                    to: 100
                                    stepSize: 1
                                    enabled: soundPage.audioAvailable
                                    opacity: enabled ? 1 : 0.5
                                    Accessible.name: "Volume"

                                    // A plain `value:` binding is lost after the first drag.
                                    Binding on value {
                                        value: soundPage.volume
                                        when: !volumeSlider.pressed
                                    }

                                    onMoved: {
                                        soundPage.volume = Math.round(value)
                                        if (soundPage.muted && soundPage.volume > 0) {
                                            soundPage.muted = false
                                            SysInfo.setMuted(false)
                                        }
                                        volumeApply.restart()
                                    }
                                }

                                Text {
                                    Layout.preferredWidth: 40
                                    horizontalAlignment: Text.AlignRight
                                    text: soundPage.audioAvailable
                                          ? (soundPage.muted ? "Muted" : soundPage.volume + "%")
                                          : "—"
                                    color: soundPage.pageMuted
                                    font.pixelSize: 13
                                }
                            }
                        }

                        Text {
                            visible: !soundPage.audioAvailable
                            width: parent.width
                            leftPadding: 16
                            rightPadding: 16
                            bottomPadding: 14
                            wrapMode: Text.WordWrap
                            text: "No audio output found. Volume needs PipeWire or PulseAudio."
                            color: soundPage.pageMuted
                            font.pixelSize: 12
                        }
                    }
                }

                // ── Sounds ──────────────────────────────────────────────
                SectionHeader { label: "Sounds" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: soundPage.pageCard
                    clip: true
                    implicitHeight: soundsGroup.implicitHeight

                    Column {
                        id: soundsGroup

                        anchors.left: parent.left
                        anchors.right: parent.right

                        ToggleRow {
                            width: parent.width
                            isFirst: true
                            rowLabel: "Notification sounds"
                            rowSub: "Play a sound when a notification arrives"
                            on_: soundPage.notificationSounds

                            onToggled: function(value) {
                                soundPage.notificationSounds = value
                                soundPage.save("notification_sounds", value)
                            }
                        }

                        ToggleRow {
                            width: parent.width
                            rowLabel: "Touch sounds"
                            rowSub: "Play a sound when you tap the screen"
                            on_: soundPage.touchSounds

                            onToggled: function(value) {
                                soundPage.touchSounds = value
                                soundPage.save("touch_sounds", value)
                            }
                        }
                    }
                }

                // ── Vibration ───────────────────────────────────────────
                SectionHeader { label: "Vibration" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: soundPage.pageCard
                    clip: true
                    implicitHeight: vibrationGroup.implicitHeight

                    Column {
                        id: vibrationGroup

                        anchors.left: parent.left
                        anchors.right: parent.right

                        Text {
                            visible: !soundPage.hasVibrator
                            width: parent.width
                            padding: 16
                            wrapMode: Text.WordWrap
                            text: "This device has no vibration motor."
                            color: soundPage.pageMuted
                            font.pixelSize: 14
                        }

                        ToggleRow {
                            visible: soundPage.hasVibrator
                            width: parent.width
                            isFirst: true
                            rowLabel: "Touch vibration"
                            rowSub: "Vibrate briefly when you tap"
                            on_: soundPage.touchVibration

                            onToggled: function(value) {
                                soundPage.touchVibration = value
                                soundPage.save("touch_vibration", value)
                            }
                        }

                        Item {
                            visible: soundPage.hasVibrator
                            width: parent.width
                            height: visible ? 72 : 0

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.leftMargin: 16
                                anchors.top: parent.top
                                height: 1
                                color: soundPage.pageBorder
                            }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 16
                                anchors.rightMargin: 16
                                spacing: 14

                                Text {
                                    text: "Strength"
                                    color: soundPage.pageText
                                    font.pixelSize: 14
                                }

                                StyledSlider {
                                    id: strengthSlider

                                    Layout.fillWidth: true
                                    from: 1
                                    to: 100
                                    stepSize: 1
                                    Accessible.name: "Vibration strength"

                                    Binding on value {
                                        value: soundPage.vibrationIntensity
                                        when: !strengthSlider.pressed
                                    }

                                    onMoved: soundPage.vibrationIntensity = Math.round(value)

                                    // Save and feel it once the finger lifts.
                                    onPressedChanged: if (!pressed) {
                                        soundPage.save("vibration_intensity", soundPage.vibrationIntensity)
                                        soundPage.pulse()
                                    }
                                }

                                Text {
                                    Layout.preferredWidth: 40
                                    horizontalAlignment: Text.AlignRight
                                    text: soundPage.vibrationIntensity + "%"
                                    color: soundPage.pageMuted
                                    font.pixelSize: 13
                                }
                            }
                        }

                        SettingsRow {
                            visible: soundPage.hasVibrator
                            width: parent.width
                            isLast: true
                            rowLabel: "Test vibration"
                            rowIcon: "vibrate"
                            tappable: true

                            onTapped: soundPage.pulse()
                        }
                    }
                }

                Item { height: soundPage.isMobile ? 64 : 28 }
            }
        }
    }
}

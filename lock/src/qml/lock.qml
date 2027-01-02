import QtQuick
import QtQuick.Window
import Qt5Compat.GraphicalEffects
import org.kde.layershell 1.0 as LayerShell
import lib.vamora.althyn.lock

// Two pages: the clock (shortcuts and home bar at the bottom), and, after a swipe up,
// unlocking: face and fingerprint start scanning, the password always works.
Item {
    id: root
    property bool open: false
    property string password: ""
    // screens with the editor open: nothing may unlock while customizing
    property int editors: 0
    onEditorsChanged: auth.setHeld(editors > 0)
    property string error: ""
    property bool shift: false
    property bool symbols: false
    property color accent: auth.accent()
    readonly property string name: auth.user()
    // Accessibility preferences (accessibility.* in VamoraSys), refreshed
    // whenever the daemon reports a change.
    property bool reduceMotion: auth.reduceMotion()
    property bool highContrast: auth.highContrast()
    property real textScale: auth.textScale()
    function fs(base) { return Math.round(base * textScale) }
    // the style picked in the editor, and the `lockscreen.*` settings over it
    property var saved: {
        const start = { wall: 0, clock: "classic", font: "Vamora Clock Bodoni Moda", size: 1,
                        hour: "#ffffff", minute: "#ffffff", colon: "#ffffff", date: "#ffffff", effect: 0 }
        try { return Object.assign(start, JSON.parse(auth.loadLook())) } catch (e) { return start }
    }
    property var config: JSON.parse(auth.config())
    function refreshSettings() {
        root.config = JSON.parse(auth.config())
        root.reduceMotion = auth.reduceMotion()
        root.highContrast = auth.highContrast()
        root.textScale = auth.textScale()
        root.accent = auth.accent()
        root.desk = auth.desk()
    }
    // Safety net only: changes normally arrive through auth.settingsChanged.
    Timer {
        interval: 5000; running: true; repeat: true
        onTriggered: root.refreshSettings()
    }
    Connections {
        target: auth
        function onSettingsChanged() { root.refreshSettings() }
    }
    Component.onCompleted: {
        auth.watchSettings()
        root.refreshSettings()
    }
    readonly property var look: Object.assign({}, saved, {
        font: config.clockFont !== "default" ? config.clockFont : saved.font,
        showClock: config.clock, showDate: config.date, dateFormat: config.dateFormat })
    function applyLook(look) {
        saved = look
        auth.saveLook(JSON.stringify(look), look.font)
        config = Object.assign({}, config, { clockFont: look.font })
    }

    Auth {
        id: auth
        onFailed: { root.password = ""; root.error = "Wrong password" }
    }

    // PC-like: not a phone/tablet, or a keyboard or mouse is plugged in
    property bool desk: auth.desk()

    function scan() { auth.scanFace(); auth.scanFinger() }
    function reveal() {
        if (editors > 0) return
        idle.restart()
        if (open) return
        open = true
        scan()
    }
    function close() { open = false; password = ""; error = ""; auth.setPending("") }
    function type(t) { reveal(); if (!auth.busy) { password += t; error = "" } }
    function erase() { idle.restart(); if (!auth.busy) password = password.slice(0, -1) }
    function submit() { idle.restart(); if (password.length) auth.submit(password); else scan() }

    // back to the clock when nothing happens
    Timer { id: idle; interval: 25000; running: root.open; onTriggered: root.close() }

    Instantiator {
        model: Qt.application.screens
        delegate: Window {
            id: win
            required property var modelData
            screen: modelData
            visible: true
            color: "black"
            width: modelData.width
            height: modelData.height

            LayerShell.Window.scope: "vamora-lock"
            LayerShell.Window.layer: LayerShell.Window.LayerOverlay
            LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
                | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
            LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityExclusive
            LayerShell.Window.exclusionZone: -1

            property date now: new Date()
            property bool osk: height > width
            property real lift: 0
            property bool customizing: false
            property bool hint: false
            onCustomizingChanged: root.editors += customizing ? 1 : -1
            Timer { id: unhint; interval: 1800; onTriggered: win.hint = false }
            Timer { interval: 1000; running: true; repeat: true; onTriggered: win.now = new Date() }

            property string wallpaperPath: ""
            function refreshTheme() {
                wallpaperPath = auth.wallpaper(height > width)
                if (editor.item) {
                    editor.item.dark = auth.dark()
                    editor.item.grid = auth.grid()
                }
            }
            Connections {
                target: auth
                function onSettingsChanged() { win.refreshTheme() }
            }
            Component.onCompleted: refreshTheme()

            LockFace {
                id: face
                anchors.fill: parent
                look: root.look
                wallpaper: win.wallpaperPath
                accentShade: root.accent
                now: win.now
                // drawn on the clock page below, so it moves with the swipe
                clockShown: false
                layer.enabled: root.open
                layer.effect: FastBlur { radius: root.reduceMotion ? 0 : 56 }
            }
            Rectangle {
                anchors.fill: parent
                color: "black"
                opacity: root.open ? (root.highContrast ? 0.5 : 0.3) : 0
                Behavior on opacity { NumberAnimation { duration: root.reduceMotion ? 0 : 220 } }
            }

            Item {
                anchors.fill: parent
                focus: true
                Keys.onPressed: event => {
                    // no typing into the password while customizing
                    if (win.customizing) {
                        if (event.key === Qt.Key_Escape && editor.item) editor.item.back()
                        event.accepted = true
                        return
                    }
                    if (!root.desk && !root.open) { event.accepted = true; return }
                    if (event.key === Qt.Key_Escape) root.close()
                    else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) root.open ? root.submit() : root.reveal()
                    else if (event.key === Qt.Key_Backspace) root.erase()
                    else if (event.text.length && event.text > " ") root.type(event.text)
                    else root.reveal()
                    event.accepted = true
                }

                // swipe up everywhere; click and scroll on PC-like setups
                MouseArea {
                    anchors.fill: parent
                    enabled: !root.open
                    property real from: 0
                    property bool held: false
                    onPressed: mouse => { from = mouse.y; held = false }
                    // after a long press the same finger must not swipe to unlock
                    onPositionChanged: mouse => { if (!held) win.lift = Math.max(0, from - mouse.y) }
                    // hold to customize
                    onPressAndHold: { if (win.lift < 12) { held = true; win.lift = 0; win.hint = false; win.customizing = true } }
                    onClicked: { if (!held && !root.desk) { win.hint = true; unhint.restart() } }
                    onReleased: { if (!held && win.lift > 80) root.reveal(); win.lift = 0 }
                    onCanceled: win.lift = 0
                    TapHandler {
                        enabled: !root.open && root.desk && !win.customizing
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onTapped: root.reveal()
                    }
                }
                WheelHandler {
                    enabled: !root.open && root.desk && !win.customizing
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    onWheel: root.reveal()
                }

                // ── clock page ──
                Item {
                    width: parent.width
                    height: parent.height
                    y: -win.lift * 0.6
                    opacity: root.open ? 0 : Math.max(0, 1 - win.lift / 300)
                    visible: opacity > 0
                    Behavior on y { enabled: win.lift === 0 && !root.reduceMotion; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

                    ClockOnly {
                        anchors.fill: parent
                        look: root.look
                        now: win.now
                    }
                    Rectangle {
                        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 110 }
                        width: hintText.implicitWidth + 28
                        height: 30
                        radius: 15
                        color: root.highContrast ? "#f0202020" : "#90303030"
                        opacity: win.hint ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: root.reduceMotion ? 0 : 160 } }
                        Text { id: hintText; anchors.centerIn: parent; text: "Hold to customize"; color: "white"; font { family: "Instrument Sans"; pixelSize: root.fs(13) } }
                    }
                    QuickButton {
                        visible: root.config.shortcuts && target !== "none"
                        target: root.config.left
                        anchors { left: parent.left; bottom: parent.bottom; leftMargin: 40; bottomMargin: 38 }
                    }
                    QuickButton {
                        visible: root.config.shortcuts && target !== "none"
                        target: root.config.right
                        anchors { right: parent.right; bottom: parent.bottom; rightMargin: 40; bottomMargin: 38 }
                    }
                    Label {
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 16
                        text: root.desk ? "Click anywhere to unlock" : "Swipe up to unlock"
                        font.pixelSize: root.fs(13)
                        opacity: root.highContrast ? 1 : 0.8
                    }
                    // the monocle navigation bar's handle (compositor/src/navigation.rs)
                    Rectangle {
                        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 3 }
                        width: 134; height: 5; radius: 2.5
                        color: "white"
                        opacity: 0.85
                    }
                }

                // the status bar's right side, where the real one is; taps do nothing
                StatusIcons {
                    id: status
                    anchors { top: parent.top; right: parent.right }
                    wallpaper: face.picture
                    blurred: root.open
                    Timer {
                        interval: 1000; running: true; repeat: true; triggeredOnStart: true
                        onTriggered: status.line = auth.status()
                    }
                }

                // ── unlock page ──
                Column {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: win.height * (win.osk ? 0.09 : 0.24) + (root.open ? 0 : 60)
                    opacity: root.open ? 1 : 0
                    visible: opacity > 0
                    spacing: 14
                    Behavior on y { enabled: !root.reduceMotion; NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
                    Behavior on opacity { NumberAnimation { duration: root.reduceMotion ? 0 : 180 } }

                    Avatar { size: 96; anchors.horizontalCenter: parent.horizontalCenter }
                    Label { text: root.name; font.pixelSize: root.fs(20) }

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.min(300, win.width - 48)
                        height: 48
                        radius: 24
                        // Darker scrim than before so the field stays readable on
                        // bright wallpapers, not only dark ones.
                        color: root.highContrast ? "#e6000000" : "#99000000"
                        border { width: root.highContrast ? 2 : 1; color: root.error ? "#ff6b6b" : (root.highContrast ? "#d9ffffff" : "#50ffffff") }

                        Text {
                            anchors.centerIn: parent
                            width: parent.width - 100
                            horizontalAlignment: Text.AlignHCenter
                            elide: Text.ElideLeft
                            text: auth.busy ? "Checking…" : root.password.length ? "●".repeat(root.password.length)
                                : root.error || "Password"
                            color: root.password.length ? "white" : (root.highContrast ? "white" : "#e6ffffff")
                            font { family: "Instrument Sans"; pixelSize: root.fs(15) }
                        }
                        // 44 x 44 tap target around the same 36 px circle.
                        Item {
                            id: submitBtn
                            anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter }
                            width: 44; height: 44
                            Accessible.role: Accessible.Button
                            Accessible.name: "Unlock"
                            Accessible.onPressAction: root.submit()
                            Rectangle {
                                anchors.centerIn: parent
                                width: 36; height: 36; radius: 18
                                color: root.accent
                                Text { anchors.centerIn: parent; text: "→"; color: "white"; font.pixelSize: 18 }
                            }
                            TapHandler { onTapped: root.submit() }
                        }
                        Item {
                            width: 44; height: 44
                            anchors { left: parent.left; leftMargin: 2; verticalCenter: parent.verticalCenter }
                            Accessible.role: Accessible.Button
                            Accessible.name: win.osk ? "Hide on-screen keyboard" : "Show on-screen keyboard"
                            Accessible.onPressAction: win.osk = !win.osk
                            Text {
                                anchors.centerIn: parent
                                text: "⌨"
                                color: "white"
                                font.pixelSize: 20
                            }
                            TapHandler { onTapped: win.osk = !win.osk }
                        }
                    }

                    // face / fingerprint state; tap one to try again
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 10
                        Chip {
                            visible: auth.hasFace()
                            active: auth.scanning
                            text: auth.scanning ? "Looking for you…" : "Retry face"
                            onHit: { idle.restart(); auth.scanFace() }
                        }
                        Chip {
                            visible: auth.hasFinger()
                            active: auth.touching
                            text: auth.touching ? "Touch the sensor" : "Retry fingerprint"
                            onHit: { idle.restart(); auth.scanFinger() }
                        }
                    }
                }

                Column {
                    id: keyboard
                    visible: root.open && win.osk
                    anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 16 }
                    spacing: 8
                    readonly property real unit: Math.min(56, (win.width - 8) / 10)

                    Repeater {
                        model: root.symbols
                            ? ["1234567890", "@#$_&-+()/", "*\"':;!?=%", ",.<>[]{}\\|~^`"]
                            : ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"]
                        delegate: Row {
                            id: line
                            required property string modelData
                            anchors.horizontalCenter: parent.horizontalCenter
                            Repeater {
                                model: line.modelData.split("")
                                delegate: Key {
                                    required property string modelData
                                    label: root.shift ? modelData.toUpperCase() : modelData
                                    width: Math.min(keyboard.unit, (win.width - 8) / line.modelData.length)
                                    onHit: root.type(label)
                                }
                            }
                        }
                    }
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        Key { label: "⇧"; width: keyboard.unit * 1.5; active: root.shift; onHit: root.shift = !root.shift }
                        Key { label: root.symbols ? "abc" : "#+="; width: keyboard.unit * 1.5; onHit: root.symbols = !root.symbols }
                        Key { label: "space"; width: keyboard.unit * 4; onHit: root.type(" ") }
                        Key { label: "⌫"; width: keyboard.unit * 1.5; onHit: root.erase() }
                        Key { label: "⏎"; width: keyboard.unit * 1.5; active: true; onHit: root.submit() }
                    }
                }
            }

            Loader {
                id: editor
                anchors.fill: parent
                active: win.customizing
                sourceComponent: LockEditor {
                    applied: root.look
                    styles: JSON.parse(auth.styles())
                    onSave: look => { auth.saveStyle(JSON.stringify(look)); styles = JSON.parse(auth.styles()) }
                    wallpaper: win.wallpaperPath
                    accent: root.accent
                    dark: auth.dark()
                    grid: auth.grid()
                    now: win.now
                    onApply: look => root.applyLook(look)
                    onClosed: win.customizing = false
                }
            }
        }
    }

    component ClockOnly: LockFace { bare: true }

    component Label: Text {
        anchors.horizontalCenter: parent.horizontalCenter
        color: "white"
        font.family: "Instrument Sans"
    }

    component Avatar: Rectangle {
        property int size: 64
        width: size
        height: size
        radius: size / 2
        color: root.accent
        Text {
            anchors.centerIn: parent
            visible: picture.status !== Image.Ready
            text: root.name.charAt(0).toUpperCase()
            color: "white"
            font { family: "Instrument Sans"; pixelSize: parent.size * 0.42; weight: Font.DemiBold }
        }
        Image {
            id: picture
            anchors.fill: parent
            source: auth.avatar()
            sourceSize: Qt.size(256, 256)
            fillMode: Image.PreserveAspectCrop
            visible: status === Image.Ready
            layer.enabled: true
            layer.effect: OpacityMask {
                maskSource: Rectangle { width: picture.width; height: picture.height; radius: width / 2 }
            }
        }
    }

    // flashlight works while locked; anything else opens after unlocking
    component QuickButton: Rectangle {
        id: btn
        property string target
        property bool lit: false
        width: 48; height: 48; radius: 24
        color: lit ? "white" : area.pressed ? "#80404040" : "#59202020"
        border { width: 1; color: "#30ffffff" }
        Image {
            id: glyph
            anchors.centerIn: parent
            width: 22; height: 22
            sourceSize: Qt.size(66, 66)
            source: "icons/" + (btn.target === "flashlight" || btn.target === "camera" ? btn.target : "app") + ".svg"
            visible: false
        }
        ColorOverlay { anchors.fill: glyph; source: glyph; color: btn.lit ? "black" : "white" }
        Accessible.role: Accessible.Button
        Accessible.name: btn.target === "flashlight" ? (btn.lit ? "Turn flashlight off" : "Turn flashlight on")
            : btn.target === "camera" ? "Open camera" : "Open shortcut"
        Accessible.onPressAction: area.clicked(null)
        MouseArea {
            id: area
            anchors.fill: parent
            anchors.margins: -8
            onClicked: {
                if (btn.target === "flashlight") btn.lit = auth.torch(!btn.lit)
                else { auth.setPending(btn.target); root.reveal() }
            }
        }
    }

    component Chip: Rectangle {
        property string text
        property bool active: false
        signal hit()
        width: chip.implicitWidth + 24
        height: 32
        radius: 16
        color: active ? "#40ffffff" : (root.highContrast ? "#4dffffff" : "#20ffffff")
        border.width: root.highContrast ? 1 : 0
        border.color: "#99ffffff"
        Accessible.role: Accessible.Button
        Accessible.name: text
        Accessible.onPressAction: if (!active) hit()
        Text { id: chip; anchors.centerIn: parent; text: parent.text; color: "white"; font { family: "Instrument Sans"; pixelSize: root.fs(13) } }
        // 32 px chip + 6 px on every side = 44 px touch target; the pill keeps its size.
        TapHandler { margin: 6; onTapped: if (!parent.active) parent.hit() }
    }

    component Key: Item {
        property string label
        property bool active: false
        signal hit()
        height: 46
        Rectangle {
            anchors { fill: parent; leftMargin: 2; rightMargin: 2 }
            radius: 8
            color: parent.active ? root.accent : tap.pressed ? "#60ffffff" : "#28ffffff"
            Text { anchors.centerIn: parent; text: parent.parent.label; color: "white"; font { family: "Instrument Sans"; pixelSize: 17 } }
        }
        TapHandler { id: tap; onTapped: parent.hit() }
    }
}

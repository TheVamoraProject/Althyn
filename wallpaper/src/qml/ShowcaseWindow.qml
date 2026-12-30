import QtQuick
import QtQuick.Window

Window {
    id: win
    property var backend

    title: "Althyn wallpaper showcase"
    visible: true
    width: Math.round(height * 412 / 917)
    height: Math.min(980, Screen.desktopAvailableHeight - 60)
    minimumWidth: 240; minimumHeight: 520
    color: "black"

    // ---- fake shell state ---------------------------------------------------
    readonly property string st: backend.state            // aod | lock | notif | home
    readonly property int pg: backend.page                // -1 settings, 0..2 apps
    readonly property bool dark: backend.dark
    readonly property color fg: st === "aod" ? "white" : (dark ? "#eaf2f7" : "#0a2f4d")
    readonly property color fg2: st === "aod" ? "#66ffffff" : (dark ? "#6fb4ea" : "#1f78bd")
    readonly property real u: Math.min(width, height / 2.2) / 100
    property string clockH: "07"
    property string clockM: "30"
    property string dateText: ""
    property string hintText: ""
    function setState(s) {
        if (s === st) return
        backend.state = s
        if (s === "home") { backend.page = 0; hint.opacity = 0 }
        if (s === "lock" || s === "notif") hint.show()
    }
    function showPage(p) { backend.page = Math.max(-1, Math.min(2, p)) }
    function toggleAod() { setState(st === "aod" ? "lock" : "aod") }
    function ev(name, x, y) { backend.emitEvent(name, x / width, y / height) }

    WallpaperView { id: wall; anchors.fill: parent; backend: win.backend }

    Timer {
        interval: 1000; running: true; repeat: true; triggeredOnStart: true
        onTriggered: {
            var d = new Date(), p = function (n) { return (n < 10 ? "0" : "") + n }
            win.clockH = p(d.getHours()); win.clockM = p(d.getMinutes())
            win.dateText = Qt.formatDate(d, "ddd, MMM d")
        }
    }

    // ---- clock / date -------------------------------------------------------
    Item {
        id: clock
        // aod: centred thin white; lock/notif: big top-left; home: small top-left
        readonly property bool big: win.st === "lock" || win.st === "notif"
        x: win.st === "aod" ? (win.width - width) / 2 : (big ? win.width * 0.07 : win.width * 0.06)
        y: win.st === "aod" ? win.height * 0.3 : (big ? win.height * 0.06 : win.height * 0.018)
        width: col.width; height: col.height
        opacity: (win.st === "home" && win.pg === 0) ? 0 : 1
        Behavior on x { NumberAnimation { duration: 700; easing.type: Easing.OutBack; easing.overshoot: 0.8 } }
        Behavior on y { NumberAnimation { duration: 700; easing.type: Easing.OutBack; easing.overshoot: 0.8 } }
        Behavior on opacity { NumberAnimation { duration: 400 } }
        Column {
            id: col
            visible: win.st !== "home"
            spacing: -win.u * 3
            Text { text: win.clockH; color: win.fg; font.pixelSize: win.st === "aod" ? win.u * 20 : win.u * 27
                   font.weight: win.st === "aod" ? Font.Light : Font.ExtraBold; font.family: "sans-serif"
                   Behavior on font.pixelSize { NumberAnimation { duration: 500 } } Behavior on color { ColorAnimation { duration: 500 } } }
            Text { text: win.clockM; color: win.st === "aod" ? "#66ffffff" : win.fg2; font.pixelSize: win.st === "aod" ? win.u * 20 : win.u * 27
                   font.weight: win.st === "aod" ? Font.Light : Font.ExtraBold; font.family: "sans-serif"
                   Behavior on font.pixelSize { NumberAnimation { duration: 500 } } Behavior on color { ColorAnimation { duration: 500 } } }
            Text { text: win.dateText.toUpperCase(); color: win.st === "aod" ? "#55ffffff" : Qt.alpha(win.fg, 0.6)
                   font.pixelSize: win.u * 3.6; font.letterSpacing: win.u * 0.7; font.bold: true; font.family: "sans-serif"
                   topPadding: win.u * 4
                   anchors.horizontalCenter: win.st === "aod" ? parent.horizontalCenter : undefined }
        }
        Text { visible: win.st === "home"; text: win.clockH + ":" + win.clockM; color: win.fg; font.pixelSize: win.u * 3.8; font.bold: true }
    }

    // battery (home only)
    Rectangle {
        x: win.width * 0.94 - width; y: win.height * 0.02; width: win.u * 6; height: win.u * 2.6; radius: win.u
        color: "transparent"; border.color: win.fg; border.width: 1.5
        opacity: win.st === "home" ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 500 } }
        Rectangle { x: 3; y: 3; width: parent.width * 0.6; height: parent.height - 6; radius: 2; color: win.fg }
    }

    // ---- notifications ------------------------------------------------------
    Column {
        x: win.width * 0.06; y: win.height * 0.385; width: win.width * 0.88; spacing: win.u * 2
        Repeater {
            model: [["V", "VamoraOS", "Update ready. Restart to apply.", "now"], ["M", "Yassine", "Did you push the launcher fix?", "2m"],
                    ["W", "Weather", "Rain starts around 18:30.", "12m"], ["G", "TheVamoraProject", "3 new stars on your repo.", "1h"]]
            delegate: Rectangle {
                required property var modelData
                required property int index
                width: parent.width; height: win.u * 11; radius: win.u * 4
                color: win.dark ? "#30ffffff" : "#59ffffff"; border.color: "#60ffffff"
                opacity: win.st === "notif" ? 1 : 0
                transform: Translate { y: win.st === "notif" ? 0 : -win.u * 6; Behavior on y { NumberAnimation { duration: 600; easing.type: Easing.OutCubic } } }
                Behavior on opacity { SequentialAnimation { PauseAnimation { duration: win.st === "notif" ? index * 70 : 0 } NumberAnimation { duration: 500 } } }
                Row {
                    anchors.fill: parent; anchors.margins: win.u * 2; spacing: win.u * 2.5
                    Rectangle { width: win.u * 7; height: win.u * 7; radius: win.u * 2.5; color: win.dark ? "#2a6f9e" : "#0a2f4d"
                                Text { anchors.centerIn: parent; text: modelData[0]; color: "white"; font.bold: true; font.pixelSize: win.u * 3 } }
                    Column { anchors.verticalCenter: parent.verticalCenter; width: parent.width - win.u * 18
                        Text { text: modelData[1]; color: win.fg; font.bold: true; font.pixelSize: win.u * 3.2 }
                        Text { text: modelData[2]; color: Qt.alpha(win.fg, 0.8); font.pixelSize: win.u * 2.8; elide: Text.ElideRight; width: parent.width } }
                }
                Text { anchors.right: parent.right; anchors.top: parent.top; anchors.margins: win.u * 2; text: modelData[3]; color: Qt.alpha(win.fg, 0.6); font.pixelSize: win.u * 2.4 }
            }
        }
    }

    // ---- pages: settings (-1) + 3 app pages ---------------------------------
    Item {
        id: pages
        anchors.fill: parent
        opacity: win.st === "home" ? 1 : 0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 500 } }
        Row {
            x: -(win.pg + 1) * win.width
            Behavior on x { NumberAnimation { duration: 550; easing.type: Easing.OutCubic } }
            Item {   // settings page
                width: win.width; height: win.height
                SettingsPage { anchors.fill: parent; backend: win.backend; host: wall.host; fg: win.fg; u: win.u; dark: win.dark; onApplied: {} }
            }
            Repeater {
                model: 3
                delegate: Item {
                    id: pgItem
                    required property int index
                    width: win.width; height: win.height
                    Column {
                        x: win.width * 0.08; y: win.height * 0.09; width: win.width * 0.84; spacing: win.u * 2.2
                        Rectangle {
                            visible: pgItem.index === 0; width: parent.width; height: win.u * 17; radius: win.u * 6
                            color: win.dark ? "#25ffffff" : "#55ffffff"; border.color: "#55ffffff"
                            Column { anchors.fill: parent; anchors.margins: win.u * 3.5; spacing: win.u
                                Text { text: win.clockH + ":" + win.clockM; color: win.fg; font.pixelSize: win.u * 9; font.weight: Font.ExtraBold }
                                Text { text: win.dateText.toUpperCase(); color: Qt.alpha(win.fg, 0.65); font.pixelSize: win.u * 2.6; font.bold: true; font.letterSpacing: win.u * 0.4 } }
                        }
                        Rectangle {
                            visible: pgItem.index === 0; width: parent.width; height: win.u * 11; radius: win.u * 5
                            color: win.dark ? "#25ffffff" : "#55ffffff"; border.color: "#55ffffff"
                            Row { anchors.centerIn: parent; spacing: win.u * 3
                                Rectangle { width: win.u * 6; height: win.u * 6; radius: win.u * 1.6; color: "#f5b942" }
                                Column { Text { text: "27°"; color: win.fg; font.pixelSize: win.u * 5; font.weight: Font.ExtraBold }
                                         Text { text: "Partly cloudy"; color: Qt.alpha(win.fg, 0.65); font.pixelSize: win.u * 2.6 } } }
                        }
                        Rectangle {
                            visible: pgItem.index === 0; width: parent.width; height: win.u * 8; radius: height / 2
                            color: win.dark ? "#25ffffff" : "#4dffffff"; border.color: "#55ffffff"
                            Text { anchors.verticalCenter: parent.verticalCenter; x: win.u * 4; text: "\u2315  Search"; color: Qt.alpha(win.fg, 0.55); font.pixelSize: win.u * 3 }
                        }
                    }
                    Grid {
                        id: grid
                        columns: 4; spacing: win.u * 4.2
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: pgItem.index === 0 ? win.height * 0.46 : win.height * 0.22
                        Repeater {
                            model: [["Calculator", "Camera", "Clock", "Compass", "Connect", "Contacts", "Files", "Gallery"],
                                    ["Gallery", "ID", "Mail", "Media", "Music", "Notes", "Playground", "Seek"],
                                    ["Store", "Terminal", "Vano", "Verion", "Weather", "Settings", "Vaminfo", "More"]][pgItem.index]
                            delegate: AppIcon { required property string modelData; required property int index
                                name: modelData; hue: ((pgItem.index * 8 + index) * 0.083) % 1; u: win.u; fg: win.fg
                                show: win.st === "home"; delay: index * 30
                                onClicked: win.ev("app-click", mapToItem(win.contentItem, width / 2, height / 2).x, mapToItem(win.contentItem, width / 2, height / 2).y) }
                        }
                    }
                }
            }
        }
    }

    // dock + dots (app pages only)
    Rectangle {
        id: dock
        x: win.width * 0.06; width: win.width * 0.88; height: win.u * 21; y: win.height - height - win.height * 0.045; radius: win.u * 7
        color: win.dark ? "#25ffffff" : "#40ffffff"; border.color: "#55ffffff"
        opacity: (win.st === "home" && win.pg >= 0) ? 1 : 0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 500 } }
        Row { anchors.centerIn: parent; spacing: win.u * 5.5
            Repeater { model: ["Camera", "Mail", "Contacts", "Music"]
                delegate: AppIcon { required property string modelData; required property int index
                    name: modelData; hue: [0.0, 0.8, 0.75, 0.97][index]; u: win.u; fg: win.fg; labels: false; show: true
                    onClicked: win.ev("app-click", mapToItem(win.contentItem, width / 2, height / 2).x, mapToItem(win.contentItem, width / 2, height / 2).y) } } }
    }
    Row {
        anchors.horizontalCenter: parent.horizontalCenter; y: win.height - win.height * 0.022; spacing: win.u * 1.6
        opacity: (win.st === "home" && win.pg >= 0) ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 400 } }
        Repeater { model: 3
            delegate: Rectangle { required property int index; height: win.u * 1.5; radius: height / 2; width: win.pg === index ? win.u * 4 : win.u * 1.5
                color: win.pg === index ? win.fg : Qt.alpha(win.fg, 0.35); Behavior on width { NumberAnimation { duration: 250 } } } }
    }

    // swipe hint + nav pill
    Text {
        id: hint
        function show() { opacity = 1; hideT.restart() }
        anchors.horizontalCenter: parent.horizontalCenter; y: win.height * 0.93
        text: "SWIPE UP TO OPEN"; color: Qt.alpha(win.fg, 0.6); font.pixelSize: win.u * 3; font.bold: true; font.letterSpacing: win.u * 0.6
        opacity: 0; Behavior on opacity { NumberAnimation { duration: 800 } }
        Timer { id: hideT; interval: 3500; onTriggered: hint.opacity = 0 }
    }
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter; y: win.height - height - win.height * 0.012
        width: Math.min(win.width * 0.34, 150); height: 5; radius: 3; color: Qt.alpha(win.fg, 0.55)
        opacity: win.st === "aod" ? 0 : 1; Behavior on opacity { NumberAnimation { duration: 600 } }
    }

    // ---- gestures (mouse drag = finger) + desktop extras -----------------------
    DragHandler {
        target: null
        acceptedButtons: Qt.LeftButton
        onActiveChanged: {
            if (active) return
            var dx = centroid.scenePosition.x - centroid.scenePressPosition.x, dy = centroid.scenePosition.y - centroid.scenePressPosition.y
            if (win.st === "home" && Math.abs(dx) > 50 && Math.abs(dx) > Math.abs(dy)) { win.showPage(win.pg + (dx < 0 ? 1 : -1)); return }
            if (Math.abs(dy) > 60 && Math.abs(dy) > Math.abs(dx)) {
                if (dy < 0) { if (win.st === "lock") win.setState("home"); else if (win.st === "notif") win.setState("lock") }
                else { if (win.st === "home" && win.pg === 0) win.setState("lock"); else if (win.st === "lock") win.setState("notif") }
            }
        }
    }
    TapHandler {
        acceptedButtons: Qt.LeftButton
        onTapped: (p) => win.ev("touch", p.position.x, p.position.y)
        onDoubleTapped: win.toggleAod()
    }
    // desktop stand-in for the gyroscope: hover tilts the wallpaper a little
    HoverHandler {
        onPointChanged: if (win.st !== "aod") { win.backend.tiltX = (point.position.x / win.width - 0.5) * 2; win.backend.tiltY = (point.position.y / win.height - 0.5) * 2 }
    }
    WheelHandler {
        onWheel: (e) => { if (Math.abs(e.angleDelta.y) < 60) return
            if (e.angleDelta.y < 0 && win.st === "lock") win.setState("home"); else if (e.angleDelta.y > 0 && win.st === "home") win.setState("lock") }
    }
    Item {
        focus: true
        Keys.onPressed: (e) => {
            switch (e.key) {
            case Qt.Key_Space: win.toggleAod(); break
            case Qt.Key_Up: if (win.st === "lock") win.setState("home"); else if (win.st === "notif") win.setState("lock"); break
            case Qt.Key_Down: if (win.st === "home") win.setState("lock"); else if (win.st === "lock") win.setState("notif"); break
            case Qt.Key_Left: if (win.st === "home") win.showPage(win.pg + 1); break
            case Qt.Key_Right: if (win.st === "home") win.showPage(win.pg - 1); break
            case Qt.Key_D: win.backend.setModePref(win.dark ? "light" : "dark"); break
            case Qt.Key_F: win.backend.emitEvent(folderOpen ? "folder-close" : "folder-open", 0.5, 0.5); folderOpen = !folderOpen; break
            case Qt.Key_BracketLeft: win.backend.hinge = Math.max(60, win.backend.hinge - 20); break
            case Qt.Key_BracketRight: win.backend.hinge = Math.min(180, win.backend.hinge + 20); break
            case Qt.Key_Escape: Qt.quit(); break
            }
        }
        property bool folderOpen: false
    }
}

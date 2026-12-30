import QtQuick
import QtQuick.Window

// X11 wallpaper window (Openbox, i3, bspwm, xfwm4 ...). Pinned to the desktop layer by x11desktop.rs.
Window {
    id: win
    required property var modelData
    property var backend: null
    readonly property bool bypass: Qt.application.arguments.indexOf("--bypass-wm") >= 0

    screen: modelData
    x: modelData.virtualX
    y: modelData.virtualY
    width: modelData.width
    height: modelData.height
    visible: false
    color: "black"
    title: "Vamora Wallpaper " + modelData.name
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnBottomHint | Qt.WindowDoesNotAcceptFocus | (bypass ? Qt.X11BypassWindowManagerHint : 0)

    // created once the backend has been attached (Wallpaper.qml sets it right after construction)
    Loader {
        anchors.fill: parent
        active: win.backend !== null
        sourceComponent: Component { WallpaperView { backend: win.backend; output: win.modelData.name } }
    }
}

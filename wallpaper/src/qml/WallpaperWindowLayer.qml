import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell

// Wayland wallpaper window (labwc, sway, river, Hyprland, wayfire, niri, Plasma ...):
// wlr-layer-shell background layer through LayerShellQt.
Window {
    id: win
    required property var modelData
    property var backend: null

    screen: modelData
    x: modelData.virtualX
    y: modelData.virtualY
    width: modelData.width
    height: modelData.height
    visible: false
    color: "black"
    title: "Vamora Wallpaper " + modelData.name
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnBottomHint | Qt.WindowDoesNotAcceptFocus

    // background layer, all edges, ignores other panels' exclusive zones so it fills the whole output
    LayerShell.Window.scope: "althyn-wallpaper"
    LayerShell.Window.layer: LayerShell.Window.LayerBackground
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone

    // created once the backend has been attached (Wallpaper.qml sets it right after construction)
    Loader {
        anchors.fill: parent
        active: win.backend !== null
        sourceComponent: Component { WallpaperView { backend: win.backend; output: win.modelData.name } }
    }
}

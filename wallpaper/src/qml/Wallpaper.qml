import QtQuick
import QtQml
import lib.vamora.althyn.wp

// Root: one backend, one wallpaper window per screen (follows hot-plug).
// Wayland: a layer-shell background surface (needs the org.kde.layershell QML module = LayerShellQt).
// X11: a plain frameless window that x11desktop.rs marks as the desktop layer.
// The two window types are separate files so X11 systems don't need LayerShellQt at all.
QtObject {
    id: root

    property var backend: WpBackend {
        Component.onCompleted: start()
    }

    readonly property bool onWayland: Qt.platform.pluginName.indexOf("wayland") === 0

    property var windows: Instantiator {
        model: Qt.application.screens
        onObjectAdded: (index, obj) => { obj.backend = root.backend; obj.visible = root.backend.outputConfig(obj.modelData.name, 0) !== "{}" }
    }

    Component.onCompleted: {
        var c = Qt.createComponent(onWayland ? "qrc:/wp/WallpaperWindowLayer.qml" : "qrc:/wp/WallpaperWindow.qml")
        if (c.status === Component.Ready) {
            windows.delegate = c
        } else {
            console.error("althyn-wp: cannot create the wallpaper window:\n" + c.errorString() +
                          (onWayland ? "\nOn Wayland the LayerShellQt QML module (org.kde.layershell) must be installed." : ""))
            Qt.quit()
        }
    }
}

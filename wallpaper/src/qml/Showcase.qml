import QtQuick
import QtQml
import lib.vamora.althyn.wp

// `althyn-wp showcase`: a desktop window that fakes the phone shell around the
// wallpaper (AOD, lockscreen, notifications, homescreen pages, settings) so it
// can be seen and tried without touching Althyn.
QtObject {
    id: root
    property var backend: WpBackend {
        Component.onCompleted: { start(); shellMode = true; state = "aod" }
    }
    property var window: ShowcaseWindow { backend: root.backend }
}

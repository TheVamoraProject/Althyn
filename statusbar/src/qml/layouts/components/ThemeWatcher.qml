import QtQuick
import lib.vamora.althyn

// Tells its window to re-read the theme (appearance.theme, panel style, accent)
// the instant VamoraSys reports a change: `watchSettings()` pushes the daemon's
// D-Bus signal straight to `changed`, so there is no polling delay. The slow
// timer only covers the case where the daemon is not running at all.
Item {
    id: root
    signal changed()
    property int last: -1
    property int idle: 0

    ThemeManager {
        id: manager
        onSettingsChanged: root.changed()
    }

    Component.onCompleted: manager.watchSettings()

    Timer {
        interval: 2000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            var v = manager.version()
            if (v !== root.last || ++root.idle >= 5) {
                root.last = v
                root.idle = 0
                root.changed()
            }
        }
    }
}

import QtQuick
import lib.vamora.althyn

// Tells its window to re-read the theme (appearance.theme, panel style, accent)
// the moment VamoraSys reports a change. `version()` is an atomic counter fed by
// the daemon's D-Bus signal, so checking it a few times a second costs nothing.
// `changed` also fires every ~5 s as a safety net for when the daemon is not running.
Item {
    id: root
    signal changed()
    property int last: -1
    property int idle: 0

    ThemeManager { id: manager }

    Timer {
        interval: 120
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            var v = manager.version()
            if (v !== root.last || ++root.idle >= 40) {
                root.last = v
                root.idle = 0
                root.changed()
            }
        }
    }
}

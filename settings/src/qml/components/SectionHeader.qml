import QtQuick
import QtQuick.Controls

Text {
    property string label: ""
    readonly property bool mobile: !!(ApplicationWindow.window && ApplicationWindow.window.isMobile)
    text: label.toUpperCase()
    color: ApplicationWindow.window && !ApplicationWindow.window.darkTheme ? "#52525b" : "#a1a1aa"
    font { pixelSize: 11; weight: Font.DemiBold; letterSpacing: 0.9 }
    topPadding: mobile ? 12 : 20
    bottomPadding: mobile ? 4 : 6
    leftPadding: 2
}

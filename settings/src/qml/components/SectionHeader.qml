import QtQuick
import QtQuick.Controls

Text {
    property string label: ""
    text: label.toUpperCase()
    color: ApplicationWindow.window && !ApplicationWindow.window.darkTheme ? "#52525b" : "#a1a1aa"
    font { pixelSize: 11; weight: Font.DemiBold; letterSpacing: 0.9 }
    topPadding: 20
    bottomPadding: 6
    leftPadding: 2
}

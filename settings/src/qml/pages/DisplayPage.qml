import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import dev.vamoraos.SysInfo 1.0
import "../components"

Item {
    id: displayPage
    anchors.fill: parent

    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 28
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color accentColor: settingsWindow && settingsWindow.accentColor !== undefined ? settingsWindow.accentColor : "#7dd3fc"

    // `display.scale`: 1.0 = 100%. The compositor applies it live.
    property real scaleValue: readScale()
    property string status: ""

    // What the screen itself reports (from its EDID). Some panels report a wrong
    // physical size, which is why scaling is a setting and not automatic.
    readonly property real reportedDpi: Screen.pixelDensity * 25.4
    readonly property real suggestedScale: Math.max(1, Math.min(3, Math.round(reportedDpi / 96 * 4) / 4))

    function readScale() {
        var v = parseFloat(SysInfo.getSetting("display.scale"))
        return isNaN(v) ? 1.0 : Math.max(0.75, Math.min(3.0, v))
    }
    function pct(v) { return Math.round(v * 100) + "%" }
    function setScale(v) {
        var result = SysInfo.setSetting("display.scale", String(v))
        if (result.indexOf("error:") === 0) {
            status = "Could not change the scale: " + result.substring(6).trim()
        } else {
            scaleValue = v
            status = ""
        }
    }

    ChoiceDialog {
        id: scaleDialog
        card: displayPage.pageCard; text: displayPage.pageText; muted: displayPage.pageMuted
        border: displayPage.pageBorder; accent: displayPage.accentColor
        dark: displayPage.dark
    }

    ScrollView {
        id: pageScroll
        SmoothScroll { target: pageScroll.contentItem }

        Component.onCompleted: {
            contentItem.boundsBehavior = Flickable.DragAndOvershootBounds
            contentItem.bottomMargin = Qt.binding(function() { return Window.window ? Window.window.navInset : 0 })
            contentItem.maximumFlickVelocity = 2500
            contentItem.flickDeceleration = 1500
        }
        anchors.fill: parent; contentWidth: availableWidth; ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        ColumnLayout {
            width: parent.width; spacing: 0
            Item { height: displayPage.isMobile ? 8 : 28 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: displayPage.pageMargin
                Layout.rightMargin: displayPage.pageMargin
                text: "Display"
                color: displayPage.pageText
                font.pixelSize: 26
                font.bold: true
                visible: !displayPage.isMobile
            }

            Item { height: displayPage.isMobile ? 4 : 14 }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: displayPage.pageMargin
                Layout.rightMargin: displayPage.pageMargin
                spacing: 14

                SectionHeader { label: "Scale & layout" }

                Rectangle {
                    Layout.fillWidth: true; radius: 14; color: displayPage.pageCard; clip: true
                    border.color: displayPage.pageBorder; border.width: 1
                    implicitHeight: scaleGroup.implicitHeight
                    Column {
                        id: scaleGroup; anchors { left: parent.left; right: parent.right }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Display scale"
                            rowValue: displayPage.pct(displayPage.scaleValue)
                            tappable: true
                            isFirst: true
                            onTapped: scaleDialog.openFor("Display scale", [
                                {"value": "0.75", "label": "75%  (smaller)"},
                                {"value": "1", "label": "100%"},
                                {"value": "1.25", "label": "125%"},
                                {"value": "1.5", "label": "150%"},
                                {"value": "1.75", "label": "175%"},
                                {"value": "2", "label": "200%"},
                                {"value": "2.5", "label": "250%"},
                                {"value": "3", "label": "300%  (larger)"}
                            ], String(displayPage.scaleValue), function(v) { displayPage.setScale(parseFloat(v)) })
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Screen density"
                            rowValue: isFinite(displayPage.reportedDpi) ? Math.round(displayPage.reportedDpi) + " DPI" : "Unknown"
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Use suggested scale"
                            rowValue: displayPage.pct(displayPage.suggestedScale)
                            tappable: displayPage.suggestedScale !== displayPage.scaleValue
                            isLast: true
                            onTapped: displayPage.setScale(displayPage.suggestedScale)
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: displayPage.status !== "" ? displayPage.status
                        : "Makes text, windows and icons larger or smaller. It applies right away; an app that looks blurry may need a restart."
                    color: displayPage.status !== "" ? "#ef4444" : displayPage.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Item { height: 28 }
            }
        }
    }
}

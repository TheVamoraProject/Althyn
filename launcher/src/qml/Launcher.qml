import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Qt5Compat.GraphicalEffects
import lib.vamora.althyn

Window {
    id: launcher

    visible: true
    visibility: Window.FullScreen
    // Some window managers (e.g. Openbox) ignore FullScreen for Qt.Tool /
    // frameless windows and leave the window at its tiny default size, so
    // also pin the geometry to the screen explicitly.
    x: 0
    y: 0
    width: Screen.width
    height: Screen.height
    color: "transparent"
    title: "Vamora Launcher"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool

    property bool darkTheme: true
    property var allApps: []
    property var results: []
    property int selectedIndex: -1
    property bool errorVisible: false
    property string failedCommand: ""

    // icons.corner_radius from VamoraSys: 1-100 %, where 100 means "make it
    // a full circle" regardless of the icon's actual pixel size. The percent
    // is applied to half of whatever size is actually being drawn.
    property real iconCornerRadiusRaw: 25
    function iconRadius(size) {
        return Math.max(1, Math.min(iconCornerRadiusRaw, 100)) / 100 * (size / 2)
    }

    // appearance.panel_style: normal (solid), blur, tint or accent, same as the other panels.
    property string panelStyle: "tint"
    property color panelAccent: "#2563eb"
    readonly property bool glass: panelStyle !== "normal"

    readonly property color panelColor: darkTheme ? "#18181b" : "#fafafa"
    readonly property color surfaceColor: glass ? (darkTheme ? "#1fffffff" : "#59ffffff") : (darkTheme ? "#27272a" : "#ffffff")
    readonly property color borderColor: glass ? (darkTheme ? "#26ffffff" : "#26000000") : (darkTheme ? "#3f3f46" : "#d4d4d8")
    readonly property color textColor: darkTheme ? "#f4f4f5" : "#18181b"
    readonly property color mutedTextColor: glass ? (darkTheme ? "#c8c8d0" : "#3f3f46") : (darkTheme ? "#a1a1aa" : "#71717a")
    readonly property color hoverColor: glass ? (darkTheme ? "#33ffffff" : "#99ffffff") : (darkTheme ? "#3f3f46" : "#f0f0f2")
    readonly property color accentColor: darkTheme ? "#ffffff" : "#18181b"
    readonly property color accentTextColor: darkTheme ? "#18181b" : "#ffffff"

    FontLoader { id: fontRegular; source: "qrc:/assets/fonts/instrument-sans/InstrumentSans-Regular.ttf" }
    FontLoader { id: fontMedium; source: "qrc:/assets/fonts/instrument-sans/InstrumentSans-Medium.ttf" }
    FontLoader { id: fontSemiBold; source: "qrc:/assets/fonts/instrument-sans/InstrumentSans-SemiBold.ttf" }

    AppList {
        id: appList
        onSettingsChanged: launcher.refreshAppearance()
    }

    // Panel backing: solid, or the blurred wallpaper (tinted dark/light, plus accent).
    component PanelGlass: Item {
        id: glassItem
        property real radius: 24
        property Item target
        visible: launcher.glass
        Item {
            anchors.fill: parent
            layer.enabled: launcher.glass
            layer.effect: OpacityMask {
                maskSource: Rectangle { width: glassItem.width; height: glassItem.height; radius: glassItem.radius }
            }
            GlassBackdrop {
                anchors.fill: parent
                dark: launcher.darkTheme
                tinted: launcher.panelStyle !== "blur"
                accent: launcher.panelStyle === "accent" ? launcher.panelAccent : "transparent"
                source: "file://" + appList.wallpaperPath()
                offsetX: glassItem.target ? glassItem.target.x : 0
                offsetY: glassItem.target ? glassItem.target.y : 0
            }
        }
    }

    function updateResults() {
        var query = searchField.text.trim().toLowerCase()
        var appResults = allApps
        if (query.length > 0) {
            appResults = allApps.filter(function(app) {
                return app.appName.toLowerCase().indexOf(query) !== -1
            })
        }

        var commandResults = query.length > 0
            ? JSON.parse(appList.getCommandJson(searchField.text.trim()))
            : []
        results = appResults.concat(commandResults)
        selectedIndex = results.length > 0 ? 0 : -1
    }

    function moveSelection(delta) {
        if (results.length === 0)
            return
        selectedIndex = Math.max(0, Math.min(results.length - 1, selectedIndex + delta))
        resultList.positionViewAtIndex(selectedIndex, ListView.Contain)
    }

    function launchResult(result) {
        if (!result || !result.execStr)
            return
        appList.launchApp(result.execStr, !!result.terminal)
        launcher.close()
    }

    function submitSearch() {
        if (selectedIndex >= 0 && selectedIndex < results.length) {
            launchResult(results[selectedIndex])
            return
        }

        var command = searchField.text.trim()
        if (command.length > 0 && appList.commandExists(command)) {
            appList.launchApp(command, true)
            launcher.close()
            return
        }

        failedCommand = command
        errorVisible = true
    }

    function refreshAppearance() {
        darkTheme = appList.getTheme() !== "light"
        var style = String(appList.getPanelStyle()).split(" ")
        panelStyle = style[0]
        panelAccent = style[1]
        var radius = parseFloat(appList.getIconCornerRadius())
        if (!isNaN(radius)) iconCornerRadiusRaw = radius
    }

    // Safety net only: theme/style changes are pushed by the daemon.
    Timer {
        interval: 3000
        running: launcher.visible
        repeat: true
        onTriggered: launcher.refreshAppearance()
    }

    Component.onCompleted: {
        appList.watchSettings()
        refreshAppearance()
        allApps = JSON.parse(appList.getAppsJson())
        updateResults()
        searchField.forceActiveFocus()
    }

    Keys.onEscapePressed: launcher.close()
    onActiveChanged: {
        if (!active && visible && !errorVisible)
            launcher.close()
    }

    MouseArea {
        id: outsideArea
        anchors.fill: parent
        z: 0
        onClicked: launcher.close()
    }

    Rectangle {
        id: panel
        z: 1
        width: Math.min(640, launcher.width - 64)
        height: 250
        anchors.centerIn: parent
        radius: 24
        color: glass ? "transparent" : panelColor
        border.color: borderColor
        border.width: 1

        PanelGlass {
            anchors.fill: parent
            z: -1
            radius: 24
            target: panel
        }
        MouseArea {
            anchors.fill: parent
            onClicked: {}
        }

        TextField {
            id: searchField
            x: 20
            y: 20
            width: parent.width - 40
            height: 54
            leftPadding: 52
            rightPadding: 18
            color: textColor
            placeholderText: "Search applications or commands..."
            placeholderTextColor: mutedTextColor
            font.family: fontRegular.name
            font.pixelSize: 16
            selectByMouse: true

            background: Rectangle {
                radius: 16
                color: surfaceColor
                border.color: searchField.activeFocus ? accentColor : borderColor
                border.width: searchField.activeFocus ? 2 : 1
            }

            Image {
                x: 18
                anchors.verticalCenter: parent.verticalCenter
                width: 20
                height: 20
                source: "qrc:/assets/search.svg"
                opacity: launcher.darkTheme ? 0.9 : 0.65
            }

            onTextChanged: launcher.updateResults()
            Keys.onReturnPressed: launcher.submitSearch()
            Keys.onEnterPressed: launcher.submitSearch()
            Keys.onLeftPressed: function(event) {
                launcher.moveSelection(-1)
                event.accepted = true
            }
            Keys.onRightPressed: function(event) {
                launcher.moveSelection(1)
                event.accepted = true
            }
            Keys.onUpPressed: function(event) {
                launcher.moveSelection(-1)
                event.accepted = true
            }
            Keys.onDownPressed: function(event) {
                launcher.moveSelection(1)
                event.accepted = true
            }
        }

        Item {
            id: resultsArea
            x: 20
            y: 92
            width: parent.width - 40
            height: 128
            clip: true

            ListView {
                id: resultList
                anchors.fill: parent
                orientation: ListView.Horizontal
                spacing: 10
                model: launcher.results
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                maximumFlickVelocity: 1800
                flickDeceleration: 2400

                delegate: Rectangle {
                    id: resultDelegate
                    width: 112
                    height: resultList.height
                    readonly property bool selected: index === launcher.selectedIndex
                    radius: 16
                    color: selected || cardMouse.containsMouse ? hoverColor : surfaceColor
                    border.color: selected || cardMouse.containsMouse ? accentColor : borderColor
                    border.width: selected || cardMouse.containsMouse ? 2 : 0

                    Behavior on color { ColorAnimation { duration: 100 } }
                    Behavior on border.color { ColorAnimation { duration: 100 } }

                    Item {
                        id: resultIconSlot
                        anchors.top: parent.top
                        anchors.topMargin: 14
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 58
                        height: 58

                        // terminal.png / unknown.png are our own Vamora
                        // icons, and anything whose .desktop file declares
                        // VamoraPackage=<anything> is a known-good, full-
                        // bleed square icon — all of those can be rounded
                        // directly. Everything else might not be square,
                        // so it gets an adaptive-icon-style backplate
                        // instead of being rounded (and possibly clipped)
                        // directly.
                        readonly property bool directRound: modelData.isCommand
                                || modelData.iconPath === ""
                                || !!modelData.directRound

                        // BGColor=#RRGGBB from the .desktop file, if any —
                        // falls back to white, same as the homescreen.
                        readonly property string effectiveBgColor:
                            (modelData.bgColor && modelData.bgColor !== "") ? modelData.bgColor : "#ffffff"

                        Rectangle {
                            id: adaptiveBg
                            anchors.fill: parent
                            radius: launcher.iconRadius(width)
                            color: resultIconSlot.effectiveBgColor
                            visible: !resultIconSlot.directRound
                        }

                        Image {
                            id: resultIcon
                            anchors.centerIn: parent
                            width: resultIconSlot.directRound ? parent.width : parent.width * 0.66
                            height: resultIconSlot.directRound ? parent.height : parent.height * 0.66
                            source: modelData.isCommand
                                    ? "qrc:/assets/terminal.png"
                                    : (modelData.iconPath !== "" ? modelData.iconPath : "qrc:/assets/unknown.png")
                            fillMode: Image.PreserveAspectFit
                            asynchronous: true
                            cache: true
                            // Direct-round icons are drawn through the
                            // OpacityMask below instead; non-direct-round
                            // ones just sit inset on the backplate as-is.
                            visible: !resultIconSlot.directRound
                        }

                        Rectangle {
                            id: resultIconMask
                            anchors.fill: parent
                            radius: launcher.iconRadius(width)
                            visible: false
                        }

                        OpacityMask {
                            anchors.fill: parent
                            source: resultIcon
                            maskSource: resultIconMask
                            visible: resultIconSlot.directRound
                        }
                    }

                    Text {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 13
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                        text: modelData.appName
                        color: textColor
                        font.family: fontMedium.name
                        font.pixelSize: 12
                        maximumLineCount: 1
                    }

                    MouseArea {
                        id: cardMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onEntered: launcher.selectedIndex = index
                        onClicked: launcher.launchResult(modelData)
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.NoButton
                    hoverEnabled: true
                    onWheel: function(wheel) {
                        var delta = wheel.angleDelta.x !== 0 ? wheel.angleDelta.x : wheel.angleDelta.y
                        // Shift + wheel is the conventional horizontal-scroll
                        // gesture. Vertical wheel is also mapped horizontally
                        // when no horizontal delta is supplied.
                        resultList.contentX = Math.max(0, Math.min(
                            resultList.contentWidth - resultList.width,
                            resultList.contentX - delta
                        ))
                        wheel.accepted = true
                    }
                }
            }

            Text {
                anchors.centerIn: parent
                visible: launcher.results.length === 0
                text: searchField.text.length === 0 ? "No applications found" : "No matching applications or commands"
                color: mutedTextColor
                font.family: fontRegular.name
                font.pixelSize: 13
            }
        }
    }

    Rectangle {
        id: errorPopup
        z: 3
        visible: launcher.errorVisible
        width: 360
        height: 156
        anchors.centerIn: parent
        radius: 18
        color: glass ? "transparent" : panelColor
        border.color: borderColor
        border.width: 1

        PanelGlass {
            anchors.fill: parent
            z: -1
            radius: 18
            target: errorPopup
        }
        Text {
            anchors.top: parent.top
            anchors.topMargin: 25
            anchors.left: parent.left
            anchors.right: parent.right
            horizontalAlignment: Text.AlignHCenter
            text: "Command does not exist"
            color: textColor
            font.family: fontSemiBold.name
            font.pixelSize: 16
        }

        Text {
            anchors.top: parent.top
            anchors.topMargin: 55
            anchors.left: parent.left
            anchors.right: parent.right
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideMiddle
            text: launcher.failedCommand.length > 0 ? "“" + launcher.failedCommand + "”" : "Enter a command to run"
            color: mutedTextColor
            font.family: fontRegular.name
            font.pixelSize: 13
        }

        Button {
            width: 76
            height: 32
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 18
            anchors.horizontalCenter: parent.horizontalCenter
            text: "OK"
            onClicked: {
                launcher.errorVisible = false
                searchField.forceActiveFocus()
            }

            contentItem: Text {
                text: parent.text
                color: accentTextColor
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                font.family: fontMedium.name
                font.pixelSize: 13
            }

            background: Rectangle {
                radius: 10
                color: parent.down ? mutedTextColor : accentColor
            }
        }
    }
}
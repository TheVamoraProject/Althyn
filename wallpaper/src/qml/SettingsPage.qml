import QtQuick

// Wallpaper settings page for the showcase. The controls are generated from the
// wallpaper's own `params` definitions, so any wallpaper gets a working page.
Item {
    id: page
    property var backend
    property var host
    property color fg: "#0a2f4d"
    property real u: 4
    property bool dark: false
    signal applied

    property var lib: []
    function refreshLib() { try { lib = JSON.parse(backend.libraryJson()) } catch (e) { lib = [] } }
    Component.onCompleted: refreshLib()
    Connections { target: backend; function onRevisionChanged() { page.refreshLib() } }

    Rectangle { anchors.fill: parent; color: page.dark ? "#a0000000" : "#b3ffffff"; opacity: 1 }

    Flickable {
        anchors.fill: parent
        contentHeight: col.height + page.u * 30
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: col
            x: page.width * 0.08; y: page.height * 0.07; width: page.width * 0.84; spacing: page.u * 1.6

            Text { text: "Wallpaper"; color: page.fg; font.pixelSize: page.u * 6; font.weight: Font.ExtraBold }
            Text { text: page.backend.name + "  \u00b7  " + page.backend.kind; color: Qt.alpha(page.fg, 0.6); font.pixelSize: page.u * 2.8 }

            component Label: Text { color: Qt.alpha(page.fg, 0.55); font.pixelSize: page.u * 2.3; font.bold: true; font.letterSpacing: page.u * 0.4; topPadding: page.u * 2.5 }
            component Pill: Rectangle {
                property alias text: t.text
                property bool on: false
                signal clicked
                height: page.u * 7; width: t.implicitWidth + page.u * 6; radius: height * 0.4
                color: on ? (page.dark ? "#eaf2f7" : "#0a2f4d") : (page.dark ? "#30ffffff" : "#70ffffff")
                Text { id: t; anchors.centerIn: parent; color: parent.on ? (page.dark ? "#0a2f4d" : "white") : page.fg; font.bold: true; font.pixelSize: page.u * 2.6 }
                MouseArea { anchors.fill: parent; onClicked: parent.clicked() }
            }

            Label { text: "MODE" }
            Row { spacing: page.u * 2
                Pill { text: "Light"; on: !page.dark; onClicked: page.backend.setModePref("light") }
                Pill { text: "Dark"; on: page.dark; onClicked: page.backend.setModePref("dark") } }

            Repeater {
                model: page.host.paramDefs
                delegate: Column {
                    id: pd
                    required property var modelData
                    width: col.width; spacing: page.u * 1.4
                    readonly property var val: page.host.params[modelData.id]
                    Label { text: String(modelData.label || modelData.id).toUpperCase() }
                    Flow {
                        visible: modelData.type === "choice"; width: parent.width; spacing: page.u * 2.2
                        Repeater {
                            model: modelData.type === "choice" ? modelData.options : []
                            delegate: Item {
                                id: opt
                                required property var modelData
                                readonly property var sw: modelData.swatch || []
                                readonly property bool hasSwatch: modelData.swatch !== undefined
                                readonly property bool sel: pd.val === modelData.id
                                width: hasSwatch ? page.u * 11 : pillC.width; height: hasSwatch ? page.u * 11 : pillC.height
                                Rectangle {
                                    visible: parent.hasSwatch; anchors.fill: parent; radius: width / 2
                                    border.width: 3; border.color: parent.sel ? page.fg : "transparent"
                                    scale: parent.sel ? 1.08 : 1
                                    Behavior on scale { NumberAnimation { duration: 250; easing.type: Easing.OutBack } }
                                    gradient: Gradient { orientation: Gradient.Horizontal
                                        GradientStop { position: 0; color: opt.sw.length ? opt.sw[0] : page.backend.accent }
                                        GradientStop { position: 1; color: opt.sw.length ? opt.sw[1] : Qt.darker(page.backend.accent, 1.6) } }
                                }
                                Pill { id: pillC; visible: !parent.hasSwatch; text: modelData.label; on: parent.sel }
                                MouseArea { anchors.fill: parent; onClicked: page.backend.setParamValue(pd.modelData.id, modelData.id) }
                            }
                        }
                    }
                    Item {   // range slider
                        visible: modelData.type === "range"; width: parent.width; height: page.u * 7
                        readonly property real lo: modelData.min !== undefined ? modelData.min : 0
                        readonly property real hi: modelData.max !== undefined ? modelData.max : 1
                        Rectangle { y: parent.height / 2 - height / 2; width: parent.width; height: page.u * 1.2; radius: height / 2; color: Qt.alpha(page.fg, 0.2) }
                        Rectangle { y: parent.height / 2 - height / 2; width: knob.x + knob.width / 2; height: page.u * 1.2; radius: height / 2; color: page.fg }
                        Rectangle { id: knob; width: page.u * 5; height: width; radius: width / 2; color: page.fg; y: (parent.height - height) / 2
                            x: ((typeof pd.val === "number" ? pd.val : parent.lo) - parent.lo) / (parent.hi - parent.lo) * (parent.width - width) }
                        MouseArea { anchors.fill: parent
                            function setFrom(mx) { var f = Math.max(0, Math.min(1, (mx - knob.width / 2) / (width - knob.width)))
                                page.backend.setParamValue(pd.modelData.id, String(parent.lo + f * (parent.hi - parent.lo))) }
                            onPressed: (m) => setFrom(m.x); onPositionChanged: (m) => setFrom(m.x) }
                    }
                    Row { visible: modelData.type === "bool"; spacing: page.u * 2
                        Pill { text: "On"; on: pd.val === true; onClicked: page.backend.setParamValue(pd.modelData.id, "true") }
                        Pill { text: "Off"; on: pd.val === false; onClicked: page.backend.setParamValue(pd.modelData.id, "false") } }
                }
            }

            Label { text: "RENDERING" }
            Row { spacing: page.u * 2
                Pill { text: "Baked"; on: !page.backend.live; onClicked: page.backend.live = false }
                Pill { text: "Live"; on: page.backend.live; onClicked: page.backend.live = true } }

            Label { text: "INSTALLED WALLPAPERS" }
            Flow { width: parent.width; spacing: page.u * 2
                Repeater {
                    model: page.lib
                    delegate: Pill { required property var modelData
                        text: (modelData.pack ? modelData.pack + " / " : "") + modelData.name; on: modelData.name === page.backend.name
                        onClicked: page.backend.applyId(modelData.id) } }
            }
        }
    }
}

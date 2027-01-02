import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    property string rowLabel:    ""
    property string rowSub:      ""
    property bool   on_:         false   // 'on' is reserved in QML
    property bool   isFirst:     false
    property bool   isLast:      false
    property real   groupRadius: 14

    signal toggled(bool val)

    readonly property var appWindow: ApplicationWindow.window
    readonly property bool dark: !(appWindow && appWindow.darkTheme === false)
    readonly property color divColor: dark ? "#27272a" : "#e4e4e7"
    readonly property color hoverColor: dark ? "#202023" : "#f7f7f8"
    readonly property color primaryText: dark ? "#f4f4f5" : "#18181b"
    readonly property color secondaryText: dark ? "#a1a1aa" : "#52525b"
    readonly property color accent: appWindow && appWindow.accentColor !== undefined ? appWindow.accentColor : "#7dd3fc"
    readonly property bool animationsOn: !appWindow || appWindow.wmAnimations !== false
    readonly property bool interactive: enabled

    height: Math.max(rowSub.length > 0 ? 66 : 54, rowContent.implicitHeight + 24)
    color: enabled && rowMouse.containsMouse ? hoverColor : "transparent"
    Behavior on color { ColorAnimation { duration: animationsOn ? 100 : 0 } }
    topLeftRadius:     isFirst ? groupRadius : 0
    topRightRadius:    isFirst ? groupRadius : 0
    bottomLeftRadius:  isLast  ? groupRadius : 0
    bottomRightRadius: isLast  ? groupRadius : 0

    activeFocusOnTab: enabled
    Accessible.role: Accessible.CheckBox
    Accessible.name: rowLabel
    Accessible.description: rowSub
    Accessible.checkable: true
    Accessible.checked: on_
    Accessible.onPressAction: root.activate()
    Accessible.onToggleAction: root.activate()

    function activate() {
        if (!enabled)
            return
        root.toggled(!root.on_)
    }

    Rectangle {
        visible: !isFirst
        anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
        height: 1; color: root.divColor
    }

    RowLayout {
        id: rowContent
        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
        spacing: 12
        // Disabled rows (features with no backend yet) read as unavailable.
        opacity: root.enabled ? 1 : 0.45

        ColumnLayout {
            Layout.fillWidth: true; spacing: 2
            Text {
                text: root.rowLabel
                color: root.primaryText; font.pixelSize: 14
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
            Text {
                text: root.rowSub; color: root.secondaryText
                font.pixelSize: 12; wrapMode: Text.WordWrap
                visible: text.length > 0
                Layout.fillWidth: true
            }
        }

        // Toggle pill
        Rectangle {
            id: pill
            width: 48; height: 26; radius: 13
            color: root.on_ ? root.accent : (root.dark ? "#3f3f46" : "#d4d4d8")
            Behavior on color { ColorAnimation { duration: root.animationsOn ? 160 : 0 } }

            Rectangle {
                id: knob
                width: 20; height: 20; radius: 10; color: "#ffffff"
                anchors.verticalCenter: parent.verticalCenter
                x: root.on_ ? parent.width - width - 3 : 3
                Behavior on x { NumberAnimation { duration: root.animationsOn ? 160 : 0; easing.type: Easing.OutCubic } }
                layer.enabled: true
            }
        }
    }

    // One hit region for the whole row: the switch is easier to hit with a
    // finger or pointer, and the row reads as a single control to the keyboard.
    MouseArea {
        id: rowMouse
        anchors.fill: parent
        enabled: root.enabled
        hoverEnabled: root.enabled
        cursorShape: root.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: {
            if (appWindow && typeof appWindow.clearItemFocus === "function")
                appWindow.clearItemFocus()
            root.activate()
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: 2
        z: 3
        color: "transparent"
        topLeftRadius: Math.max(0, root.topLeftRadius - 2)
        topRightRadius: Math.max(0, root.topRightRadius - 2)
        bottomLeftRadius: Math.max(0, root.bottomLeftRadius - 2)
        bottomRightRadius: Math.max(0, root.bottomRightRadius - 2)
        border.width: 2
        border.color: root.accent
        visible: root.activeFocus
    }

    Keys.onReturnPressed: function(event) {
        root.activate()
        event.accepted = true
    }
    Keys.onEnterPressed: function(event) {
        root.activate()
        event.accepted = true
    }
    Keys.onSpacePressed: function(event) {
        root.activate()
        event.accepted = true
    }
}

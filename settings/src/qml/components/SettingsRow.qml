import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt5Compat.GraphicalEffects

Rectangle {
    id: root
    property string rowLabel:    ""
    property string rowValue:    ""
    property string rowIcon:     ""
    property bool   tappable:    false
    property bool   expanded:    false
    property bool   isFirst:     false
    property bool   isLast:      false
    property real   groupRadius: 14
    property alias  trailing:    trailSlot.data

    signal tapped

    readonly property var appWindow: ApplicationWindow.window
    readonly property bool dark: !(appWindow && appWindow.darkTheme === false)
    readonly property color surfaceHover: dark ? "#27272a" : "#f4f4f5"
    readonly property color dividerColor: dark ? "#27272a" : "#e4e4e7"
    readonly property color primaryText: dark ? "#f4f4f5" : "#18181b"
    readonly property color secondaryText: dark ? "#a1a1aa" : "#52525b"
    readonly property color chevronColor: dark ? "#71717a" : "#71717a"
    readonly property color focusColor: appWindow && appWindow.accentColor !== undefined
                                        ? appWindow.accentColor : "#7dd3fc"
    readonly property bool animationsOn: !appWindow || appWindow.wmAnimations !== false

    height: 52
    color: hov && tappable ? root.surfaceHover : "transparent"
    Behavior on color { ColorAnimation { duration: root.animationsOn ? 100 : 0 } }

    // Match the rounded corners of the parent card group so the hover
    // fill doesn't show square corners poking out of a rounded container.
    topLeftRadius:     isFirst ? groupRadius : 0
    topRightRadius:    isFirst ? groupRadius : 0
    bottomLeftRadius:  isLast  ? groupRadius : 0
    bottomRightRadius: isLast  ? groupRadius : 0

    activeFocusOnTab: tappable && enabled
    Accessible.role: tappable && enabled ? Accessible.Button : Accessible.StaticText
    Accessible.name: rowLabel + (rowValue.length > 0 ? ", " + rowValue : "")
    Accessible.description: tappable
        ? (expanded ? "Expanded" : "Opens details")
        : ""
    Accessible.onPressAction: if (tappable && enabled) root.activate()

    function activate() {
        if (!tappable || !enabled)
            return
        root.tapped()
    }

    property bool hov: false

    Rectangle {
        visible: !isFirst
        anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
        height: 1; color: root.dividerColor
    }

    RowLayout {
        anchors { fill: parent; leftMargin: 16; rightMargin: 14 }
        spacing: 8
        // Disabled rows (features with no backend yet) read as unavailable.
        opacity: root.enabled ? 1 : 0.45

        Item {
            Layout.preferredWidth: root.rowIcon.length > 0 ? 24 : 0
            Layout.preferredHeight: 24
            visible: root.rowIcon.length > 0

            Image {
                id: rowIconSource
                anchors.fill: parent
                source: root.rowIcon.length > 0 ? "../assets/icons/" + root.rowIcon + ".svg" : ""
                sourceSize: Qt.size(48, 48)
                smooth: true
                visible: false
            }

            ColorOverlay {
                anchors.fill: rowIconSource
                source: rowIconSource
                color: root.dark ? "#e4e4e7" : "#303640"
            }
        }

        Text {
            text: root.rowLabel
            color: root.primaryText; font.pixelSize: 14
            Layout.fillWidth: true
            elide: Text.ElideRight
        }

        Text {
            text: root.rowValue
            color: root.secondaryText; font.pixelSize: 13
            visible: text.length > 0
            elide: Text.ElideRight
            Layout.maximumWidth: appWindow && appWindow.isMobile ? 112 : 200
        }

        Item { id: trailSlot; visible: children.length > 0 }

        Text {
            id: chevron
            text: "›"
            font.pixelSize: 18
            color: root.chevronColor
            visible: root.tappable
            rotation: root.expanded ? 90 : 0
            Behavior on rotation { NumberAnimation { duration: root.animationsOn ? 140 : 0; easing.type: Easing.OutCubic } }
        }
    }

    // Keyboard focus ring, inset so it follows the card's rounded corners.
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
        border.color: root.focusColor
        visible: root.activeFocus
    }

    MouseArea {
        id: rowMouse
        anchors.fill: parent
        enabled: root.tappable && root.enabled
        hoverEnabled: root.tappable
        cursorShape: root.tappable ? Qt.PointingHandCursor : Qt.ArrowCursor
        onEntered: root.hov = true
        onExited: root.hov = false
        onClicked: {
            if (appWindow && typeof appWindow.clearItemFocus === "function")
                appWindow.clearItemFocus()
            root.activate()
        }
    }

    Keys.onReturnPressed: function(event) {
        if (root.tappable) {
            root.tapped()
            event.accepted = true
        }
    }
    Keys.onEnterPressed: function(event) {
        if (root.tappable) {
            root.tapped()
            event.accepted = true
        }
    }
    Keys.onSpacePressed: function(event) {
        if (root.tappable) {
            root.tapped()
            event.accepted = true
        }
    }
}

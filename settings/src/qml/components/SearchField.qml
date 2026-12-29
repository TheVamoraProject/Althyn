import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt5Compat.GraphicalEffects

// Shared search pill used by Settings, Apps, Help and Application Settings.
// One look, one keyboard contract: Tab reaches the field and its clear button,
// Escape clears (or leaves the field), and the placeholder stays visible until
// something is typed instead of disappearing on focus.
Rectangle {
    id: root

    property string text: ""
    property string placeholder: "Search"
    property color fillColor: appWindow ? appWindow.bgCard : "#27272a"
    property color borderColor: appWindow ? appWindow.borderColor : "#3f3f46"
    property color textColor: appWindow ? appWindow.txtPrimary : "#f4f4f5"
    property color placeholderColor: appWindow ? appWindow.txtMuted : "#94949c"
    property color iconColor: placeholderColor
    property color focusColor: appWindow && appWindow.accentColor !== undefined ? appWindow.accentColor : "#7dd3fc"

    signal accepted()
    signal cleared()
    signal navigateDown()
    signal navigateUp()

    readonly property var appWindow: ApplicationWindow.window
    readonly property bool hasText: text.length > 0
    readonly property bool hovered: pillMouse.containsMouse
    readonly property bool animationsOn: !appWindow || appWindow.wmAnimations !== false

    function focusInput() {
        input.forceActiveFocus()
        if (input.text.length > 0)
            input.selectAll()
    }

    function clear() {
        if (text.length === 0)
            return
        text = ""
        cleared()
    }

    implicitHeight: 44
    radius: height / 2
    color: fillColor
    border.width: input.activeFocus ? 2 : 1
    border.color: input.activeFocus ? focusColor : borderColor

    Behavior on border.width { NumberAnimation { duration: root.animationsOn ? 100 : 0 } }
    Behavior on border.color { ColorAnimation { duration: root.animationsOn ? 120 : 0 } }

    onTextChanged: {
        if (input.text !== text)
            input.text = text
    }

    MouseArea {
        id: pillMouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton
        cursorShape: Qt.IBeamCursor
        onClicked: root.focusInput()
    }

    RowLayout {
        anchors { fill: parent; leftMargin: 15; rightMargin: 9 }
        spacing: 8

        Item {
            Layout.preferredWidth: 16
            Layout.preferredHeight: 16
            Layout.alignment: Qt.AlignVCenter

            Image {
                id: searchIcon
                anchors.fill: parent
                source: "../assets/icons/search.svg"
                sourceSize: Qt.size(32, 32)
                fillMode: Image.PreserveAspectFit
                smooth: true
                visible: false
            }
            ColorOverlay {
                anchors.fill: searchIcon
                source: searchIcon
                color: root.iconColor
            }
        }

        TextField {
            id: input
            Layout.fillWidth: true
            Layout.fillHeight: true
            text: root.text
            placeholderText: root.placeholder
            placeholderTextColor: root.placeholderColor
            color: root.textColor
            selectionColor: root.focusColor
            selectedTextColor: "#ffffff"
            font.pixelSize: 13
            selectByMouse: true
            background: Item {}
            leftPadding: 0
            rightPadding: 0
            topPadding: 0
            bottomPadding: 0
            verticalAlignment: TextInput.AlignVCenter

            activeFocusOnTab: true
            Accessible.role: Accessible.EditableText
            Accessible.name: root.placeholder
            Accessible.description: root.hasText ? "Current search: " + root.text : ""
            Accessible.searchEdit: true
            Accessible.onPressAction: input.forceActiveFocus()

            onTextChanged: {
                if (text !== root.text)
                    root.text = text
            }
            onAccepted: root.accepted()
            Keys.onEscapePressed: function(event) {
                if (root.hasText) {
                    root.clear()
                } else {
                    input.focus = false
                }
                event.accepted = true
            }
            Keys.onDownPressed: function(event) {
                root.navigateDown()
                event.accepted = true
            }
            Keys.onUpPressed: function(event) {
                root.navigateUp()
                event.accepted = true
            }
        }

        // Clear button. It keeps a full-height hit region even though the
        // visible circle is only 24 px, matching the touch target guidance.
        Item {
            id: clearButton
            visible: root.hasText
            Layout.preferredWidth: visible ? 34 : 0
            Layout.preferredHeight: 44
            Layout.alignment: Qt.AlignVCenter

            activeFocusOnTab: visible
            Accessible.role: Accessible.Button
            Accessible.name: "Clear search"
            Accessible.description: "Remove the text from the search field"
            Accessible.onPressAction: {
                root.clear()
                input.forceActiveFocus()
            }

            Rectangle {
                anchors.centerIn: parent
                width: 24
                height: 24
                radius: 12
                color: Qt.rgba(root.iconColor.r, root.iconColor.g, root.iconColor.b,
                               clearMouse.containsMouse ? 0.24 : 0.14)
                border.width: clearButton.activeFocus ? 2 : 0
                border.color: root.focusColor

                Image {
                    id: clearIcon
                    anchors.centerIn: parent
                    width: 12
                    height: 12
                    source: "../assets/icons/close.svg"
                    sourceSize: Qt.size(24, 24)
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                    visible: false
                }
                ColorOverlay {
                    anchors.fill: clearIcon
                    source: clearIcon
                    color: root.iconColor
                }
            }

            MouseArea {
                id: clearMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    root.clear()
                    input.forceActiveFocus()
                }
            }

            Keys.onReturnPressed: function(event) {
                root.clear()
                input.forceActiveFocus()
                event.accepted = true
            }
            Keys.onEnterPressed: function(event) {
                root.clear()
                input.forceActiveFocus()
                event.accepted = true
            }
            Keys.onSpacePressed: function(event) {
                root.clear()
                input.forceActiveFocus()
                event.accepted = true
            }
        }
    }
}

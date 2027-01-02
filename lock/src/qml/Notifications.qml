import QtQuick

// What arrived since the screen locked, newest first, stacked up from the
// bottom. A tap picks a card to open after unlocking; swipes go through.
ListView {
    id: list
    property string json          // Auth.notifications()
    property real since: 0        // Unix seconds
    property real maxHeight: 0
    signal picked(int id)

    height: Math.max(0, Math.min(contentHeight, maxHeight))
    spacing: 8
    clip: true
    // only a list too long to fit takes drags away from swipe-to-unlock
    interactive: contentHeight > height
    boundsBehavior: Flickable.StopAtBounds

    onJsonChanged: {
        var all = []
        try { all = JSON.parse(json) } catch (e) { }
        model = all.filter(n => n.time >= since)
    }

    delegate: Rectangle {
        id: card
        required property var modelData
        width: list.width
        height: Math.max(64, words.implicitHeight + 22)
        radius: 18
        // 80 % opaque so white text stays readable over bright wallpapers.
        color: "#cc1c1c1e"
        Accessible.role: Accessible.Button
        Accessible.name: (modelData.summary || modelData.app) + (modelData.body ? ", " + modelData.body : "")

        // passive: the swipe-to-unlock area underneath still gets the press
        TapHandler { onTapped: list.picked(card.modelData.id) }

        Rectangle {
            id: badge
            anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
            width: 38; height: 38; radius: 10
            color: picture.status === Image.Ready ? "transparent" : "#33ffffff"
            Text {
                anchors.centerIn: parent
                visible: picture.status !== Image.Ready
                text: card.modelData.app.charAt(0).toUpperCase()
                color: "white"
                font { family: "Instrument Sans"; pixelSize: 17; weight: Font.DemiBold }
            }
            Image {
                id: picture
                anchors.fill: parent
                source: card.modelData.icon ? "file://" + card.modelData.icon : ""
                sourceSize: Qt.size(96, 96)
                fillMode: Image.PreserveAspectFit
            }
        }
        Column {
            id: words
            anchors { left: badge.right; leftMargin: 10; right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
            spacing: 1
            Item {
                width: parent.width
                height: title.implicitHeight
                Line { id: title; anchors { left: parent.left; right: time.left; rightMargin: 8 }
                    text: card.modelData.summary || card.modelData.app; font.weight: Font.DemiBold }
                Line { id: time; anchors.right: parent.right; text: Qt.formatTime(new Date(card.modelData.time * 1000), "hh:mm"); opacity: 0.8; font.pixelSize: 12 }
            }
            Line {
                width: parent.width
                visible: text !== ""
                text: card.modelData.body
                wrapMode: Text.Wrap
                maximumLineCount: 2
            }
        }
    }

    component Line: Text {
        color: "white"
        elide: Text.ElideRight
        textFormat: Text.PlainText
        font { family: "Instrument Sans"; pixelSize: 14 }
    }
}

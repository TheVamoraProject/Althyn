import QtQuick
import Qt5Compat.GraphicalEffects

// The right side of the status bar (without the tray), for show only:
// there is no control center on a locked screen. Like the real bar, the icons
// turn dark over a bright wallpaper.
Item {
    id: bar
    property string line    // Auth.status()
    readonly property var v: line.split(" ").map(Number)
    readonly property bool ready: v.length === 11
    readonly property bool wifiOn: ready && v[0] === 1
    readonly property int wifiBars: ready ? v[1] : 0
    readonly property bool bluetoothOn: ready && v[2] === 1
    readonly property bool batPresent: ready && v[3] === 1
    readonly property int batPercent: ready ? v[4] : 0
    readonly property bool batCharging: ready && v[5] === 1
    readonly property int batType: ready ? v[6] : 1    // 1 % beside, 2 % inside, 3 no %
    readonly property int volLevel: ready ? v[7] : 100
    readonly property bool volMuted: ready && v[8] === 1
    readonly property int iconSize: 17
    property string wallpaper    // url of the picture behind the bar
    property bool blurred: false // unlock page: always dimmed, so light icons
    property real luma: 0
    readonly property bool darkInk: !blurred && luma > 0.58
    readonly property color ink: darkInk ? "#18181b" : "#f4f4f5"
    readonly property color faint: darkInk ? "#9918181b" : "#99f4f4f5"

    // brightness of the part of the picture under the icons (cropped to fill)
    Canvas {
        id: sampler
        width: 8; height: 4
        opacity: 0.01
        renderStrategy: Canvas.Immediate
        readonly property string url: bar.wallpaper
        readonly property real screenW: bar.parent ? bar.parent.width : 0
        function fetch() { if (url) { if (isImageLoaded(url)) requestPaint(); else loadImage(url) } }
        onUrlChanged: fetch()
        onAvailableChanged: if (available) fetch()
        onImageLoaded: requestPaint()
        onScreenWChanged: requestPaint()
        onPaint: {
            if (!url || !isImageLoaded(url) || !screenW) return
            const ctx = getContext("2d"), img = ctx.createImageData(url)
            const s = Math.max(screenW / img.width, bar.parent.height / img.height)
            const left = (img.width * s - screenW) / 2, top = (img.height * s - bar.parent.height) / 2
            ctx.drawImage(url, (left + screenW - bar.width) / s, top / s, bar.width / s, bar.height / s, 0, 0, 8, 4)
            const px = ctx.getImageData(0, 0, 8, 4).data
            let sum = 0
            for (let i = 0; i + 3 < px.length; i += 4) sum += 0.299 * px[i] + 0.587 * px[i + 1] + 0.114 * px[i + 2]
            // the lock screen lays 20 % black over its wallpaper
            bar.luma = sum / (px.length / 4) / 255 * 0.8
        }
    }

    height: ready ? v[9] : 30
    width: icons.width + 4 + (ready ? v[10] : 8)

    // taps stop here: nothing opens, and they don't count as "unlock"
    MouseArea { anchors.fill: parent }

    Row {
        id: icons
        visible: bar.ready
        anchors { right: parent.right; rightMargin: bar.ready ? bar.v[10] + 4 : 12; verticalCenter: parent.verticalCenter }
        spacing: 7

        Icon { name: (bar.volMuted || bar.volLevel <= 0) ? "volume-x" : bar.volLevel < 50 ? "volume-1" : "volume-2" }
        Icon { visible: bar.bluetoothOn; name: "bluetooth" }
        Icon {
            visible: bar.wifiOn
            name: bar.wifiBars >= 4 ? "wifi" : bar.wifiBars === 3 ? "wifi-high" : bar.wifiBars >= 1 ? "wifi-low" : "wifi-zero"
        }

        Row {
            visible: bar.batPresent
            spacing: 4
            height: bar.iconSize
            readonly property color levelColor: bar.batCharging ? "#34d399" : bar.batPercent <= 20 ? "#ef4444" : bar.ink

            Text {
                visible: bar.batType === 1
                height: bar.iconSize
                verticalAlignment: Text.AlignVCenter
                text: bar.batPercent + "%"
                color: bar.ink
                font { family: "Instrument Sans"; pixelSize: 12; weight: Font.DemiBold }
            }
            Item {
                width: bar.batType === 2 ? 32 : 28
                height: bar.iconSize

                Rectangle {
                    id: body
                    readonly property bool inside: bar.batType === 2
                    y: (parent.height - height) / 2
                    width: inside ? 28 : 24
                    height: inside ? 15 : 12
                    radius: inside ? 5 : 4
                    color: "transparent"
                    border { width: 1.5; color: bar.faint }

                    Rectangle {
                        x: 2; y: 2
                        height: parent.height - 4
                        width: Math.max(bar.batPercent > 0 ? 3 : 0, (parent.width - 4) * bar.batPercent / 100)
                        radius: 2
                        color: body.parent.parent.levelColor
                        opacity: body.inside ? 0.4 : 1
                    }
                    Row {
                        visible: body.inside
                        anchors.centerIn: parent
                        spacing: 1
                        Icon { visible: bar.batCharging; name: "bolt"; width: 7; height: 10; anchors.verticalCenter: parent.verticalCenter }
                        Text { text: bar.batPercent; color: bar.ink; font { family: "Instrument Sans"; pixelSize: 10; bold: true } }
                    }
                }
                Rectangle { x: body.width + 1; width: 2; height: 4; radius: 1; color: bar.faint; anchors.verticalCenter: body.verticalCenter }

                // charging bolt over the battery, with a dark rim so it reads on the fill
                Item {
                    visible: bar.batCharging && !body.inside
                    width: 16; height: 18
                    x: body.x + (body.width - width) / 2
                    y: (parent.height - height) / 2
                    Icon { name: "bolt"; tint: bar.darkInk ? "#fafafa" : "#18181b"; width: 18; height: 20; anchors.centerIn: parent }
                    Icon { name: "bolt"; width: 15; height: 17; anchors.centerIn: parent }
                }
            }
        }
    }

    component Icon: Image {
        property string name
        property color tint: bar.ink
        width: bar.iconSize
        height: bar.iconSize
        sourceSize: Qt.size(40, 40)
        source: name ? "icons/status/" + name + ".svg" : ""
        layer.enabled: true
        layer.effect: ColorOverlay { color: tint }
    }
}

import QtQuick
import QtQuick.Controls
import Qt5Compat.GraphicalEffects
import dev.vamoraos.Files 1.0

// File-type icon in a rounded box. With `thumbnails` it shows a real preview:
//   images            → the image itself (Qt decoders)
//   video/audio/docs  → generated in the background (frame, cover art, page 1,
//                       embedded office thumbnail, system thumbnailers) and cached
//   text / code       → the first lines of the file
//   fonts             → an "Aa" specimen in that font
// Anything that can't be previewed keeps its icon.
Rectangle {
    id: g
    property var entry: null
    property int box: 40
    property bool thumbnails: false

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    readonly property color accent: win && win.accentColor !== undefined ? win.accentColor : "#7dd3fc"
    readonly property string kind: entry ? entry.kind : ""
    readonly property bool isFolder: kind === "folder"
    readonly property bool asyncKind: ["video", "audio", "document", "sheet"].indexOf(kind) >= 0
    readonly property bool snippetKind: kind === "text" || kind === "code"
    readonly property int thumbPx: box <= 64 ? 128 : 256
    property string thumbPath: ""
    property string snippet: ""
    readonly property bool covered: thumb.ready || (snippetKind && snippet !== "") || (kind === "font" && fl.status === FontLoader.Ready)

    width: box; height: box
    radius: Math.round(box * 0.35)
    color: isFolder ? "transparent" : (dark ? "#27272a" : "#f4f4f5")

    function refreshThumb() {
        thumbPath = ""
        snippet = ""
        if (!thumbnails || !entry || !win) return
        if (asyncKind) {
            var r = FileOps.cachedThumbnail(entry.path, thumbPx, 1)
            if (r === "") FileOps.requestThumbnail(entry.path, thumbPx, 1)
            else if (r !== "none") thumbPath = r
        } else if (snippetKind && entry.size > 0) {
            var t = JSON.parse(FileOps.readTextPreview(entry.path, 700))
            if (t.ok) snippet = t.text
        }
    }
    onEntryChanged: refreshThumb()
    onThumbnailsChanged: refreshThumb()
    onBoxChanged: refreshThumb()
    Component.onCompleted: refreshThumb()

    Connections {
        target: FileOps
        function onThumbnailReady(p, size, page, t) {
            if (g.entry && p === g.entry.path && size === g.thumbPx && page === 1 && t !== "") g.thumbPath = t
        }
    }

    FolderGlyph {
        visible: g.isFolder && !g.covered
        anchors.centerIn: parent
        entry: g.entry
        box: g.box
    }

    AppIcon {
        anchors.centerIn: parent
        visible: !g.covered && !g.isFolder
        name: g.entry && g.win ? g.win.entryIcon(g.entry) : "file"
        iconSize: Math.round(g.box * 0.5)
    }

    Image {
        id: thumb
        readonly property bool ready: status === Image.Ready
        anchors.fill: parent
        visible: ready
        source: {
            if (!g.thumbnails || !g.entry || !g.win) return ""
            if (g.kind === "image" && g.entry.size < 20000000) return g.win.fileUrl(g.entry.path)
            if (g.thumbPath !== "") return g.win.fileUrl(g.thumbPath)
            return ""
        }
        sourceSize: Qt.size(g.box * 2, g.box * 2)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: false
        layer.enabled: ready
        layer.effect: OpacityMask {
            maskSource: Rectangle { width: g.box; height: g.box; radius: g.radius }
        }
    }

    // video badge
    Rectangle {
        visible: g.kind === "video" && thumb.ready && g.box >= 32
        width: Math.max(14, g.box * 0.3); height: width; radius: width / 2
        anchors { right: parent.right; bottom: parent.bottom; rightMargin: 3; bottomMargin: 3 }
        color: "#99000000"
        AppIcon { anchors.centerIn: parent; name: "play"; iconSize: Math.round(parent.width * 0.55); tint: "#ffffff" }
    }

    // text / code: first lines, like a tiny page
    Item {
        anchors.fill: parent
        visible: g.snippetKind && g.snippet !== ""
        layer.enabled: visible
        layer.effect: OpacityMask {
            maskSource: Rectangle { width: g.box; height: g.box; radius: g.radius }
        }
        Rectangle { anchors.fill: parent; color: g.dark ? "#1c1c20" : "#ffffff" }
        Text {
            x: g.box * 0.13; y: g.box * 0.13
            width: g.box * 0.74; height: g.box * 0.74
            text: g.snippet
            textFormat: Text.PlainText
            wrapMode: Text.NoWrap
            clip: true
            maximumLineCount: 9
            font.family: "monospace"
            font.pixelSize: Math.max(4, Math.round(g.box * 0.1))
            color: g.dark ? "#a1a1aa" : "#52525b"
        }
    }

    // fonts: specimen
    FontLoader { id: fl; source: g.kind === "font" && g.thumbnails && g.entry && g.win ? g.win.fileUrl(g.entry.path) : "" }
    Text {
        anchors.centerIn: parent
        visible: g.kind === "font" && fl.status === FontLoader.Ready
        text: "Aa"
        font.family: fl.name
        font.pixelSize: Math.round(g.box * 0.46)
        color: g.dark ? "#f4f4f5" : "#18181b"
    }
}

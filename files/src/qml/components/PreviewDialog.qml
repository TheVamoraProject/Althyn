import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import dev.vamoraos.Files 1.0

// Quick look. Modes:
//   image    – any Qt-decodable image (animated GIF/WebP play)
//   text     – text / source code
//   poster   – video & audio (frame / cover art + metadata), office documents
//   pdf      – real page rendering with page navigation
//   archive  – listing of what's inside a zip / tar
//   font     – specimen
// Left/Right step through other files of the same kind in the folder.
SheetPopup {
    id: dlg
    sheetWidth: 760
    property var entry: null
    property string mode: "image"
    property string text: ""
    property string note: ""
    property int position: 0
    property int total: 0
    property string dims: ""
    property string meta: ""
    property string posterPath: ""
    property bool posterNone: false
    property int pdfPage: 1
    property int pdfPages: 1
    property string pageImg: ""
    property bool pageNone: false
    property var archiveEntries: []
    property string archiveNote: ""
    property var media: null
    signal openRequested(var entry)
    signal stepRequested(int delta)

    readonly property bool animated: entry !== null && ["gif", "webp", "apng", "mng"].indexOf(entry.ext) >= 0
    readonly property var activeImage: animated ? animImg : stillImg
    readonly property bool loading: mode === "image" && activeImage.status === Image.Loading
    readonly property bool failed: mode === "image" && activeImage.status === Image.Error
    readonly property string infoLine: {
        if (!entry) return ""
        var parts = []
        if (dims !== "") parts.push(dims)
        if (meta !== "") parts.push(meta)
        if (win) parts.push(win.kindLabel(entry))
        if (win) parts.push(win.formatSize(entry.size))
        if (total > 1) parts.push((position + 1) + " of " + total)
        return parts.join("  ·  ")
    }

    function fmtDuration(s) {
        s = Math.round(s)
        var h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60
        function p(n) { return n < 10 ? "0" + n : "" + n }
        return h > 0 ? h + ":" + p(m) + ":" + p(r) : m + ":" + p(r)
    }

    function requestPoster() {
        var r = FileOps.cachedThumbnail(entry.path, 512, 1)
        if (r === "") FileOps.requestThumbnail(entry.path, 512, 1)
        else if (r === "none") posterNone = true
        else posterPath = r
    }
    function requestPage() {
        pageImg = ""; pageNone = false
        var r = FileOps.cachedThumbnail(entry.path, 1000, pdfPage)
        if (r === "") FileOps.requestThumbnail(entry.path, 1000, pdfPage)
        else if (r === "none") pageNone = true
        else pageImg = r
    }
    function setPage(p) {
        if (mode !== "pdf") return
        pdfPage = Math.max(1, Math.min(pdfPages, p))
        requestPage()
    }

    function show(e, index, count) {
        entry = e
        title = e.name
        position = index === undefined ? 0 : index
        total = count === undefined ? 1 : count
        text = ""; note = ""; dims = ""; meta = ""; posterPath = ""; posterNone = false
        pageImg = ""; pageNone = false; archiveEntries = []; archiveNote = ""; media = null
        var k = e.kind
        if (k === "image") {
            mode = "image"
            var d = JSON.parse(FileOps.imageSize(e.path))
            if (d.ok) dims = d.width + " × " + d.height
        } else if (k === "text" || k === "code") {
            mode = "text"
            var r = JSON.parse(FileOps.readTextPreview(e.path, 65536))
            if (r.ok) { text = r.text; note = r.truncated ? "Showing the first 64 KB" : "" }
            else note = r.error
        } else if (k === "video" || k === "audio") {
            mode = "poster"
            var m = JSON.parse(FileOps.mediaInfo(e.path))
            if (m.ok) {
                media = m
                var parts = []
                if (m.hasVideo && m.width > 0) parts.push(m.width + " × " + m.height)
                if (m.duration > 0) parts.push(fmtDuration(m.duration))
                if (m.hasVideo && m.vcodec) parts.push(m.vcodec.toUpperCase())
                else if (m.acodec) parts.push(m.acodec.toUpperCase())
                if (k === "audio" && m.title) parts.unshift(m.title + (m.artist ? " — " + m.artist : ""))
                meta = parts.join(" · ")
            }
            requestPoster()
        } else if (e.ext === "pdf") {
            mode = "pdf"
            var pg = JSON.parse(FileOps.pdfPages(e.path))
            pdfPages = pg.ok ? pg.pages : 1
            pdfPage = 1
            requestPage()
        } else if (k === "document" || k === "sheet") {
            mode = "poster"
            requestPoster()
        } else if (k === "archive") {
            mode = "archive"
            var a = JSON.parse(FileOps.archiveList(e.path))
            if (a.ok) {
                archiveEntries = a.entries
                archiveNote = a.truncated ? "Showing the first " + a.entries.length + " of " + a.total + " items" : a.total + " items"
            } else archiveNote = a.error
        } else if (k === "font") {
            mode = "font"
        } else {
            mode = "poster"; posterNone = true
        }
        if (!opened) open()
        keySink.forceActiveFocus()
    }

    Connections {
        target: FileOps
        function onThumbnailReady(p, size, page, t) {
            if (!dlg.entry || p !== dlg.entry.path) return
            if (dlg.mode === "poster" && size === 512 && page === 1) {
                if (t !== "") dlg.posterPath = t; else dlg.posterNone = true
            } else if (dlg.mode === "pdf" && size === 1000 && page === dlg.pdfPage) {
                if (t !== "") dlg.pageImg = t; else dlg.pageNone = true
            }
        }
    }

    Item {
        id: keySink
        Layout.preferredWidth: 0
        Layout.preferredHeight: 0
        focus: true
        Keys.onLeftPressed: dlg.stepRequested(-1)
        Keys.onRightPressed: dlg.stepRequested(1)
        Keys.onUpPressed: dlg.setPage(dlg.pdfPage - 1)
        Keys.onDownPressed: dlg.setPage(dlg.pdfPage + 1)
        Keys.onPressed: function(ev) {
            if (ev.key === Qt.Key_PageUp) { dlg.setPage(dlg.pdfPage - 1); ev.accepted = true }
            else if (ev.key === Qt.Key_PageDown) { dlg.setPage(dlg.pdfPage + 1); ev.accepted = true }
        }
    }

    Rectangle {
        id: frame
        Layout.fillWidth: true
        Layout.preferredHeight: Math.max(220, Math.min(440, (dlg.win ? dlg.win.height : 600) - 260))
        radius: 16
        color: dlg.dark ? "#000000" : "#fafafa"
        border.width: 1
        border.color: dlg.dark ? "#27272a" : "#e4e4e7"
        clip: true

        // ── image ──
        Image {
            id: stillImg
            anchors { fill: parent; margins: 8 }
            visible: dlg.mode === "image" && !dlg.animated && status === Image.Ready
            source: dlg.mode === "image" && !dlg.animated && dlg.entry && dlg.win ? dlg.win.fileUrl(dlg.entry.path) : ""
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            autoTransform: true
            sourceSize: Qt.size(2048, 2048)
        }
        AnimatedImage {
            id: animImg
            anchors { fill: parent; margins: 8 }
            visible: dlg.mode === "image" && dlg.animated && status === Image.Ready
            source: dlg.mode === "image" && dlg.animated && dlg.entry && dlg.win ? dlg.win.fileUrl(dlg.entry.path) : ""
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            playing: visible
        }

        // ── poster (video / audio / documents) ──
        Image {
            id: posterImg
            anchors { fill: parent; margins: 8 }
            visible: dlg.mode === "poster" && dlg.posterPath !== "" && status === Image.Ready
            source: dlg.posterPath !== "" && dlg.win ? dlg.win.fileUrl(dlg.posterPath) : ""
            fillMode: Image.PreserveAspectFit
            asynchronous: true
        }
        Rectangle {
            visible: posterImg.visible && dlg.entry !== null && dlg.entry.kind === "video"
            anchors.centerIn: parent
            width: 64; height: 64; radius: 32
            color: "#99000000"
            AppIcon { anchors.centerIn: parent; name: "play"; iconSize: 26; tint: "#ffffff" }
        }
        Column {
            anchors.centerIn: parent
            visible: dlg.mode === "poster" && dlg.posterNone
            spacing: 6
            width: parent.width - 128
            IconGlyph {
                anchors.horizontalCenter: parent.horizontalCenter
                glyph: dlg.entry && dlg.win ? dlg.win.entryIcon(dlg.entry) : "file"
                width: 56; height: 56; radius: 18
            }
            Text {
                visible: dlg.media !== null && dlg.media.title !== null
                width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                text: dlg.media && dlg.media.title ? dlg.media.title : ""
                color: dlg.dark ? "#f4f4f5" : "#18181b"; font { pixelSize: 15; weight: Font.DemiBold }
            }
            Text {
                visible: dlg.media !== null && (dlg.media.artist !== null || dlg.media.album !== null)
                width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                text: dlg.media ? [dlg.media.artist, dlg.media.album].filter(function(x) { return x }).join(" — ") : ""
                color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 12
            }
            Text {
                width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                text: "No preview image for this file"
                color: dlg.dark ? "#71717a" : "#a1a1aa"; font.pixelSize: 12
            }
        }

        // ── pdf ──
        Image {
            id: pdfImg
            anchors { fill: parent; margins: 8 }
            visible: dlg.mode === "pdf" && dlg.pageImg !== "" && status === Image.Ready
            source: dlg.pageImg !== "" && dlg.win ? dlg.win.fileUrl(dlg.pageImg) : ""
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            cache: false
        }
        Text {
            anchors.centerIn: parent
            visible: dlg.mode === "pdf" && dlg.pageImg === "" && !dlg.pageNone
            text: "Rendering page…"
            color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 13
        }
        Text {
            anchors.centerIn: parent
            visible: dlg.mode === "pdf" && dlg.pageNone
            text: "Can't render this PDF here (poppler's pdftoppm is needed)"
            color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 13
        }

        // ── archive ──
        ListView {
            anchors { fill: parent; margins: 12 }
            visible: dlg.mode === "archive" && dlg.archiveEntries.length > 0
            model: dlg.mode === "archive" ? dlg.archiveEntries : []
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ThinScrollBar {}
            delegate: Item {
                id: ar
                required property var modelData
                width: ListView.view.width
                height: 26
                Row {
                    anchors { left: parent.left; right: sz.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    spacing: 8
                    FolderGlyph {
                        visible: ar.modelData.isDir === true
                        anchors.verticalCenter: parent.verticalCenter
                        box: 18
                        entry: ({ kind: "folder", name: ar.modelData.name || "", path: "", dir: "" })
                    }
                    AppIcon {
                        visible: ar.modelData.isDir !== true
                        name: "file"; iconSize: 14; opacity: 0.7
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Text {
                        text: ar.modelData.name
                        color: dlg.dark ? "#e4e4e7" : "#27272a"; font.pixelSize: 12
                        elide: Text.ElideMiddle; width: parent.width - 24
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
                Text {
                    id: sz
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    text: ar.modelData.isDir ? "" : (dlg.win ? dlg.win.formatSize(ar.modelData.size) : "")
                    color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 11
                }
            }
        }
        Text {
            anchors.centerIn: parent
            visible: dlg.mode === "archive" && dlg.archiveEntries.length === 0
            text: dlg.archiveNote !== "" ? dlg.archiveNote : "Empty archive"
            color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 13
        }

        // ── font ──
        FontLoader { id: specimenFont; source: dlg.mode === "font" && dlg.entry && dlg.win ? dlg.win.fileUrl(dlg.entry.path) : "" }
        Column {
            anchors { fill: parent; margins: 24 }
            visible: dlg.mode === "font" && specimenFont.status === FontLoader.Ready
            spacing: 10
            Text { text: "Aa Bb Cc 123"; font.family: specimenFont.name; font.pixelSize: 44; color: dlg.dark ? "#f4f4f5" : "#18181b"; elide: Text.ElideRight; width: parent.width }
            Text { text: "The quick brown fox jumps over the lazy dog"; font.family: specimenFont.name; font.pixelSize: 22; color: dlg.dark ? "#e4e4e7" : "#27272a"; wrapMode: Text.WordWrap; width: parent.width }
            Text { text: "ABCDEFGHIJKLMNOPQRSTUVWXYZ\nabcdefghijklmnopqrstuvwxyz\n0123456789 !?@#$%&"; font.family: specimenFont.name; font.pixelSize: 15; color: dlg.dark ? "#a1a1aa" : "#52525b"; width: parent.width }
        }

        // ── failures / loading for images ──
        Column {
            anchors.centerIn: parent
            visible: dlg.failed
            spacing: 8
            width: parent.width - 128
            IconGlyph { anchors.horizontalCenter: parent.horizontalCenter; glyph: "image"; width: 48; height: 48; radius: 16 }
            Text {
                width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                text: "This format can't be previewed here"
                color: dlg.dark ? "#f4f4f5" : "#18181b"; font { pixelSize: 14; weight: Font.DemiBold }
            }
            Text {
                width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                text: "Use “Open externally” to view it in another app."
                color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 12
            }
        }
        Text {
            anchors.centerIn: parent
            visible: dlg.loading
            text: "Loading…"
            color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 13
        }

        // ── text ──
        Flickable {
            anchors { fill: parent; margins: 16 }
            visible: dlg.mode === "text" && dlg.text.length > 0
            contentWidth: txt.width
            contentHeight: txt.height
            clip: true
            ScrollBar.vertical: ThinScrollBar {}
            Text {
                id: txt
                text: dlg.text
                color: dlg.dark ? "#e4e4e7" : "#27272a"
                font.family: "monospace"
                font.pixelSize: 12
            }
        }
        Text {
            anchors.centerIn: parent
            visible: dlg.mode === "text" && dlg.text.length === 0
            text: dlg.note.length > 0 ? dlg.note : "Empty file"
            color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 13
        }

        // previous / next file
        CircleButton {
            visible: dlg.total > 1
            enabled: dlg.position > 0
            anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
            icon: "chevron-left"
            onClicked: dlg.stepRequested(-1)
        }
        CircleButton {
            visible: dlg.total > 1
            enabled: dlg.position < dlg.total - 1
            anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
            icon: "chevron-right"
            onClicked: dlg.stepRequested(1)
        }
    }

    // PDF page controls
    RowLayout {
        Layout.fillWidth: true
        visible: dlg.mode === "pdf" && dlg.pdfPages > 1
        spacing: 8
        Item { Layout.fillWidth: true }
        CircleButton { icon: "chevron-left"; enabled: dlg.pdfPage > 1; onClicked: dlg.setPage(dlg.pdfPage - 1); implicitWidth: 34; implicitHeight: 34 }
        Text { text: "Page " + dlg.pdfPage + " of " + dlg.pdfPages; color: dlg.dark ? "#a1a1aa" : "#71717a"; font.pixelSize: 12 }
        CircleButton { icon: "chevron-right"; enabled: dlg.pdfPage < dlg.pdfPages; onClicked: dlg.setPage(dlg.pdfPage + 1); implicitWidth: 34; implicitHeight: 34 }
        Item { Layout.fillWidth: true }
    }

    Text {
        Layout.fillWidth: true
        text: dlg.infoLine + (dlg.mode === "text" && dlg.note.length > 0 && dlg.text.length > 0 ? "  ·  " + dlg.note
                              : dlg.mode === "archive" && dlg.archiveNote.length > 0 ? "  ·  " + dlg.archiveNote : "")
        color: dlg.dark ? "#a1a1aa" : "#71717a"
        font.pixelSize: 12
        elide: Text.ElideRight
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8
        Item { Layout.fillWidth: true }
        PillButton { text: "Open externally"; icon: "folder-open"; onClicked: { var e = dlg.entry; dlg.close(); dlg.openRequested(e) } }
        PillButton { text: "Close"; kind: "primary"; onClicked: dlg.close() }
    }
}

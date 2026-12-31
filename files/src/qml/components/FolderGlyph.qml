import QtQuick
import QtQuick.Controls

// Styled folder artwork. The yellow and blue folders are the Vamora folder
// SVGs; accent/custom folders use the red SVG recoloured through FileOps.
// The blue Vamora folder is used only for a folder named "Vamora" and for
// /etc/VamoraSys, with the Vamora logo overlaid. Semantic folders and user
// customisations draw a Lucide icon over the folder.
Item {
    id: fg
    property var entry: null
    property int box: 40
    property var metaOverride: null

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    readonly property var meta: {
        if (win && win.folderMeta) return win.folderMeta(entry, metaOverride)
        return { base: "yellow", color: "", icon: "" }
    }
    readonly property string source: {
        if (meta.base === "accent" || meta.base === "color")
            return win && win.folderTintUrl ? win.folderTintUrl(meta.color) : "../assets/icons/folder-yellow.svg"
        return meta.base === "vamora" ? "../assets/icons/folder-vamora.svg" : "../assets/icons/folder-yellow.svg"
    }
    readonly property int iconSize: Math.max(10, Math.round(box * (meta.vamora && meta.icon === "vamora-logo" ? 0.44 : 0.36)))

    width: Math.round(box * 193 / 166)
    height: box

    Image {
        id: folderImg
        anchors.fill: parent
        source: fg.source
        sourceSize: Qt.size(Math.round(fg.width * 2), Math.round(fg.height * 2))
        fillMode: Image.PreserveAspectFit
        asynchronous: false
        cache: true
        smooth: true
    }

    AppIcon {
        visible: folderImg.status === Image.Ready && fg.meta.icon !== "" && fg.meta.icon !== undefined
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(fg.height * 0.675 - height / 2)
        name: fg.meta.icon || ""
        iconSize: fg.iconSize
        tint: fg.win && fg.win.folderIconTint ? fg.win.folderIconTint(fg.meta) : (fg.dark ? "#d4d4d8" : "#f4f4f5")
        opacity: fg.win && fg.win.folderIconOpacity ? fg.win.folderIconOpacity(fg.meta) : (fg.dark ? 0.72 : 0.85)
    }
}

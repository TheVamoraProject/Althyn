import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import "../components"

// Open source software VamoraOS and Althyn are built on. The list is the
// direct dependencies from the Cargo manifests, README and install.sh; the
// full license texts ship with the app (assets/licenses, from SPDX).
Item {
    id: licensesPage
    anchors.fill: parent

    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 28
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"

    readonly property var groups: [{"title": "VamoraOS", "items": [{"name": "Althyn", "by": "Vamora", "license": "MIT"}, {"name": "VamoraSys", "by": "Vamora", "license": "MIT"}]}, {"title": "Althyn shell: Rust libraries", "items": [{"name": "smithay 0.7", "by": "Smithay contributors", "license": "MIT"}, {"name": "smithay-drm-extras", "by": "Smithay contributors", "license": "MIT"}, {"name": "cxx 1.0", "by": "David Tolnay", "license": "MIT OR Apache-2.0"}, {"name": "cxx-qt, cxx-qt-build, cxx-qt-lib 0.9", "by": "KDAB", "license": "MIT OR Apache-2.0"}, {"name": "serde 1.0", "by": "Erick Tryzelaar, David Tolnay", "license": "MIT OR Apache-2.0"}, {"name": "zbus 5", "by": "Zeeshan Ali Khan and contributors", "license": "MIT"}, {"name": "image 0.25", "by": "image-rs contributors", "license": "MIT OR Apache-2.0"}, {"name": "resvg 0.45", "by": "RazrFalcon and contributors", "license": "Apache-2.0 OR MIT"}, {"name": "ab_glyph 0.2", "by": "Alex Butler", "license": "Apache-2.0"}, {"name": "bitflags 2", "by": "The Rust Project Developers", "license": "MIT OR Apache-2.0"}, {"name": "sysinfo 0.32", "by": "Guillaume Gomez", "license": "MIT"}, {"name": "tracing, tracing-subscriber", "by": "Tokio contributors", "license": "MIT"}, {"name": "wayland-client, wayland-backend, wayland-scanner", "by": "Smithay contributors", "license": "MIT"}, {"name": "wayland-protocols, -plasma, -wlr", "by": "Smithay contributors", "license": "MIT"}, {"name": "x11rb 0.13", "by": "x11rb contributors", "license": "MIT OR Apache-2.0"}, {"name": "xcursor 0.3", "by": "Samuel Dionne-Riel and contributors", "license": "MIT"}, {"name": "Rust and Cargo", "by": "The Rust Project Developers", "license": "MIT OR Apache-2.0"}]}, {"title": "Toolkit and graphics stack", "items": [{"name": "Qt 6 (Quick, Controls, Wayland, Qt5Compat)", "by": "The Qt Company", "license": "LGPL-3.0-only"}, {"name": "LayerShellQt", "by": "KDE", "license": "LGPL-2.1-only"}, {"name": "Wayland (libwayland)", "by": "Wayland contributors", "license": "MIT"}, {"name": "libxkbcommon", "by": "xkbcommon contributors", "license": "MIT"}, {"name": "libinput", "by": "libinput contributors", "license": "MIT"}, {"name": "libseat (seatd)", "by": "Kenny Levinsen and contributors", "license": "MIT"}, {"name": "libdrm", "by": "freedesktop.org", "license": "MIT"}, {"name": "Mesa (EGL, GBM, GLES)", "by": "Mesa contributors", "license": "MIT"}, {"name": "PipeWire", "by": "Wim Taymans and contributors", "license": "MIT"}]}, {"title": "Operating system", "items": [{"name": "Linux kernel", "by": "Linus Torvalds and contributors", "license": "GPL-2.0-only"}, {"name": "Debian GNU/Linux 13", "by": "Debian Project", "license": "Various free licenses"}, {"name": "systemd and udev", "by": "systemd contributors", "license": "LGPL-2.1-only"}, {"name": "Debian Live Build", "by": "Debian Live Project", "license": "GPL-3.0-only"}]}, {"title": "Session tools", "items": [{"name": "swaybg", "by": "Sway contributors", "license": "MIT"}, {"name": "grim", "by": "Simon Ser", "license": "MIT"}, {"name": "wf-recorder", "by": "Ilia Bozhinov", "license": "MIT"}, {"name": "wl-clipboard", "by": "Sergey Bugaev", "license": "GPL-3.0-only"}, {"name": "xdg-desktop-portal", "by": "Flatpak contributors", "license": "LGPL-2.1-only"}, {"name": "xdg-desktop-portal-wlr", "by": "emersion and contributors", "license": "MIT"}, {"name": "Openbox (X11 session)", "by": "Mikael Magnusson, Dana Jansens", "license": "GPL-2.0-only"}, {"name": "picom (X11 session)", "by": "picom contributors", "license": "MPL-2.0"}, {"name": "feh (X11 session)", "by": "Tom Gilbert, Daniel Friesel", "license": "MIT"}]}, {"title": "Fonts", "items": [{"name": "Instrument Sans", "by": "Instrument", "license": "OFL-1.1"}, {"name": "Inter (fallback)", "by": "Rasmus Andersson", "license": "OFL-1.1"}]}]
    readonly property var texts: [{"id": "MIT", "title": "MIT License", "file": "MIT.txt"}, {"id": "Apache-2.0", "title": "Apache License 2.0", "file": "Apache-2.0.txt"}, {"id": "MPL-2.0", "title": "Mozilla Public License 2.0", "file": "MPL-2.0.txt"}, {"id": "LGPL-2.1-only", "title": "GNU LGPL 2.1", "file": "LGPL-2.1-only.txt"}, {"id": "LGPL-3.0-only", "title": "GNU LGPL 3.0", "file": "LGPL-3.0-only.txt"}, {"id": "GPL-2.0-only", "title": "GNU GPL 2.0", "file": "GPL-2.0-only.txt"}, {"id": "GPL-3.0-only", "title": "GNU GPL 3.0", "file": "GPL-3.0-only.txt"}, {"id": "OFL-1.1", "title": "SIL Open Font License 1.1", "file": "OFL-1.1.txt"}]

    // Which full license text is open (empty = none), and its loaded body.
    property string openText: ""
    property string openBody: ""

    function loadText(file) {
        var xhr = new XMLHttpRequest()
        xhr.open("GET", "qrc:/assets/licenses/" + file)
        xhr.onreadystatechange = function() {
            if (xhr.readyState === XMLHttpRequest.DONE)
                openBody = xhr.responseText !== "" ? xhr.responseText : "The license text could not be loaded."
        }
        xhr.send()
    }
    function toggleText(id, file) {
        if (openText === id) { openText = ""; openBody = ""; return }
        openText = id
        openBody = "Loading…"
        loadText(file)
    }

    ScrollView {
        id: pageScroll
        SmoothScroll { target: pageScroll.contentItem }

        Component.onCompleted: {
            contentItem.boundsBehavior = Flickable.DragAndOvershootBounds
            contentItem.bottomMargin = Qt.binding(function() { return Window.window ? Window.window.navInset : 0 })
            contentItem.maximumFlickVelocity = 2500
            contentItem.flickDeceleration = 1500
        }
        anchors.fill: parent; contentWidth: availableWidth; ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        ColumnLayout {
            width: parent.width; spacing: 0
            Item { height: licensesPage.isMobile ? 8 : 28 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: licensesPage.pageMargin
                Layout.rightMargin: licensesPage.pageMargin
                text: "Open source licenses"
                color: licensesPage.pageText
                font.pixelSize: 26
                font.bold: true
                visible: !licensesPage.isMobile
            }

            Item { height: licensesPage.isMobile ? 0 : 8 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: licensesPage.pageMargin
                Layout.rightMargin: licensesPage.pageMargin
                text: "VamoraOS and Althyn stand on the work of many open source projects. Thank you to everyone behind them. Each project belongs to its authors and is used under the license shown."
                color: licensesPage.pageMuted
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }

            Item { height: licensesPage.isMobile ? 6 : 14 }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: licensesPage.pageMargin
                Layout.rightMargin: licensesPage.pageMargin
                spacing: 14

                Repeater {
                    model: licensesPage.groups
                    delegate: ColumnLayout {
                        Layout.fillWidth: true; spacing: 8
                        required property var modelData

                        SectionHeader { label: modelData.title }

                        Rectangle {
                            Layout.fillWidth: true; radius: 14; color: licensesPage.pageCard; clip: true
                            border.color: licensesPage.pageBorder; border.width: 1
                            implicitHeight: itemColumn.implicitHeight
                            Column {
                                id: itemColumn; anchors { left: parent.left; right: parent.right }
                                Repeater {
                                    model: modelData.items
                                    delegate: Item {
                                        required property var modelData
                                        required property int index
                                        width: parent.width
                                        implicitHeight: rowLayout.implicitHeight + 24
                                        height: implicitHeight

                                        RowLayout {
                                            id: rowLayout
                                            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 16; rightMargin: 16 }
                                            spacing: 12
                                            ColumnLayout {
                                                Layout.fillWidth: true; spacing: 2
                                                Text {
                                                    Layout.fillWidth: true
                                                    text: modelData.name
                                                    color: licensesPage.pageText
                                                    font.pixelSize: 14; font.weight: Font.Medium
                                                    wrapMode: Text.WordWrap
                                                }
                                                Text {
                                                    Layout.fillWidth: true
                                                    text: modelData.by
                                                    color: licensesPage.pageMuted
                                                    font.pixelSize: 12
                                                    wrapMode: Text.WordWrap
                                                }
                                            }
                                            Text {
                                                Layout.maximumWidth: licensesPage.isMobile ? 96 : 150
                                                horizontalAlignment: Text.AlignRight
                                                text: modelData.license
                                                color: licensesPage.pageMuted
                                                font.pixelSize: 12
                                                wrapMode: Text.WordWrap
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                SectionHeader { label: "Full license texts" }

                Rectangle {
                    Layout.fillWidth: true; radius: 14; color: licensesPage.pageCard; clip: true
                    border.color: licensesPage.pageBorder; border.width: 1
                    implicitHeight: textColumn.implicitHeight
                    Column {
                        id: textColumn; anchors { left: parent.left; right: parent.right }
                        Repeater {
                            model: licensesPage.texts
                            delegate: Column {
                                required property var modelData
                                required property int index
                                width: parent.width
                                SettingsRow {
                                    width: parent.width
                                    isFirst: index === 0
                                    rowLabel: modelData.title
                                    rowValue: licensesPage.openText === modelData.id ? "Hide" : "Show"
                                    tappable: true
                                    onTapped: licensesPage.toggleText(modelData.id, modelData.file)
                                }
                                Text {
                                    visible: licensesPage.openText === modelData.id
                                    width: parent.width - 32
                                    x: 16
                                    topPadding: 4; bottomPadding: 16
                                    text: licensesPage.openBody
                                    color: licensesPage.pageMuted
                                    font.family: "monospace"
                                    font.pixelSize: 11
                                    wrapMode: Text.WordWrap
                                    textFormat: Text.PlainText
                                }
                            }
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: "This list covers the main projects used directly. Their own dependencies are covered by their licenses too; Rust crates are pinned in Cargo.lock."
                    color: licensesPage.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Item { height: licensesPage.isMobile ? 64 : 28 }
            }
        }
    }
}

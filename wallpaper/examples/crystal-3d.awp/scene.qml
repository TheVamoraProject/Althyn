import QtQuick
import QtQuick3D

// 3D dynamic wallpaper. Needs the QtQuick3D QML module (qt6-quick3d) at runtime.
Item {
    id: scene
    property var wp
    readonly property real tx: wp ? wp.tiltX : 0
    readonly property real ty: wp ? wp.tiltY : 0
    property real kick: 0
    Behavior on kick { NumberAnimation { duration: 300; easing.type: Easing.OutBack } }

    View3D {
        anchors.fill: parent
        environment: SceneEnvironment {
            backgroundMode: SceneEnvironment.Color
            clearColor: scene.wp && scene.wp.dark ? "#05060d" : "#e8eeff"
            antialiasingMode: SceneEnvironment.MSAA
        }
        PerspectiveCamera {
            position: Qt.vector3d(scene.tx * 40, -scene.ty * 40, 320)
            eulerRotation.y: scene.tx * 4
        }
        DirectionalLight { eulerRotation.x: -30; eulerRotation.y: 30 }
        Model {
            source: "#Cube"
            scale: Qt.vector3d(1.2 + scene.kick, 1.2 + scene.kick, 1.2 + scene.kick)
            materials: PrincipledMaterial {
                baseColor: scene.wp ? scene.wp.accent : "#2563eb"
                metalness: 0.3
                roughness: 0.15
            }
            NumberAnimation on eulerRotation.y { from: 0; to: 360; duration: 24000; loops: Animation.Infinite }
        }
    }
    Connections {
        target: scene.wp
        ignoreUnknownSignals: true
        function onEvent(name, x, y) {
            if (name === "touch" || name === "app-click") { scene.kick = 0.25; resetTimer.restart() }
        }
    }
    Timer { id: resetTimer; interval: 250; onTriggered: scene.kick = 0 }
}

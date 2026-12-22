import QtQuick
import omikuji 1.0

Item {
    id: root

    readonly property int padding: Theme.space.sm
    property ShowcaseBlur backdrop: null
    default property alias content: inner.data

    Squircle {
        anchors.fill: parent
        visible: root.backdrop === null
        radius: Theme.radius.lg
        fillColor: Theme.barBg
    }

    Item {
        anchors.fill: parent
        visible: root.backdrop !== null
        layer.enabled: visible
        layer.textureSize: Theme.layerTextureSize(width, height, Screen.devicePixelRatio)
        layer.effect: RoundedRectMask { radius: Theme.radius.lg }

        ShaderEffectSource {
            readonly property real shrink: root.backdrop ? root.backdrop.shrink : 1

            anchors.fill: parent
            sourceItem: root.backdrop
            sourceRect: Qt.rect(root.x / shrink, root.y / shrink, root.width / shrink, root.height / shrink)
            smooth: true
        }

        Rectangle {
            anchors.fill: parent
            color: Theme.alpha(Theme.barBg, 0.7)
        }
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
    }

    Item {
        id: inner
        anchors.fill: parent
        anchors.margins: root.padding
    }
}

import QtQuick
import QtQuick.Effects
import mitsuki 1.0

Item {
    id: root

    property int padding: Theme.space.sm
    property int radius: Theme.radius.lg
    property ShowcaseBlur backdrop: null
    default property alias content: inner.data

    RectangularShadow {
        anchors.fill: parent
        blur: 6
        spread: 1
        radius: root.radius
        color: Qt.rgba(0, 0, 0, 0.7)
    }

    Squircle {
        anchors.fill: parent
        visible: root.backdrop === null
        radius: root.radius
        fillColor: Theme.barBg
    }

    Item {
        anchors.fill: parent
        visible: root.backdrop !== null
        layer.enabled: visible
        layer.textureSize: Theme.layerTextureSize(width, height, Screen.devicePixelRatio)
        layer.effect: RoundedRectMask { radius: root.radius }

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

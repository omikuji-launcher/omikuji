import QtQuick
import QtQuick.Effects

MultiEffect {
    id: root

    required property Item background
    readonly property int shrink: 4

    width: Math.ceil(background.width / shrink)
    height: Math.ceil(background.height / shrink)
    visible: false
    source: ShaderEffectSource {
        width: root.width
        height: root.height
        sourceItem: root.background
        textureSize: Qt.size(root.width, root.height)
    }
    autoPaddingEnabled: false
    blurEnabled: true
    blur: 1
    blurMax: 24
    saturation: 0.2
}

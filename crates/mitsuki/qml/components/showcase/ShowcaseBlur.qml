import QtQuick
import QtQuick.Effects

MultiEffect {
    id: root

    required property Item background
    property real strength: 1
    property string quality: "medium"
    readonly property int shrink: ({ low: 8, medium: 4, high: 2 })[quality] || 4
    readonly property int radius: 96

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
    blur: strength
    blurMax: radius / shrink
    saturation: 0.2
}

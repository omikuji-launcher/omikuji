pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects

Text {
    id: label

    property color shadowColor: Qt.rgba(0, 0, 0, 0.8)
    property real shadowOffset: 2
    property real shadowBlur: 0.5

    Text {
        z: -1
        y: label.shadowOffset
        width: label.width
        height: label.height
        text: label.text
        font: label.font
        elide: label.elide
        wrapMode: label.wrapMode
        horizontalAlignment: label.horizontalAlignment
        verticalAlignment: label.verticalAlignment
        color: label.shadowColor
        layer.enabled: true
        layer.effect: MultiEffect {
            blurEnabled: true
            blur: label.shadowBlur
            blurMax: 16
        }
    }
}

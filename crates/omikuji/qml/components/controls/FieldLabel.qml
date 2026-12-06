import QtQuick
import omikuji 1.0

Text {
    property bool active: false

    color: active ? Theme.accent : Theme.textMuted
    font.pixelSize: Theme.type.body.size
    font.weight: Font.Medium

    Behavior on color {
        ColorAnimation { duration: Theme.dur.xs }
    }
}

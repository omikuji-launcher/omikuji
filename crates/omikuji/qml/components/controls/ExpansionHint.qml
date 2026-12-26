import QtQuick
import omikuji 1.0

Text {
    id: root

    property string source: ""
    property var resolver: null
    property int revision: 0

    readonly property bool active: !Theme.inlineLiterals && resolver !== null && source.indexOf("${") !== -1

    visible: active
    text: active ? resolver(source, revision) : ""
    color: Theme.accent
    font.pixelSize: Theme.type.micro.size
    font.family: Theme.mono
    elide: Text.ElideMiddle
}

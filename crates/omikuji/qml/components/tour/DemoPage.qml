import QtQuick
import omikuji 1.0

Rectangle {
    required property var stage

    x: stage.pageArea.x
    y: stage.pageArea.y
    width: stage.pageArea.width
    height: stage.pageArea.height
    color: Theme.bg
}

import QtQuick

Image {
    property string file: ""
    readonly property bool ready: status === Image.Ready
    readonly property bool failed: status === Image.Error

    source: file
    fillMode: Image.PreserveAspectCrop
    asynchronous: true
    cache: false
    mipmap: true
}

pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0
import "../lib/Artwork.js" as Artwork

Rectangle {
    id: root

    property var choices: []
    property bool playing: true
    readonly property int fadeDuration: Theme.motion(400)

    property var broken: []
    readonly property bool onScreen: Window.visibility !== Window.Hidden
        && Window.visibility !== Window.Minimized
    readonly property bool canMove: playing && onScreen && !Theme.reducedMotion
    readonly property var usable: choices.filter(c => c.file !== "" && !broken.includes(c.file))
    readonly property var wanted: usable.find(c => canMove || !c.moving) || { file: "", moving: false }
    readonly property bool empty: usable.length === 0 && front.file === "" && !fade.running

    property Layer front: layerA
    readonly property Layer back: front === layerA ? layerB : layerA

    signal movingUnloaded()

    color: Theme.surface

    function _advance() {
        if (fade.running) return
        if (root.front.shows(root.wanted)) root.back.clear()
        else root.back.show(root.wanted)
    }

    onChoicesChanged: broken = []
    onWantedChanged: Qt.callLater(root._advance)

    component Layer: Rectangle {
        id: layer

        property string file: ""
        property bool moving: false
        readonly property bool ready: loader.item !== null && loader.item.ready
        readonly property bool failed: loader.status === Loader.Error
            || (loader.item !== null && loader.item.failed)

        anchors.fill: parent
        color: file === "" ? Theme.surface : "transparent"
        opacity: root.front === layer ? 1 : 0
        z: root.front === layer ? 0 : 1

        function shows(choice) {
            return layer.file === choice.file && layer.moving === choice.moving
        }

        function _component() {
            if (!layer.moving) return "ShowcaseStill.qml"
            return Artwork.isAnimation(layer.file) ? "ShowcaseAnimation.qml" : "../media/LoopingVideo.qml"
        }

        function show(choice) {
            if (choice.file === "") {
                layer.clear()
                fade.start()
                return
            }
            if (layer.shows(choice) && !layer.failed) return
            layer.file = choice.file
            layer.moving = choice.moving
            loader.setSource(layer._component(), { file: layer.file })
        }

        function clear() {
            const wasMoving = layer.moving
            layer.file = ""
            layer.moving = false
            loader.source = ""
            if (wasMoving) root.movingUnloaded()
        }

        onReadyChanged: if (ready && root.back === layer) fade.start()
        onFailedChanged: if (failed) root.broken = root.broken.concat(layer.file)

        Loader {
            id: loader
            anchors.fill: parent
        }
    }

    Layer { id: layerA }
    Layer { id: layerB }

    NumberAnimation {
        id: fade
        target: root.back
        property: "opacity"
        from: 0
        to: 1
        duration: root.fadeDuration
        easing.type: Theme.ease.standard
        onFinished: {
            const old = root.front
            root.front = root.back
            old.clear()
            root._advance()
        }
    }
}

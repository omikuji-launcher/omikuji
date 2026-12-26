import QtQuick
import QtQuick.Effects
import mitsuki 1.0
import "../lib/Format.js" as Format
import "../lib/PlayState.js" as PlayState

Item {
    id: root

    required property var actions

    readonly property int playState: actions.playState
    readonly property bool blocked: playState === PlayState.Launching
        || (playState === PlayState.Play && actions.runnerUpdating)
    readonly property bool flat: blocked || playState === PlayState.Activity

    readonly property color surface: Theme.alpha(Theme.barBg, 1)

    signal menuRequested(int index, real x, real y)
    signal activityClicked()

    width: Math.max(236, button.implicitWidth)
    height: 56 + button.depth

    function _label() {
        switch (root.playState) {
        case PlayState.Stop: return qsTr("Stop")
        case PlayState.Launching: return qsTr("Starting")
        case PlayState.Activity: return Format.activityLabel(root.actions.downloadActivity)
        default: return qsTr("Play")
        }
    }

    function _trigger() {
        if (root.playState === PlayState.Stop) root.actions.stop(root.actions.selectedGameId)
        else if (root.playState === PlayState.Activity) root.activityClicked()
        else root.actions.play(root.actions.selectedIndex)
    }

    RectangularShadow {
        anchors.fill: parent
        anchors.topMargin: button.faceY
        offset.y: 4
        blur: 20
        radius: button.cornerRadius
        color: Theme.shadow
        scale: button.pressScale
    }

    Item {
        y: button.faceY
        width: parent.width
        height: button.faceHeight
        visible: root.flat
        scale: button.pressScale
        layer.enabled: visible
        layer.textureSize: Theme.layerTextureSize(width, height, Screen.devicePixelRatio)
        layer.effect: RoundedRectMask { radius: button.cornerRadius }

        Rectangle {
            anchors.fill: parent
            color: Theme.mix(root.surface, Theme.text, 0.14)
        }

        Rectangle {
            visible: root.playState === PlayState.Activity
            width: visible ? parent.width * (root.actions.downloadActivity.progress || 0) / 100 : 0
            height: parent.height
            color: Theme.alpha(Theme.accent, 0.3)

            Behavior on width { NumberAnimation { duration: Theme.dur.xl; easing.type: Theme.ease.standard } }
        }
    }

    M3Button {
        id: button
        anchors.fill: parent
        pill: true
        depth: 5
        sunken: root.flat
        leadingInset: menuButton.x + menuButton.width
        fontSize: root.playState === PlayState.Activity ? Theme.type.headline.size
            : Math.round(Theme.type.display.size * 1.35)
        variant: root.playState === PlayState.Activity ? "text" : "filled"
        danger: root.playState === PlayState.Stop
        enabled: !root.blocked
        text: root._label()
        onClicked: root._trigger()
    }

    Item {
        y: button.faceY
        width: parent.width
        height: button.faceHeight
        scale: button.pressScale

        Rectangle {
            anchors.fill: menuButton
            radius: menuButton.radius
            color: root.surface
        }

        IconButton {
            id: menuButton
            readonly property color navRingColor: root.flat ? Theme.accent : button.contentColor
            anchors.left: parent.left
            anchors.leftMargin: (parent.height - height) / 2
            anchors.verticalCenter: parent.verticalCenter
            icon: "menu"
            size: 42
            radius: Math.max(0, button.cornerRadius - menuButton.x)
            onClicked: {
                const p = menuButton.mapToItem(null, 0, 0)
                root.menuRequested(root.actions.selectedIndex, p.x, p.y)
            }
        }
    }
}

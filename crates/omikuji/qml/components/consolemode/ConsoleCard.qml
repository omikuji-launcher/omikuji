pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: card

    property bool focused: false
    property bool lit: false
    property string title: ""
    property url bannerSource: ""
    property url coverartSource: ""
    property color tint: Theme.accent
    property real restingWidth: 0
    property real grownWidth: 0
    property real radius: Theme.radius.lg
    property real bleed: 28
    property real brightness: 1
    Behavior on brightness { NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }

    signal focusRequested()
    signal launchRequested()

    property bool _settled: false

    width: widthSpring.value
    z: art.ring

    Component.onCompleted: Qt.callLater(() => card._settled = true)

    Spring {
        id: widthSpring
        animated: card._settled
        target: card.focused ? card.grownWidth : card.restingWidth
    }

    ConsoleCardArt {
        id: art
        anchors.fill: parent
        lit: card.lit
        title: card.title
        bannerSource: card.bannerSource
        coverartSource: card.coverartSource
        expand: (card.width - card.restingWidth) / Math.max(card.grownWidth - card.restingWidth, 1)
        tint: card.tint
        radius: card.radius
        bleed: card.bleed
        brightness: card.brightness
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: card.focusRequested()
        onDoubleClicked: card.launchRequested()
    }
}

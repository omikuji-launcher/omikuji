pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: art

    property bool lit: false
    property string title: ""
    property url bannerSource: ""
    property url coverartSource: ""
    property real expand: 0
    property color tint: Theme.accent
    property real radius: Theme.radius.lg
    property real bleed: 28
    property real scrim: 0
    property real brightness: 1
    property real viewTop: -1e6
    property real viewBottom: 1e6
    property real fadeTop: 0
    property real fadeBottom: 0

    readonly property real ring: ringSpring.value

    function _smoothstep(from, to, x) {
        const t = Math.min(1, Math.max(0, (x - from) / Math.max(to - from, 0.001)))
        return t * t * (3 - 2 * t)
    }

    function fadeAt(y) {
        return _smoothstep(viewTop, viewTop + fadeTop, y)
            * (1 - _smoothstep(viewBottom - fadeBottom, viewBottom, y))
    }

    property real _litSeconds: 0
    property bool _settled: false
    readonly property bool _hasCover: coverImage.status === Image.Ready
    readonly property bool _hasBanner: bannerImage.status === Image.Ready

    onLitChanged: if (lit) _litSeconds = 0
    Component.onCompleted: Qt.callLater(() => art._settled = true)

    Spring {
        id: ringSpring
        animated: art._settled
        target: art.lit ? 1 : 0
    }

    FrameAnimation {
        running: art.lit && !Theme.reducedMotion && art.Window.active
        onTriggered: art._litSeconds += frameTime
    }

    Image {
        id: coverImage
        source: art.coverartSource
        sourceSize.height: art.height * 2
        asynchronous: true
        cache: true
        visible: false
    }

    Image {
        id: bannerImage
        source: art.bannerSource
        sourceSize.height: art.height * 2
        asynchronous: true
        cache: true
        visible: false
    }

    ShaderEffect {
        readonly property size itemSize: Qt.size(width, height)
        readonly property size cardSize: Qt.size(art.width, art.height)
        readonly property real radius: art.radius
        readonly property real expand: art.expand
        readonly property real ring: ringSpring.value
        readonly property real time: art._litSeconds
        readonly property Image cover: art._hasCover ? coverImage : bannerImage
        readonly property Image banner: art._hasBanner ? bannerImage : coverImage
        readonly property real coverAspect: cover.implicitWidth / Math.max(cover.implicitHeight, 1)
        readonly property real bannerAspect: banner.implicitWidth / Math.max(banner.implicitHeight, 1)
        readonly property real artless: art._hasCover || art._hasBanner ? 0 : 1
        readonly property real scrim: art.scrim
        readonly property real brightness: art.brightness
        readonly property real viewTop: art.viewTop
        readonly property real viewBottom: art.viewBottom
        readonly property real fadeTop: art.fadeTop
        readonly property real fadeBottom: art.fadeBottom
        readonly property color surface: Qt.darker(art.tint, 2.8)

        anchors.fill: parent
        anchors.margins: -art.bleed
        fragmentShader: Qt.resolvedUrl("shaders/card.frag.qsb")
    }

    Text {
        anchors.centerIn: parent
        text: art.title.length > 0 ? art.title.charAt(0) : "?"
        color: Theme.textFaint
        font.pixelSize: Theme.consoleType.display.size * 2
        font.weight: Font.Bold
        opacity: art.fadeAt(y + height / 2)
        visible: !art._hasCover && !art._hasBanner
    }
}

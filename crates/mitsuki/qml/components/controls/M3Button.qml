import QtQuick
import mitsuki 1.0
import "../lib/Squircle.js" as SquircleShape

Item {
    id: root

    property string text: ""
    property string icon: ""
    property string variant: "filled"
    property bool danger: false
    property bool success: false
    property bool small: false
    property real radius: small ? Theme.radius.md : Theme.radius.lg
    property bool pill: false
    property real leadingInset: 0
    property int fontSize: small ? Theme.type.label.size : Theme.type.subtitle.size
    property real depth: Theme.keyDepth
    property bool sunken: false

    readonly property alias pressScale: bg.scale
    readonly property alias faceY: bg.y
    readonly property alias faceHeight: bg.height
    readonly property real cornerRadius: pill ? Math.min(bg.height / 2, Theme.radius.pill) : radius
    readonly property color contentColor: _fg

    signal clicked()

    readonly property color _accent: danger ? Theme.error
        : success ? Theme.success
        : _tonal ? Theme.secondary : Theme.accent
    readonly property bool _filled: variant === "filled"
    readonly property bool _tonal: variant === "tonal"
    readonly property bool _outlined: variant === "outlined"

    readonly property color _fg: _filled
        ? (danger || success ? (_accent.hslLightness > 0.6 ? "#000000" : "#ffffff") : Theme.accentOn)
        : (_outlined ? Theme.text : _accent)
    readonly property color _bg: _filled ? _accent
        : (_tonal ? Theme.keyFace(_accent) : "transparent")
    readonly property color _stateOn: _filled ? _fg : _accent
    readonly property bool _raised: depth > 0 && !sunken && enabled

    implicitHeight: Theme.scaled(small ? 28 : 36) + depth
    implicitWidth: Math.max(Theme.scaled(small ? 0 : 72), leadingInset + content.implicitWidth + (small ? Theme.space.md : Theme.space.lg) * 2)
    opacity: enabled ? 1 : 0.45
    Behavior on opacity { enabled: root.visible; NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }

    readonly property bool navigable: true
    readonly property real navRingRadius: cornerRadius
    function navActivate() { clicked() }

    Loader {
        y: root.depth
        width: bg.width
        height: bg.height
        active: root.depth > 0
        visible: bg.y < root.depth
        sourceComponent: Squircle {
            radius: root.cornerRadius
            smoothing: bg.smoothing
            fillColor: Theme.keyEdge(bg.fillColor)
        }
    }

    Squircle {
        id: bg
        y: root._raised && !area.pressed ? 0 : root.depth
        width: parent.width
        height: parent.height - root.depth
        radius: root.cornerRadius
        smoothing: root.pill ? 0 : SquircleShape.DEFAULT_SMOOTHING
        fillColor: root._bg
        borderColor: root._outlined ? Theme.outlineStrong : "transparent"
        borderWidth: root._outlined ? 1 : 0
        scale: area.pressed && !root._raised ? 0.97 : 1.0

        Behavior on y { enabled: root.depth > 0; NumberAnimation { duration: Theme.dur.xs; easing.type: Theme.ease.standard } }
        Behavior on scale { NumberAnimation { duration: Theme.dur.xs; easing.type: Theme.ease.standard } }
        Behavior on fillColor { enabled: root.visible; ColorAnimation { duration: Theme.dur.md } }

        Squircle {
            anchors.fill: parent
            radius: root.cornerRadius
            smoothing: bg.smoothing
            fillColor: Theme.alpha(root._stateOn, area.pressed ? 0.14 : (area.containsMouse ? 0.08 : 0.0))
            Behavior on fillColor { ColorAnimation { duration: Theme.dur.md } }
        }

        Row {
            id: content
            anchors.centerIn: parent
            anchors.horizontalCenterOffset: root.leadingInset === 0 ? 0
                : Math.max(root.leadingInset / 4, root.leadingInset + Theme.space.sm - (parent.width - width) / 2)
            spacing: Theme.space.sm

            SvgIcon {
                anchors.verticalCenter: parent.verticalCenter
                name: root.icon
                size: Theme.scaled(root.small ? 14 : 18)
                color: root._fg
                visible: root.icon !== ""
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: root.text
                color: root._fg
                font.pixelSize: root.fontSize
                font.weight: root.small ? Font.Medium : Font.DemiBold
                visible: root.text !== ""
            }
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}

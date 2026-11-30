import QtQuick
import omikuji 1.0

QtObject {
    id: root

    property real targetWidth: 0
    property real targetHeight: 0
    property bool animated: true

    property real _t: 1
    property real _fromWidth: 0
    property real _fromHeight: 0
    property real _toWidth: 0
    property real _toHeight: 0

    readonly property real width: _fromWidth + (_toWidth - _fromWidth) * _t
    readonly property real height: _fromHeight + (_toHeight - _fromHeight) * _t

    onTargetWidthChanged: _retarget()
    onTargetHeightChanged: _retarget()

    function _retarget() {
        const w = width
        const h = height
        _anim.stop()
        _fromWidth = w
        _fromHeight = h
        _toWidth = targetWidth
        _toHeight = targetHeight
        _t = animated ? 0 : 1
        if (animated) _anim.start()
    }

    Component.onCompleted: {
        _anim.stop()
        _fromWidth = _toWidth = targetWidth
        _fromHeight = _toHeight = targetHeight
        _t = 1
    }

    readonly property BounceAnimation _anim: BounceAnimation {
        target: root
        property: "_t"
        from: 0
        to: 1
        duration: Theme.dur.xxl
    }
}

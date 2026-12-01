import QtQuick
import omikuji 1.0

QtObject {
    id: root

    property real targetWidth: 0
    property real targetHeight: 0
    property bool animated: true
    property real bouncePx: 8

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
        if (!animated) return
        _anim.easing.overshoot = _overshootFor(Math.max(Math.abs(_toWidth - w), Math.abs(_toHeight - h)))
        _anim.start()
    }

    function _overshootPeak(s) {
        return 4 * s * s * s / (27 * (s + 1) * (s + 1))
    }

    function _overshootFor(distance) {
        const wanted = Math.min(_overshootPeak(Theme.ease.overshoot), bouncePx / Math.max(distance, 1))
        let low = 0
        let high = Theme.ease.overshoot
        for (let i = 0; i < 20; i++) {
            const mid = (low + high) / 2
            if (_overshootPeak(mid) < wanted) low = mid
            else high = mid
        }
        return low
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

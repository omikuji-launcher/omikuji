import QtQuick
import omikuji 1.0

QtObject {
    id: spring

    property real target: 0
    property real stiffness: Theme.spring.stiffness
    property real damping: Theme.spring.damping
    property real tolerance: 0.01
    property bool animated: true
    property real value: 0
    property real velocity: 0
    readonly property bool resting: Math.abs(target - value) < tolerance && Math.abs(velocity) < tolerance

    signal stepped()

    function snap() {
        value = target
        velocity = 0
    }

    function _step(seconds) {
        velocity += (stiffness * (target - value) - damping * velocity) * seconds
        value += velocity * seconds
        if (resting) snap()
        stepped()
    }

    onTargetChanged: if (!animated || Theme.reducedMotion) snap()
    Component.onCompleted: snap()

    readonly property FrameAnimation _frames: FrameAnimation {
        running: !spring.resting
        onTriggered: spring._step(Math.min(frameTime, 1 / 30))
    }
}

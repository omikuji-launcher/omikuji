pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

M3Button {
    id: root

    property string label: ""
    property int seconds: 5
    property bool counting: true

    text: seconds > 0 ? label + " (" + seconds + ")" : label
    enabled: seconds === 0

    Timer {
        interval: 1000
        repeat: true
        running: root.counting && root.seconds > 0
        onTriggered: root.seconds--
    }
}

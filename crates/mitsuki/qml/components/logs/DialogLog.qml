import QtQuick
import mitsuki 1.0

OutputLog {
    id: root

    required property DialogCard dialog
    property real preferredHeight: 200

    height: Math.min(preferredHeight, dialog.maxBodyHeight)

    BodyReveal {
        id: bodyReveal
        dialog: root.dialog
        item: root
    }

    Connections {
        target: root.dialog
        function onBodyHeightChanged() { Qt.callLater(bodyReveal.reveal) }
    }
}

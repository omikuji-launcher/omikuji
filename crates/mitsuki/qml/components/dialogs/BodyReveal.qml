import QtQuick
import mitsuki 1.0

QtObject {
    id: root

    required property DialogCard dialog
    required property Item item

    function reveal() {
        if (_laidOut.value && dialog.bodyOverflows) dialog.revealInBody(item)
    }

    readonly property DelayedFlag _laidOut: DelayedFlag {
        source: root.item.visible
        onValueChanged: root.reveal()
    }
}

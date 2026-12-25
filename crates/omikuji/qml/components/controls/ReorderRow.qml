import QtQuick
import omikuji 1.0

Item {
    id: root

    default property alias content: body.data
    property Item dragLayer: null
    property int slot: -1
    property int slotCount: 0
    property real slotSpacing: 0
    property bool reorderable: true
    property real liftScale: 1.02

    readonly property real contentInset: reorderable ? handle.width : 0
    readonly property bool raised: handle.held || keyReorder.lifted

    signal moveRequested(int from, int to)
    signal steppedTo(int to)
    signal committed()

    z: raised ? 2 : 0

    Item {
        id: body
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        height: root.height

        scale: root.raised ? root.liftScale : 1.0
        opacity: root.raised ? 0.92 : 1.0
        z: root.raised ? 2 : 0
        Behavior on scale { NumberAnimation { duration: Theme.dur.sm } }
        Behavior on opacity { NumberAnimation { duration: Theme.dur.sm } }

        states: State {
            when: handle.held
            ParentChange { target: body; parent: root.dragLayer }
            AnchorChanges {
                target: body
                anchors.left: undefined
                anchors.right: undefined
                anchors.verticalCenter: undefined
            }
        }

        SvgIcon {
            id: gripIcon
            anchors.left: parent.left
            anchors.leftMargin: Theme.space.md
            anchors.verticalCenter: parent.verticalCenter
            z: 1
            visible: root.reorderable
            name: "drag_indicator"
            size: 20
            color: root.raised || handle.containsMouse ? Theme.iconHover : Theme.icon
        }
    }

    MouseArea {
        id: handle
        property bool held: false

        readonly property bool navigable: root.reorderable
        readonly property real navRingRadius: Theme.radius.sm
        function navRectItem() { return gripIcon }
        function navActivate() { keyReorder.lift() }

        KeyReorder {
            id: keyReorder
            index: root.slot
            count: root.slotCount
            onMoveRequested: (from, to) => {
                root.steppedTo(to)
                root.moveRequested(from, to)
            }
            onCommitted: root.committed()
        }

        Keys.onShortcutOverride: (event) => keyReorder.handleShortcutOverride(event)
        Keys.onPressed: (event) => keyReorder.handleKey(event)
        onActiveFocusChanged: if (!activeFocus) keyReorder.drop(false)

        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: 44
        visible: root.reorderable

        hoverEnabled: true
        cursorShape: held ? Qt.ClosedHandCursor : Qt.OpenHandCursor
        pressAndHoldInterval: 150

        drag.target: held ? body : undefined
        drag.axis: Drag.YAxis

        onPressAndHold: held = true
        onPositionChanged: {
            if (!held) return
            const to = Math.max(0, Math.min(root.slotCount - 1, Math.floor((body.y + body.height / 2) / (root.height + root.slotSpacing))))
            if (to !== root.slot) root.moveRequested(root.slot, to)
        }
        onReleased: {
            if (held) root.committed()
            held = false
        }
        onCanceled: held = false
    }
}

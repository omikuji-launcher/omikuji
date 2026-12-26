pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

Item {
    id: root

    property var items: []
    property int currentIndex: 0

    signal itemClicked(int index)

    readonly property int itemHeight: Theme.scaled(46)
    readonly property int gap: Theme.space.xs

    readonly property var topRows: root._rowsPinned(false)
    readonly property var bottomRows: root._rowsPinned(true)

    implicitWidth: 200
    implicitHeight: items.length * itemHeight + Math.max(0, items.length - 1) * gap

    readonly property bool navigable: items.length > 0
    readonly property real navRingRadius: Theme.radius.md
    function navRectItem() { return pill }
    Keys.onPressed: (event) => {
        const step = event.key === Qt.Key_Down ? 1 : (event.key === Qt.Key_Up ? -1 : 0)
        event.accepted = step !== 0
        if (step === 0) return
        const order = topRows.concat(bottomRows).map(r => r.index)
        const pos = order.indexOf(currentIndex)
        itemClicked(order[((pos + step) % order.length + order.length) % order.length])
    }

    function _rowsPinned(pinned) {
        let out = []
        for (let i = 0; i < items.length; i++) {
            let it = items[i]
            if (!!it.pinned === pinned)
                out.push({ index: i, icon: it.icon || "", label: it.label || "", kind: it.kind || "" })
        }
        return out
    }

    readonly property int _topPos: topRows.findIndex(r => r.index === currentIndex)
    readonly property int _bottomPos: bottomRows.findIndex(r => r.index === currentIndex)

    function _revealCurrent() {
        if (_topPos >= 0) scroller.revealItem(topSection.rowAt(_topPos), 0)
    }

    onCurrentIndexChanged: Qt.callLater(_revealCurrent)

    component RailRow: Item {
        id: railRow
        property string icon: ""
        property string label: ""
        property bool selected: false
        signal activated()

        width: root.width
        height: root.itemHeight

        Rectangle {
            anchors.fill: parent
            anchors.margins: Theme.space.xs
            radius: Theme.radius.md
            color: hov.containsMouse && !railRow.selected ? Theme.stateHover : Theme.alpha(Theme.text, 0)
            Behavior on color { ColorAnimation { duration: Theme.dur.md } }
        }

        Row {
            anchors.left: parent.left
            anchors.leftMargin: Theme.space.md
            anchors.right: parent.right
            anchors.rightMargin: Theme.space.sm
            anchors.verticalCenter: parent.verticalCenter
            spacing: Theme.space.sm + 2

            SvgIcon {
                anchors.verticalCenter: parent.verticalCenter
                name: railRow.icon
                size: Theme.scaled(20)
                color: railRow.selected ? Theme.accent : Theme.icon
                visible: railRow.icon !== ""
                Behavior on color { ColorAnimation { duration: Theme.dur.md } }
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - (railRow.icon !== "" ? Theme.scaled(20) + parent.spacing : 0)
                text: railRow.label
                color: railRow.selected ? Theme.text : Theme.textMuted
                font.pixelSize: Theme.type.label.size
                font.weight: railRow.selected ? Font.DemiBold : Font.Medium
                elide: Text.ElideRight
                Behavior on color { ColorAnimation { duration: Theme.dur.md } }
            }
        }

        MouseArea {
            id: hov
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: railRow.activated()
        }
    }

    component RailSection: Column {
        id: section
        property var rows: []

        width: root.width
        spacing: root.gap

        function rowAt(pos) { return repeater.itemAt(pos) }

        Repeater {
            id: repeater
            model: section.rows

            RailRow {
                id: row
                required property var modelData
                icon: modelData.icon
                label: modelData.label
                selected: modelData.index === root.currentIndex
                onActivated: root.itemClicked(modelData.index)

                SpotlightTarget {
                    key: "rail." + row.modelData.kind
                    target: row
                    padding: 0
                    activate: () => row.activated()
                }
            }
        }
    }

    SmoothScroll {
        id: scroller
        flick: topScroll
    }

    Item {
        width: parent.width
        height: root._topPos >= 0 && !scrollShareSlide.running ? topScroll.height : parent.height
        clip: true

        Squircle {
            id: pill
            readonly property int inset: Theme.space.xs
            readonly property real step: root.itemHeight + root.gap
            property real baseY: root._bottomPos >= 0
                ? bottomSection.y + root._bottomPos * step
                : Math.max(0, root._topPos) * step
            property real scrollShare: root._bottomPos >= 0 ? 0 : 1

            x: inset
            y: baseY - topScroll.contentY * scrollShare + inset
            width: parent.width - inset * 2
            height: root.itemHeight - inset * 2
            radius: Theme.radius.md
            fillColor: Theme.alpha(Theme.accent, 0.16)
            visible: root.currentIndex >= 0 && root.currentIndex < root.items.length

            Behavior on baseY { BounceAnimation {} }
            Behavior on scrollShare { BounceAnimation { id: scrollShareSlide } }
        }
    }

    Flickable {
        id: topScroll
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: bottomSection.top
        anchors.bottomMargin: root.bottomRows.length > 0 ? root.gap : 0
        contentHeight: topSection.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        RailSection {
            id: topSection
            rows: root.topRows
        }
    }

    RailSection {
        id: bottomSection
        anchors.bottom: parent.bottom
        rows: root.bottomRows
    }
}

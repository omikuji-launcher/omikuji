pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Format.js" as Format

Item {
    id: root

    property var items: []
    property var checkedIds: []
    property var lockedIds: []
    property string lockedHint: ""
    property bool readOnly: false
    property bool removable: false
    property string title: ""
    property bool checkAllVisible: false
    property bool artVisible: true
    property bool single: false
    property alias headerTrailing: header.trailing
    property alias headerLeading: header.leading
    property int visibleRows: 3
    property bool fillHeight: false
    property var subtitleFor: item => item.downloadBytes > 0 ? Format.formatBytesShort(item.downloadBytes) : ""
    property Component rowTrailing: null
    property string emptyIcon: ""
    property string emptyText: ""
    readonly property int rowHeight: Theme.scaled(52)
    readonly property bool showsEmpty: items.length === 0 && emptyText !== ""
    readonly property var subtitleWidths: {
        const widths = []
        for (const item of items) {
            const parts = subtitleFor(item)
            if (!Array.isArray(parts)) continue
            parts.forEach((part, i) => widths[i] = Math.max(widths[i] || 0, Math.ceil(captionMetrics.advanceWidth(part))))
        }
        return widths
    }

    FontMetrics {
        id: captionMetrics
        font.pixelSize: Theme.type.caption.size
    }

    readonly property var selectableIds: items
        .map(i => i.id)
        .filter(id => lockedIds.indexOf(id) === -1)
    readonly property int checkedSelectableCount: selectableIds
        .filter(id => checkedIds.indexOf(id) !== -1)
        .length
    readonly property bool allChecked: selectableIds.length > 0
        && checkedSelectableCount === selectableIds.length

    signal selectionRequested(var ids)
    signal removeRequested(string id)

    implicitHeight: content.height

    function toggle(id) {
        const on = checkedIds.indexOf(id) !== -1
        if (single)
            root.selectionRequested(on ? [] : [id])
        else
            root.selectionRequested(on ? checkedIds.filter(v => v !== id) : checkedIds.concat([id]))
    }

    Column {
        id: content
        width: parent.width
        spacing: Theme.space.sm

        CheckAllHeader {
            id: header
            width: parent.width
            visible: root.title !== "" || root.checkAllVisible
            title: root.title
            checkAllVisible: root.checkAllVisible
            checked: root.allChecked
            indeterminate: root.checkedSelectableCount > 0
            onCheckAllClicked: root.selectionRequested(root.lockedIds.concat(root.allChecked ? [] : root.selectableIds))
        }

        FieldSurface {
            id: surface
            width: parent.width
            height: root.fillHeight
                ? root.height - (header.visible ? header.height + content.spacing : 0)
                : Math.min(root.showsEmpty ? 2 : root.items.length, root.visibleRows) * root.rowHeight + Theme.space.sm * 2

            EmptyState {
                anchors.fill: parent
                visible: root.showsEmpty
                icon: root.emptyIcon
                artSize: Theme.scaled(28)
                textSize: Theme.type.body.size
                text: root.emptyText
            }

            WheelSink {
                anchors.fill: parent
            }

            ListView {
                id: list
                keyNavigationEnabled: false
                currentIndex: -1
                anchors.fill: parent
                anchors.topMargin: Theme.space.sm
                anchors.bottomMargin: Theme.space.sm
                clip: true
                model: root.items
                boundsBehavior: Flickable.StopAtBounds

                ThinScrollBar.vertical: ThinScrollBar {}

                delegate: Item {
                    id: itemRow
                    required property var modelData

                    readonly property bool locked: root.lockedIds.indexOf(itemRow.modelData.id) !== -1
                    readonly property var subtitle: root.subtitleFor(itemRow.modelData)
                    readonly property bool columned: Array.isArray(subtitle)
                    readonly property bool selected: itemRow.locked
                        || root.checkedIds.indexOf(itemRow.modelData.id) !== -1

                    width: list.width
                    height: root.rowHeight
                    opacity: itemRow.locked ? 0.55 : 1

                    Rectangle {
                        anchors.fill: parent
                        anchors.leftMargin: Theme.space.sm
                        anchors.rightMargin: Theme.space.sm
                        radius: Theme.radius.sm
                        color: (rowArea.containsMouse && !itemRow.locked) ? Theme.stateHover : "transparent"
                        Behavior on color { ColorAnimation { duration: Theme.dur.md } }
                    }

                    IconTile {
                        id: artBox
                        visible: root.artVisible
                        anchors.left: parent.left
                        anchors.leftMargin: Theme.space.md
                        anchors.verticalCenter: parent.verticalCenter
                        width: Theme.scaled(56)
                        height: Theme.scaled(32)
                        source: itemRow.modelData.image || ""
                        monogram: itemRow.modelData.title || "?"
                        badge: itemRow.modelData.short || ""
                    }

                    Column {
                        anchors.left: root.artVisible ? artBox.right : parent.left
                        anchors.leftMargin: Theme.space.md
                        anchors.right: trailing.active ? trailing.left : root.removable ? removeBtn.left : check.left
                        anchors.rightMargin: Theme.space.md
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 1

                        Text {
                            width: parent.width
                            text: itemRow.modelData.title || itemRow.modelData.id
                            color: Theme.text
                            font.pixelSize: Theme.type.body.size
                            elide: Text.ElideRight
                        }

                        Text {
                            width: parent.width
                            visible: !itemRow.columned && text !== ""
                            text: itemRow.columned ? "" : itemRow.subtitle
                            color: Theme.textSubtle
                            font.pixelSize: Theme.type.caption.size
                            elide: Text.ElideRight
                        }

                        Row {
                            visible: itemRow.columned
                            spacing: Theme.space.sm

                            Repeater {
                                model: itemRow.columned ? itemRow.subtitle : []

                                Row {
                                    id: part
                                    required property string modelData
                                    required property int index
                                    readonly property bool separated: index < itemRow.subtitle.length - 1

                                    spacing: Theme.space.sm

                                    Text {
                                        width: root.subtitleWidths[part.index] || implicitWidth
                                        horizontalAlignment: part.separated ? Text.AlignRight : Text.AlignLeft
                                        text: part.modelData
                                        color: Theme.textSubtle
                                        font.pixelSize: Theme.type.caption.size
                                    }

                                    Text {
                                        visible: part.separated
                                        text: "·"
                                        color: Theme.textSubtle
                                        font.pixelSize: Theme.type.caption.size
                                    }
                                }
                            }
                        }
                    }

                    Loader {
                        id: trailing
                        active: root.rowTrailing !== null
                        sourceComponent: root.rowTrailing
                        z: 2
                        anchors.right: check.left
                        anchors.rightMargin: Theme.space.md
                        anchors.verticalCenter: parent.verticalCenter
                        onLoaded: item.entry = Qt.binding(() => itemRow.modelData)
                    }

                    IconButton {
                        id: removeBtn
                        icon: "close"
                        size: 24
                        danger: true
                        z: 2
                        visible: root.removable
                        anchors.right: parent.right
                        anchors.rightMargin: Theme.space.md
                        anchors.verticalCenter: parent.verticalCenter
                        opacity: rowArea.containsMouse || hovered || InputMode.keyFocus(rowArea) || InputMode.keyFocus(removeBtn) ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
                        onClicked: root.removeRequested(itemRow.modelData.id)
                    }

                    M3Checkbox {
                        id: check
                        visible: !root.readOnly
                        round: root.single
                        anchors.right: parent.right
                        anchors.rightMargin: Theme.space.lg
                        anchors.verticalCenter: parent.verticalCenter
                        checked: itemRow.selected
                    }

                    PressArea {
                        id: rowArea
                        anchors.fill: parent
                        enabled: (!root.readOnly || root.removable) && !itemRow.locked
                        hoverEnabled: enabled
                        cursorShape: (root.readOnly || itemRow.locked) ? Qt.ArrowCursor : Qt.PointingHandCursor
                        onActivated: if (!root.readOnly) root.toggle(itemRow.modelData.id)
                    }

                    HoverHandler {
                        id: lockHover
                        enabled: itemRow.locked && root.lockedHint !== ""
                    }

                    Tooltip {
                        text: root.lockedHint
                        tipVisible: lockHover.hovered
                    }
                }
            }
        }
    }
}

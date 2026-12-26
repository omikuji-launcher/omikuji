pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

FieldSurface {
    id: root

    property var rows: []
    property int topRarity: 0
    property var rarityColors: ({})
    property var rarityLabels: ({})
    property var pityLabel: pity => pity ? String(pity.pulls) : "-"
    property string emptyText: ""
    property int visibleRows: 10

    readonly property int rowHeight: Theme.scaled(32)
    readonly property bool showsEmpty: rows.length === 0
    readonly property real cellPadding: Theme.space.md
    readonly property int sortIconSize: Theme.scaled(14)
    readonly property var columns: [
        { title: "#", text: row => String(row.number), key: row => row.number },
        { title: qsTr("Pity"), text: row => pityLabel(row.pity), key: row => row.pity ? row.pity.pulls : -1 },
        { title: qsTr("Rarity"), text: row => rarityLabels[row.rarity] || row.rarity + "★", key: row => row.rarity },
        { title: qsTr("Name"), text: row => row.name, key: row => row.name },
        { title: qsTr("Date"), text: row => localTime(row.time), key: row => row.time }
    ]
    readonly property int rarityColumn: 2
    readonly property int nameColumn: 3
    property int sortColumn: 0
    property bool sortDescending: true
    readonly property var sortedRows: {
        const key = columns[sortColumn].key
        const direction = sortDescending ? -1 : 1
        return rows.slice().sort((a, b) => direction * compare(key(a), key(b)) || b.number - a.number)
    }
    readonly property var columnWidths: {
        const widths = columns.map(column => metrics.advanceWidth(column.title) + Theme.space.xs + sortIconSize)
        for (const row of rows)
            cells(row).forEach((text, i) => widths[i] = Math.max(widths[i], metrics.advanceWidth(text)))
        const padded = widths.map(width => Math.ceil(width) + cellPadding * 2)
        const others = padded.reduce((sum, width, i) => i === nameColumn ? sum : sum + width, 0)
        padded[nameColumn] = Math.max(0, table.width - others)
        return padded
    }

    height: showsEmpty ? rowHeight * 3
        : (Math.min(rows.length, visibleRows) + 1) * rowHeight + table.anchors.margins * 2

    function cells(row) {
        return columns.map(column => column.text(row))
    }

    function localTime(time) {
        return time.endsWith("Z") ? Qt.formatDateTime(new Date(time), "yyyy-MM-dd HH:mm:ss") : time
    }

    function compare(a, b) {
        return typeof a === "string" ? a.localeCompare(b) : a - b
    }

    function sortBy(column) {
        sortDescending = column === sortColumn ? !sortDescending : column !== nameColumn
        sortColumn = column
    }

    function rarityColor(rarity) {
        const color = rarityColors[rarity]
        return color ? Theme.readable(Qt.color(color)) : Theme.textMuted
    }

    component Cells: Row {
        id: line

        required property var texts
        property color tone: Theme.textMuted
        property color nameTone: tone
        property int weight: Font.Normal

        Repeater {
            model: line.texts

            Text {
                required property string modelData
                required property int index

                width: root.columnWidths[index]
                height: root.rowHeight
                leftPadding: root.cellPadding
                rightPadding: root.cellPadding
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                text: modelData
                color: index === root.rarityColumn || index === root.nameColumn ? line.nameTone : line.tone
                font.pixelSize: metrics.font.pixelSize
                font.weight: line.weight
            }
        }
    }

    FontMetrics {
        id: metrics
        font.pixelSize: Theme.type.label.size
        font.weight: Font.DemiBold
    }

    EmptyState {
        anchors.fill: parent
        visible: root.showsEmpty
        icon: "history"
        artSize: Theme.scaled(28)
        textSize: Theme.type.body.size
        text: root.emptyText
    }

    WheelSink {
        anchors.fill: parent
    }

    Item {
        id: table
        anchors.fill: parent
        anchors.margins: Theme.space.xs
        visible: !root.showsEmpty

        Row {
            id: header

            Repeater {
                model: root.columns

                PressArea {
                    id: heading
                    required property var modelData
                    required property int index

                    readonly property bool sorted: index === root.sortColumn

                    width: root.columnWidths[index]
                    height: root.rowHeight
                    hoverEnabled: true
                    ringRadius: Theme.radius.xs
                    onActivated: root.sortBy(index)

                    Text {
                        id: headingText
                        anchors.left: parent.left
                        anchors.leftMargin: root.cellPadding
                        anchors.verticalCenter: parent.verticalCenter
                        text: heading.modelData.title
                        color: heading.sorted || heading.containsMouse ? Theme.text : Theme.textMuted
                        font.pixelSize: metrics.font.pixelSize
                        font.weight: Font.DemiBold
                    }

                    SvgIcon {
                        anchors.left: headingText.right
                        anchors.leftMargin: Theme.space.xs
                        anchors.verticalCenter: parent.verticalCenter
                        visible: heading.sorted
                        name: "chevron_left"
                        size: root.sortIconSize
                        color: Theme.text
                        rotation: root.sortDescending ? -90 : 90
                    }
                }
            }
        }

        ListView {
            id: list
            anchors.top: header.bottom
            anchors.bottom: parent.bottom
            width: parent.width
            keyNavigationEnabled: false
            currentIndex: -1
            clip: true
            model: root.sortedRows
            boundsBehavior: Flickable.StopAtBounds

            ThinScrollBar.vertical: ThinScrollBar {}

            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index

                readonly property bool resetsPity: modelData.rarity >= root.topRarity && modelData.pity !== null

                width: list.width
                height: root.rowHeight
                radius: Theme.radius.xs
                color: index % 2 === 0 ? Theme.alpha(Theme.text, 0.07) : "transparent"

                Cells {
                    texts: root.cells(row.modelData)
                    nameTone: root.rarityColor(row.modelData.rarity)
                    weight: row.resetsPity ? Font.DemiBold : Font.Normal
                }
            }
        }

        Repeater {
            model: root.columns.length - 1

            Rectangle {
                required property int index

                x: root.columnWidths.slice(0, index + 1).reduce((sum, width) => sum + width, 0)
                width: 1
                height: table.height
                color: Theme.separator
            }
        }
    }
}

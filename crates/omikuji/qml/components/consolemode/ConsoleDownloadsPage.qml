pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: page

    property var downloadModel: null
    property var gameModel: null
    property real sideMargin: 64
    property real bottomInset: 0
    readonly property real artHeight: height * 0.62

    signal pauseRequested(string id, string displayName)
    signal cancelRequested(string id, string displayName)

    readonly property string heroId: downloadModel ? downloadModel.heroId : ""
    readonly property int queuedCount: downloadModel ? downloadModel.queuedCount : 0
    readonly property int failedCount: downloadModel ? downloadModel.failedCount : 0
    readonly property int completedCount: downloadModel ? downloadModel.completedCount : 0

    property int gameRevision: 0

    function artFor(gameId, fallback) {
        page.gameRevision
        const game = gameModel && gameId !== "" ? gameModel.get_game(gameModel.index_of_id(gameId)) : null
        return game && game.banner ? game.banner : fallback
    }

    Connections {
        target: page.gameModel
        function onDataChanged() { page.gameRevision++ }
        function onModelReset() { page.gameRevision++ }
    }

    component SectionHeader: Row {
        id: header
        property string title
        property int count
        property color tone: Theme.text
        spacing: 12

        Text {
            id: headerTitle
            text: header.title
            color: header.tone
            font.pixelSize: Theme.consoleType.headline.size
            font.weight: Font.DemiBold
        }

        Text {
            anchors.baseline: headerTitle.baseline
            text: "(" + header.count + ")"
            color: Theme.textMuted
            font.pixelSize: Theme.consoleType.label.size
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
    }

    Repeater {
        model: page.downloadModel
        delegate: ConsoleDownloadHero {
            id: heroItem
            width: page.width
            height: page.height
            downloadModel: page.downloadModel
            pageVisible: page.visible
            sideMargin: page.sideMargin
            artHeight: page.artHeight
            visible: heroItem.id === page.heroId
            art: page.artFor(heroItem.gameId, heroItem.banner)
            onPauseRequested: (id, displayName) => page.pauseRequested(id, displayName)
            onCancelRequested: (id, displayName) => page.cancelRequested(id, displayName)
        }
    }

    Flickable {
        id: lists
        anchors.fill: parent
        anchors.topMargin: page.artHeight * 0.9
        anchors.bottomMargin: page.bottomInset
        contentHeight: listColumn.implicitHeight + 40
        clip: true
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: listColumn
            x: page.sideMargin
            width: lists.width - page.sideMargin * 2
            spacing: 18

            SectionHeader {
                title: qsTr("Up Next")
                count: page.queuedCount
            }

            Text {
                text: qsTr("There are no downloads in the queue")
                color: Theme.textMuted
                font.pixelSize: Theme.consoleType.label.size
                visible: page.queuedCount === 0
            }

            Repeater {
                model: page.downloadModel
                delegate: ConsoleDownloadRow {
                    id: queuedRow
                    width: listColumn.width
                    downloadModel: page.downloadModel
                    visible: (queuedRow.status === "Queued" || queuedRow.isPaused) && queuedRow.id !== page.heroId
                    art: page.artFor(queuedRow.gameId, queuedRow.banner)
                    onCancelRequested: (id, displayName) => page.cancelRequested(id, displayName)
                }
            }

            SectionHeader {
                topPadding: 24
                title: qsTr("Failed")
                count: page.failedCount
                tone: Theme.error
                visible: page.failedCount > 0
            }

            Repeater {
                model: page.downloadModel
                delegate: ConsoleDownloadRow {
                    id: failedRow
                    width: listColumn.width
                    downloadModel: page.downloadModel
                    visible: failedRow.isFailed
                    art: page.artFor(failedRow.gameId, failedRow.banner)
                    onCancelRequested: (id, displayName) => page.cancelRequested(id, displayName)
                }
            }

            Item {
                width: listColumn.width
                height: clearButton.height
                visible: page.completedCount > 0

                SectionHeader {
                    anchors.verticalCenter: parent.verticalCenter
                    title: qsTr("Completed")
                    count: page.completedCount
                }

                ConsoleButton {
                    id: clearButton
                    anchors.right: parent.right
                    text: qsTr("Clear All")
                    onClicked: page.downloadModel.clear_completed()
                }
            }

            Repeater {
                model: page.downloadModel
                delegate: ConsoleDownloadRow {
                    id: doneRow
                    width: listColumn.width
                    downloadModel: page.downloadModel
                    visible: doneRow.isDone
                    art: page.artFor(doneRow.gameId, doneRow.banner)
                    onCancelRequested: (id, displayName) => page.cancelRequested(id, displayName)
                }
            }
        }
    }
}

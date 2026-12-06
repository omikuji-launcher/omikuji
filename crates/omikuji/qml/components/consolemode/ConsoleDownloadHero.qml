pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Format.js" as Format

Item {
    id: hero

    required property string id
    required property string gameId
    required property string displayName
    required property string banner
    required property string status
    required property real progress
    required property real speed
    required property real bytesDownloaded
    required property real bytesTotal

    property url art: banner
    property var downloadModel: null
    property bool pageVisible: true
    required property real artHeight
    property real sideMargin: 64

    signal pauseRequested(string id, string displayName)
    signal cancelRequested(string id, string displayName)

    readonly property bool isPaused: status === "Paused"
    readonly property bool isUninterruptible: status === "Extracting"

    function _statusText() {
        switch (status) {
        case "Paused": return qsTr("Paused")
        case "Verifying": return qsTr("Verifying files")
        case "Extracting": return qsTr("Extracting files")
        case "Patching": return qsTr("Patching files")
        case "Queued": return qsTr("Waiting to start")
        }
        return qsTr("Downloading data")
    }

    function _footerText() {
        if (isPaused) return qsTr("Paused")
        if (isUninterruptible || stats.etaSeconds < 0) return qsTr("Estimating time remaining")
        return qsTr("Estimated %1 remaining").arg(Format.formatEta(stats.etaSeconds))
    }

    DownloadStats {
        id: stats
        downloadModel: hero.downloadModel
        running: hero.visible && hero.pageVisible
        fallbackSpeed: hero.speed
        bytesLeft: hero.bytesTotal - hero.bytesDownloaded
    }

    Image {
        id: art
        width: parent.width
        height: hero.artHeight
        source: hero.art
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        opacity: art.status === Image.Ready ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.dur.xxl; easing.type: Theme.ease.standard } }

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.45; color: "transparent" }
                GradientStop { position: 0.8; color: Theme.alpha(Theme.surface, 0.75) }
                GradientStop { position: 0.95; color: Theme.surface }
            }
        }

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: Theme.alpha(Theme.surface, 0.45) }
                GradientStop { position: 0.5; color: "transparent" }
            }
        }
    }

    ShadowedText {
        anchors.left: parent.left
        anchors.leftMargin: hero.sideMargin
        anchors.right: card.left
        anchors.rightMargin: 48
        anchors.verticalCenter: card.verticalCenter
        text: hero.displayName
        color: Theme.text
        font.pixelSize: Theme.consoleType.hero.size
        font.weight: Theme.consoleType.hero.weight
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
    }

    component StatCell: Row {
        id: cell
        property string icon
        property string label
        property string value
        property color tone: Theme.accent
        spacing: 10

        SvgIcon {
            name: cell.icon
            size: Theme.consoleType.micro.size
            color: cell.tone
        }

        Column {
            spacing: 4
            CapsLabel {
                text: cell.label
                color: cell.tone
                size: Theme.consoleType.micro.size * 0.85
            }
            Text {
                text: cell.value
                color: Theme.text
                font.pixelSize: Theme.consoleType.label.size
                font.weight: Font.DemiBold
            }
        }
    }

    Rectangle {
        id: card
        anchors.right: parent.right
        anchors.rightMargin: 40
        y: hero.artHeight * 0.3
        width: 640
        height: cardColumn.implicitHeight + 56
        radius: Theme.radius.xl
        color: Theme.alpha(Theme.surface, 0.94)

        Column {
            id: cardColumn
            anchors.fill: parent
            anchors.margins: 28
            spacing: 18

            Row {
                id: statsRow
                readonly property real cellWidth: (width - spacing * 2) / 3
                width: parent.width
                spacing: 24
                bottomPadding: 10

                StatCell {
                    width: statsRow.cellWidth
                    icon: "equalizer"
                    label: qsTr("Network")
                    value: hero.isPaused ? "—" : Format.formatSpeed(stats.netBps)
                }
                StatCell {
                    width: statsRow.cellWidth
                    icon: "trending_up"
                    label: qsTr("Peak")
                    value: Format.formatSpeed(stats.peakBps)
                }
                StatCell {
                    width: statsRow.cellWidth
                    icon: "hard_drive"
                    tone: Theme.secondary
                    label: qsTr("Disk usage")
                    value: hero.isPaused ? "—" : Format.formatSpeed(stats.diskBps)
                }
            }

            Item {
                width: parent.width
                height: progressLabel.implicitHeight

                Text {
                    id: progressLabel
                    text: hero._statusText()
                    color: hero.isUninterruptible ? Theme.warning : Theme.text
                    font.pixelSize: Theme.consoleType.label.size
                    font.weight: Font.DemiBold
                }

                Text {
                    anchors.right: parent.right
                    text: hero.bytesTotal > 0
                        ? Format.formatBytes(hero.bytesDownloaded) + " / " + Format.formatBytes(hero.bytesTotal)
                        : Math.round(hero.progress) + "%"
                    color: Theme.textMuted
                    font.pixelSize: Theme.consoleType.label.size
                    font.weight: Font.DemiBold
                }
            }

            LinearProgress {
                width: parent.width
                value: hero.progress / 100
                paused: hero.isPaused
                animate: hero.pageVisible
            }

            Item {
                width: parent.width
                height: pauseButton.height

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: hero._footerText()
                    color: Theme.textMuted
                    font.pixelSize: Theme.consoleType.label.size
                }

                Row {
                    anchors.right: parent.right
                    spacing: 12

                    ConsoleIconButton {
                        id: pauseButton
                        width: 48
                        height: 48
                        faceColor: Theme.alpha(Theme.text, 0.08)
                        enabled: !hero.isUninterruptible
                        icon: hero.isPaused ? "play_arrow" : "pause"
                        iconSize: 26
                        iconColor: pauseButton.enabled ? Theme.text : Theme.textFaint
                        hints: [{ button: "south", label: hero.isPaused ? qsTr("Resume") : qsTr("Pause") }]
                        onClicked: {
                            if (hero.isPaused) hero.downloadModel.resume(hero.id)
                            else hero.pauseRequested(hero.id, hero.displayName)
                        }
                    }

                    ConsoleIconButton {
                        width: 48
                        height: 48
                        faceColor: Theme.alpha(Theme.error, 0.12)
                        icon: "close"
                        iconSize: 26
                        iconColor: Theme.error
                        hints: [{ button: "south", label: qsTr("Cancel"), tone: "danger" }]
                        onClicked: hero.cancelRequested(hero.id, hero.displayName)
                    }
                }
            }
        }
    }
}

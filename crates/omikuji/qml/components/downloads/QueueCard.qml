import QtQuick
import omikuji 1.0
import QtQuick.Layouts
import "../lib/Format.js" as Format

ReorderRow {
    id: card

    required property string id
    required property string displayName
    required property string banner
    required property string status
    required property string kind
    required property real progress
    required property real bytesDownloaded
    required property real bytesTotal

    property var downloadModel: null

    signal cancelRequested(string id, string displayName)

    readonly property bool isPaused: status === "Paused"
    readonly property bool isWaiting: status === "Queued" || isPaused
    readonly property bool hasProgress: isPaused && bytesDownloaded > 0

    implicitHeight: 96
    liftScale: 1

    Squircle {
        anchors.fill: parent
        radius: Theme.radius.lg
        smoothing: 0.75
        fillColor: card.raised ? Theme.mix(Theme.cardBg, Theme.text, 0.08) : Theme.cardBg
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: Theme.space.md
        anchors.leftMargin: card.reorderable ? card.contentInset : Theme.space.md
        spacing: Theme.space.lg

        BannerThumb {
            Layout.preferredWidth: 128
            Layout.fillHeight: true
            source: card.banner
            cornerRadius: Theme.radius.md
            fallbackFrom: card.displayName
            fallbackTextSize: Theme.type.headline.size
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignVCenter
            spacing: Theme.space.xs

            Text {
                Layout.fillWidth: true
                text: card.displayName
                color: Theme.text
                font.pixelSize: Theme.type.title.size
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: Theme.space.sm

                KindChip { kind: card.kind }

                Text {
                    Layout.fillWidth: true
                    text: card.metaLine()
                    color: Theme.textMuted
                    font.pixelSize: Theme.type.label.size
                    elide: Text.ElideRight
                }
            }

            LinearProgress {
                Layout.fillWidth: true
                Layout.preferredHeight: 12
                visible: card.hasProgress
                value: card.progress / 100
                paused: true
                animate: false
                trackWidth: 3
                handleWidth: 3
                handleHeight: 12
                handleMargins: 2
            }
        }

        IconButton {
            icon: "play_arrow"
            size: 36
            visible: card.isPaused
            onClicked: card.downloadModel.resume(card.id)
        }

        IconButton {
            icon: "close"
            size: 36
            danger: true
            onClicked: card.cancelRequested(card.id, card.displayName)
        }
    }

    function metaLine() {
        const parts = []
        if (isPaused) parts.push(DownloadStatusLabels.label(status))
        if (hasProgress && bytesTotal > 0) parts.push(Format.formatBytes(bytesDownloaded) + " / " + Format.formatBytes(bytesTotal))
        else if (hasProgress) parts.push(Format.formatBytes(bytesDownloaded))
        else if (bytesTotal > 0) parts.push(Format.formatBytes(bytesTotal))
        return parts.join("  ·  ")
    }
}

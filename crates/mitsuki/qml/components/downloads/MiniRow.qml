import QtQuick
import mitsuki 1.0
import QtQuick.Layouts
import "../lib/Format.js" as Format

Item {
    id: row

    required property string id
    required property string source
    required property string displayName
    required property string banner
    required property string status
    required property string kind
    required property real bytesDownloaded
    required property real bytesTotal
    required property string error

    property var downloadModel: null

    implicitHeight: 58 + (errorNote.visible ? errorNote.height + Theme.space.sm : 0)

    readonly property bool isFailed: status === "Failed"
    readonly property bool isCancelled: status === "Cancelled"
    readonly property bool isDone: status === "Completed" || isCancelled

    RowLayout {
        id: mainRow
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: Theme.space.md
        anchors.rightMargin: Theme.space.md
        height: 58
        spacing: Theme.space.md

        BannerThumb {
            Layout.preferredWidth: 76
            Layout.preferredHeight: 42
            source: row.banner
            cornerRadius: Theme.radius.sm
            fallbackFrom: row.displayName
            fallbackTextSize: 18
        }

        Text {
            text: row.displayName
            color: Theme.text
            font.pixelSize: Theme.type.body.size
            font.weight: Font.Medium
            elide: Text.ElideRight
            Layout.maximumWidth: parent.width * 0.45
        }

        KindChip {
            visible: !row.isDone
            kind: row.kind
        }

        Text {
            Layout.fillWidth: true
            text: row.metaLine()
            color: row.isFailed ? Theme.error : Theme.textMuted
            font.pixelSize: Theme.type.caption.size
            elide: Text.ElideRight
        }

        IconButton {
            icon: "sync"
            size: 32
            visible: row.isFailed
            onClicked: if (row.downloadModel) row.downloadModel.retry(row.id)
        }

        IconButton {
            icon: "close"
            size: 32
            onClicked: if (row.downloadModel) row.downloadModel.dismiss(row.id)
        }
    }

    NoteChip {
        id: errorNote
        anchors.top: mainRow.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: Theme.space.md
        anchors.rightMargin: Theme.space.md
        visible: row.isFailed && row.error !== ""
        text: row.error
        icon: "error"
        tone: Theme.error
    }

    function metaLine() {
        const label = DownloadStatusLabels.label(status)
        if (isFailed) return label
        const size = isCancelled ? bytesDownloaded : (bytesTotal > 0 ? bytesTotal : bytesDownloaded)
        return (size > 0 ? Format.formatBytes(size) + "  ·  " : "") + label
    }
}

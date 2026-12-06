import QtQuick
import omikuji 1.0
import "../lib/Format.js" as Format

Item {
    id: row

    required property string id
    required property string gameId
    required property string displayName
    required property string banner
    required property string status
    required property real bytesDownloaded
    required property real bytesTotal
    required property string error

    property url art: banner
    property var downloadModel: null

    signal cancelRequested(string id, string displayName)

    readonly property bool isPaused: status === "Paused"
    readonly property bool isFailed: status === "Failed"
    readonly property bool isDone: status === "Completed" || status === "Cancelled"

    readonly property bool navigable: visible
    readonly property real navRingRadius: Theme.radius.lg

    readonly property var hints: {
        const out = []
        if (isPaused) out.push({ button: "south", label: qsTr("Resume") })
        if (isFailed) out.push({ button: "south", label: qsTr("Retry") })
        out.push(isDone || isFailed
            ? { button: "west", label: qsTr("Remove") }
            : { button: "west", label: qsTr("Cancel"), tone: "danger" })
        return out
    }

    function navActivate() {
        if (isPaused) downloadModel.resume(id)
        else if (isFailed) downloadModel.retry(id)
    }

    function navSecondary() {
        if (isDone || isFailed) downloadModel.dismiss(id)
        else cancelRequested(id, displayName)
    }

    function _bytesLine() {
        if (bytesTotal <= 0) return bytesDownloaded > 0 ? Format.formatBytes(bytesDownloaded) : ""
        const done = isDone ? bytesTotal : bytesDownloaded
        return qsTr("%1 / %2 downloaded").arg(Format.formatBytes(done)).arg(Format.formatBytes(bytesTotal))
    }

    function _statusText() {
        switch (status) {
        case "Paused": return qsTr("Paused")
        case "Failed": return qsTr("Failed")
        case "Completed": return qsTr("Completed")
        case "Cancelled": return qsTr("Cancelled")
        }
        return qsTr("Queued")
    }

    implicitHeight: 98

    BannerThumb {
        id: thumb
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        width: 208
        height: parent.height
        source: row.art
        cornerRadius: Theme.radius.lg
        fallbackFrom: row.displayName
        fallbackTextSize: Theme.consoleType.display.size
    }

    Column {
        anchors.left: thumb.right
        anchors.leftMargin: 36
        anchors.right: statusLabel.left
        anchors.rightMargin: 36
        anchors.verticalCenter: parent.verticalCenter
        spacing: 6

        Text {
            width: parent.width
            text: row.displayName
            color: Theme.text
            font.pixelSize: Theme.consoleType.title.size
            font.weight: Font.Medium
            elide: Text.ElideRight
        }

        CapsLabel {
            width: parent.width
            text: row.isFailed && row.error !== "" ? row.error : row._bytesLine()
            color: row.isFailed ? Theme.error : Theme.textMuted
            size: Theme.consoleType.micro.size
            elide: Text.ElideRight
            visible: text !== ""
        }
    }

    CapsLabel {
        id: statusLabel
        anchors.right: parent.right
        anchors.rightMargin: 24
        anchors.verticalCenter: parent.verticalCenter
        text: row._statusText()
        color: row.isFailed ? Theme.error : Theme.textMuted
        size: Theme.consoleType.micro.size
    }
}

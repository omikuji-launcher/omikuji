import QtQuick

QtObject {
    id: stats

    property var downloadModel: null
    property bool running: false
    property real fallbackSpeed: 0
    property real bytesLeft: 0

    property var netSamples: []
    property var diskSamples: []
    property real progressBps: 0
    property real etaSeconds: -1

    readonly property real netBps: netSamples.length > 0 ? netSamples[netSamples.length - 1] : fallbackSpeed
    readonly property real diskBps: diskSamples.length > 0 ? diskSamples[diskSamples.length - 1] : 0
    readonly property real peakBps: Math.max(netBps, ...netSamples)
    readonly property real etaBps: progressBps > 0 ? progressBps : fallbackSpeed

    readonly property Timer _poll: Timer {
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: stats.running && stats.downloadModel !== null
        onTriggered: {
            const history = JSON.parse(stats.downloadModel.speedHistoryJson())
            stats.netSamples = history.net
            stats.diskSamples = history.disk
            stats.progressBps = history.progress_bps
            stats.etaSeconds = stats.etaBps > 0 && stats.bytesLeft > 0 ? stats.bytesLeft / stats.etaBps : -1
        }
    }
}

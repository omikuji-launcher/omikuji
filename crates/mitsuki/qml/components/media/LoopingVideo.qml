import QtQuick
import QtMultimedia

VideoOutput {
    id: root

    property string file: ""
    property bool playing: true
    property bool ready: false
    property bool failed: false

    fillMode: VideoOutput.PreserveAspectCrop

    function _sync() {
        if (root.playing) player.play()
        else player.pause()
    }

    onPlayingChanged: _sync()
    Component.onCompleted: _sync()

    MediaPlayer {
        id: player
        source: root.file
        videoOutput: root
        loops: MediaPlayer.Infinite
        onPositionChanged: (position) => { if (position > 0) root.ready = true }
        onErrorOccurred: (error, message) => {
            console.warn("background video:", message)
            root.failed = true
        }
    }
}

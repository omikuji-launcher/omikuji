import QtQuick

QtObject {
    id: root

    property var gameModel: null
    readonly property int draftRevision: 0

    signal install_size_result(string requestId, string payload)

    function list_runners() { return root.gameModel ? root.gameModel.list_runners() : "[]" }
    function disk_free_space(path) { return root.gameModel ? root.gameModel.disk_free_space(path) : "-1" }
    function disk_total_space(path) { return root.gameModel ? root.gameModel.disk_total_space(path) : "-1" }
    function is_tmpfs(path) { return false }
    function expandVars(text) { return root.gameModel ? root.gameModel.expandVars(text) : text }

    function replySize(requestId, size) {
        _sizeReply.requestId = requestId
        _sizeReply.payload = JSON.stringify(size)
        _sizeReply.restart()
    }

    readonly property Timer _sizeReply: Timer {
        property string requestId: ""
        property string payload: ""
        interval: 700
        onTriggered: root.install_size_result(requestId, payload)
    }
}

import QtQuick

QtObject {
    id: counter

    property var model: null
    property int count: 0

    function sync() { counter.count = counter.model ? counter.model.rowCount() : 0 }

    onModelChanged: sync()
    Component.onCompleted: sync()

    readonly property Connections _watch: Connections {
        target: counter.model
        function onModelReset() { counter.sync() }
        function onRowsInserted() { counter.sync() }
        function onRowsRemoved() { counter.sync() }
    }
}

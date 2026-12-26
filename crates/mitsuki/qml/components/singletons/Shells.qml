pragma Singleton

import QtQuick

QtObject {
    function options() {
        return [
            { label: qsTr("Desktop"), value: "desktop", description: qsTr("A sidebar and your games in a grid.") },
            { label: qsTr("Showcase"), value: "showcase", description: qsTr("One game at a time with its artwork as the background.") },
            { label: qsTr("Console"), value: "console", description: qsTr("Fullscreen and made for controllers.") }
        ]
    }

    function indexOf(shell) {
        return Math.max(0, options().findIndex(option => option.value === shell))
    }
}

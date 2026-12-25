pragma Singleton

import QtQuick

QtObject {
    function options() {
        return [
            { label: qsTr("Floating"), value: "floating" },
            { label: qsTr("Docked"), value: "docked" }
        ]
    }

    function alignments() {
        return [
            { label: qsTr("Top"), value: "top" },
            { label: qsTr("Center"), value: "center" },
            { label: qsTr("Bottom"), value: "bottom" }
        ]
    }

    function frostQualities() {
        return [
            { label: qsTr("Low"), value: "low" },
            { label: qsTr("Medium"), value: "medium" },
            { label: qsTr("High"), value: "high" }
        ]
    }
}

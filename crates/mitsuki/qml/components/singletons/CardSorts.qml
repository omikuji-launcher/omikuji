pragma Singleton

import QtQuick

QtObject {
    function options() {
        return [
            { label: qsTr("Date added"), value: "default" },
            { label: qsTr("Name A-Z"), value: "a-z" },
            { label: qsTr("Name Z-A"), value: "z-a" },
            { label: qsTr("Custom"), value: "custom" }
        ]
    }
}

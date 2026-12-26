pragma Singleton

import QtQuick

QtObject {
    function options() {
        return [
            { label: qsTr("Wave"), value: "wave" },
            { label: qsTr("Metaballs"), value: "metaballs" },
            { label: qsTr("Veins"), value: "veins" },
            { label: qsTr("Aurora"), value: "aurora" },
            { label: qsTr("Sakura"), value: "sakura" },
            { label: qsTr("Lantern river"), value: "lantern" },
            { label: qsTr("Hero"), value: "hero" }
        ]
    }
}

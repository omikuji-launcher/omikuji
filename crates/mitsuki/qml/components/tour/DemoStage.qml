pragma ComponentBehavior: Bound

import QtQuick

Item {
    id: root

    required property string demo
    required property Item pageArea
    property var gameModel: null
    property var defaults: null
    property int runnersVersion: 0
    property real cardZoom: 1.0
    property string cardStyle: "normal"
    property int cardSpacing: 16
    property string cardFlow

    readonly property var _demos: ({ epic: epicStore, gacha: gachaStore, library: library })

    Component { id: epicStore; DemoEpicStore { stage: root } }
    Component { id: gachaStore; DemoGachaStore { stage: root } }
    Component { id: library; DemoLibrary { stage: root } }

    Loader {
        anchors.fill: parent
        sourceComponent: root._demos[root.demo] || null
    }
}

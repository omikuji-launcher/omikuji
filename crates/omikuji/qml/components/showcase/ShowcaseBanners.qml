pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0

Item {
    id: root

    property var banners: []

    readonly property int dotSize: 6
    readonly property var current: banners[list.currentIndex] || null

    onBannersChanged: {
        list.currentIndex = 0
        list.positionViewAtBeginning()
    }

    function _slide(step) {
        list.currentIndex = (list.currentIndex + step + root.banners.length) % root.banners.length
    }

    HoverHandler { id: hover }

    component SlideButton: Rectangle {
        id: slideButton

        required property int step

        anchors.verticalCenter: parent.verticalCenter
        width: 24
        height: width
        radius: width / 2
        color: Qt.rgba(0, 0, 0, slideArea.containsMouse ? 0.7 : 0.45)
        visible: root.banners.length > 1
        opacity: hover.hovered ? 1 : 0

        Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
        Behavior on color { ColorAnimation { duration: Theme.dur.md } }

        SvgIcon {
            anchors.centerIn: parent
            name: "chevron_left"
            rotation: slideButton.step > 0 ? 180 : 0
            size: 16
            color: "white"
        }

        MouseArea {
            id: slideArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root._slide(slideButton.step)
        }
    }

    Item {
        anchors.fill: parent
        layer.enabled: true
        layer.textureSize: Theme.layerTextureSize(width, height, Screen.devicePixelRatio)
        layer.effect: RoundedRectMask { radius: Theme.radius.md }

        ListView {
            id: list
            anchors.fill: parent
            orientation: ListView.Horizontal
            interactive: false
            keyNavigationEnabled: false
            currentIndex: -1
            model: root.banners
            highlightRangeMode: ListView.StrictlyEnforceRange
            highlightMoveDuration: Theme.motion(320)

            delegate: Image {
                required property var modelData

                width: list.width
                height: list.height
                source: modelData.image
                sourceSize: Theme.layerTextureSize(width, height, Screen.devicePixelRatio)
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                opacity: status === Image.Ready ? 1 : 0

                Behavior on opacity { NumberAnimation { duration: Theme.dur.xl; easing.type: Theme.ease.standard } }
            }
        }
    }

    Timer {
        interval: 6000
        repeat: true
        running: root.enabled && root.visible && root.banners.length > 1
            && !hover.hovered && !area.activeFocus && Qt.application.active
        onTriggered: root._slide(1)
    }

    PressArea {
        id: area
        anchors.fill: parent
        ringRadius: Theme.radius.md
        cursorShape: root.current && root.current.link ? Qt.PointingHandCursor : Qt.ArrowCursor
        onActivated: if (root.current && root.current.link) Qt.openUrlExternally(root.current.link)

        Keys.onPressed: (event) => {
            const step = event.key === Qt.Key_Right ? 1 : event.key === Qt.Key_Left ? -1 : 0
            const next = list.currentIndex + step
            event.accepted = step !== 0 && next >= 0 && next < root.banners.length
            if (event.accepted) list.currentIndex = next
        }
    }

    SlideButton {
        step: -1
        anchors.left: parent.left
        anchors.leftMargin: Theme.space.xs
    }

    SlideButton {
        step: 1
        anchors.right: parent.right
        anchors.rightMargin: Theme.space.xs
    }

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.space.xs
        width: dots.width + Theme.space.xs * 2
        height: dots.height
        radius: height / 2
        color: Qt.rgba(0, 0, 0, 0.45)
        visible: root.banners.length > 1

        Row {
            id: dots
            anchors.centerIn: parent

            Repeater {
                model: root.banners.length

                MouseArea {
                    id: dot

                    required property int index

                    width: root.dotSize * 2
                    height: width
                    cursorShape: Qt.PointingHandCursor
                    onClicked: list.currentIndex = index

                    Rectangle {
                        anchors.centerIn: parent
                        width: root.dotSize
                        height: width
                        radius: width / 2
                        color: Qt.rgba(1, 1, 1, dot.index === list.currentIndex ? 1 : 0.45)
                    }
                }
            }
        }
    }
}

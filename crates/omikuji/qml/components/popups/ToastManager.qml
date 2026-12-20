pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import "../lib/Format.js" as Format

Item {
    id: root

    property int dismissMs: 4500
    property int maxVisible: 5
    readonly property int toastWidth: Theme.scaled(380)
    readonly property int toastSpacing: 10

    property int nextId: 0

    function show(level, title, message) {
        return insert(level, title, message, false, -1)
    }

    function showProgress(level, title, message) {
        return insert(level, title, message, true, 0)
    }

    function update(id, message, progress) {
        let i = indexOfToast(id)
        if (i < 0) return
        toastModel.setProperty(i, "message", String(message || ""))
        if (progress !== undefined) toastModel.setProperty(i, "progress", progress)
    }

    function dismiss(id) {
        let i = indexOfToast(id)
        if (i >= 0) toastModel.remove(i)
    }

    function insert(level, title, message, sticky, progress) {
        while (toastModel.count >= root.maxVisible) {
            toastModel.remove(toastModel.count - 1)
        }
        let id = root.nextId++
        toastModel.insert(0, {
            toastId: id,
            level: String(level || "info"),
            title: String(title || ""),
            message: String(message || ""),
            sticky: sticky === true,
            progress: progress
        })
        return id
    }

    function indexOfToast(id) {
        for (let i = 0; i < toastModel.count; i++) {
            if (toastModel.get(i).toastId === id) return i
        }
        return -1
    }

    ListModel { id: toastModel }

    ListView {
        id: stack
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 18
        width: root.toastWidth
        height: Math.max(40, parent.height - 36)
        spacing: root.toastSpacing
        interactive: false
        clip: false
        model: toastModel

        add: Transition {
            ParallelAnimation {
                NumberAnimation {
                    properties: "opacity"
                    from: 0; to: 1
                    duration: Theme.dur.xl
                    easing.type: Theme.ease.standard
                }
                NumberAnimation {
                    properties: "x"
                    from: stack.width + 24
                    to: 0
                    duration: Theme.motion(260)
                    easing.type: Theme.ease.emphasized
                    easing.overshoot: 1.1
                }
            }
        }

        remove: Transition {
            ParallelAnimation {
                NumberAnimation {
                    properties: "opacity"
                    to: 0
                    duration: Theme.dur.lg
                    easing.type: Easing.InCubic
                }
                NumberAnimation {
                    properties: "x"
                    to: stack.width + 24
                    duration: Theme.dur.lg
                    easing.type: Easing.InCubic
                }
            }
        }

        displaced: Transition {
            NumberAnimation {
                properties: "y"
                duration: Theme.motion(280)
                easing.type: Theme.ease.standard
            }
        }

        delegate: PopupSurface {
            id: toast
            required property int index
            required property int toastId
            required property string level
            required property string title
            required property string message
            required property bool sticky
            required property real progress

            readonly property color levelColor: {
                switch (level) {
                    case "success": return Theme.success
                    case "warning": return Theme.warning
                    case "error":   return Theme.error
                    default:        return Theme.accent
                }
            }
            readonly property string levelIcon: {
                switch (level) {
                    case "success": return "check_circle_fill"
                    case "warning": return "warning_fill"
                    case "error":   return "error_fill"
                    default:        return "info_fill"
                }
            }

            width: root.toastWidth
            height: toastCol.y + toastCol.implicitHeight + 14
            radius: Theme.radius.lg

            SvgIcon {
                id: levelIcon
                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.verticalCenter: closeBtn.verticalCenter
                name: toast.levelIcon
                size: Theme.scaled(24)
                color: toast.levelColor
            }

            Text {
                anchors.left: levelIcon.right
                anchors.leftMargin: 10
                anchors.right: closeBtn.left
                anchors.rightMargin: 8
                anchors.verticalCenter: closeBtn.verticalCenter
                text: toast.title
                color: Theme.text
                font.pixelSize: Theme.type.subtitle.size
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }

            Column {
                id: toastCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                anchors.top: closeBtn.bottom
                anchors.topMargin: 6
                spacing: 6

                Text {
                    width: parent.width
                    text: Format.backticksToRichText(toast.message, Theme.accent, Theme.mono)
                    textFormat: Text.RichText
                    color: Theme.text
                    font.pixelSize: Theme.type.body.size
                    wrapMode: Text.WordWrap
                    visible: text.length > 0
                }

                LinearProgress {
                    width: parent.width
                    visible: toast.progress >= 0
                    value: toast.progress
                    trackWidth: 3
                    handleWidth: 3
                    handleHeight: 12
                    handleMargins: 2
                    fillColor: toast.levelColor
                }
            }

            IconButton {
                id: closeBtn
                icon: "close"
                size: 28
                rounded: true
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 8
                onClicked: toastModel.remove(toast.index)
            }

            // paused while hovered so users can read longer messages
            Timer {
                id: dismissTimer
                interval: root.dismissMs
                running: !hoverArea.containsMouse && !toast.sticky
                repeat: false
                onTriggered: toastModel.remove(toast.index)
            }

            MouseArea {
                id: hoverArea
                anchors.fill: parent
                anchors.rightMargin: closeBtn.width + 8
                hoverEnabled: true
                acceptedButtons: Qt.NoButton
                propagateComposedEvents: true
            }
        }
    }
}

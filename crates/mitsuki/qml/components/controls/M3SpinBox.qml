pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0

Item {
    id: root

    property real from: 0
    property real to: 100
    property real stepSize: 1
    property real value: 0
    property int decimals: 0
    property string zeroPlaceholder: ""
    property string suffix: ""
    property bool highlighted: false
    property bool navigable: true

    signal moved(real value)

    implicitWidth: boxRow.implicitWidth
    implicitHeight: Theme.scaled(36)
    opacity: enabled ? 1 : 0.45

    readonly property real suffixWidth: suffixChip.width
    readonly property Item navFocusTarget: valueInput

    readonly property bool _showingPlaceholder: zeroPlaceholder !== "" && value === 0
    readonly property string _displayText: _showingPlaceholder ? zeroPlaceholder : root.value.toFixed(root.decimals)

    function _clamp(v) { return Number(Math.max(root.from, Math.min(root.to, v)).toFixed(root.decimals)) }
    function _commit(next) {
        if (next !== root.value) root.moved(next)
    }
    function bump(delta) {
        _commit(_clamp(root.value + delta * root.stepSize))
    }

    component StepButton: Item {
        id: btn

        property int direction: 1
        property string icon: "add"
        readonly property bool canStep: direction > 0 ? root.value < root.to : root.value > root.from

        width: Theme.scaled(24)
        height: parent.height
        opacity: canStep ? 1 : 0.4

        Rectangle {
            anchors.centerIn: parent
            width: Theme.scaled(20)
            height: Theme.scaled(20)
            radius: Theme.radius.xs
            color: stepArea.containsPress ? Theme.statePressed
                : stepArea.containsMouse ? Theme.stateHover
                : "transparent"

            Behavior on color { ColorAnimation { duration: Theme.dur.xs } }
        }

        SvgIcon {
            anchors.centerIn: parent
            name: btn.icon
            size: Theme.scaled(14)
            color: stepArea.containsMouse ? Theme.text : Theme.textMuted
        }

        MouseArea {
            id: stepArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: btn.canStep ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: root.bump(btn.direction)
            onPressAndHold: holdTimer.startWith(btn.direction)
            onReleased: holdTimer.stop()
            onExited: holdTimer.stop()
        }
    }

    FieldSurface {
        anchors.fill: parent
        focused: valueInput.activeFocus || root.highlighted
        squareRight: suffixChip.visible
    }

    Row {
        id: boxRow
        anchors.fill: parent
        spacing: 0

        StepButton { direction: -1; icon: "remove" }

        Item {
            width: Math.max(Theme.scaled(44), valueInput.implicitWidth + Theme.space.sm * 2)
            height: parent.height

            TextInput {
                id: valueInput
                anchors.fill: parent
                text: root._displayText
                color: Theme.text
                font.pixelSize: Theme.type.body.size
                horizontalAlignment: TextInput.AlignHCenter
                verticalAlignment: TextInput.AlignVCenter
                selectByMouse: true
                inputMethodHints: root.decimals > 0 ? Qt.ImhFormattedNumbersOnly : Qt.ImhDigitsOnly
                validator: RegularExpressionValidator {
                    regularExpression: root.decimals > 0 ? /[0-9]*[.,]?[0-9]*/ : /[0-9]*/
                }
                onEditingFinished: {
                    let parsed = parseFloat(text.replace(",", "."))
                    if (isNaN(parsed)) parsed = root.from
                    root._commit(root._clamp(parsed))
                    text = Qt.binding(() => root._displayText)
                }
                Keys.onLeftPressed: root.bump(-1)
                Keys.onRightPressed: root.bump(1)
            }
        }

        StepButton { direction: 1; icon: "add" }
    }

    Item {
        id: suffixChip

        anchors.left: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        visible: root.suffix !== "" && !root._showingPlaceholder
        width: visible ? suffixText.implicitWidth + Theme.space.sm * 2 : 0

        Rectangle {
            id: suffixFace
            anchors.fill: parent
            topRightRadius: Theme.radius.sm
            bottomRightRadius: Theme.radius.sm
            color: Theme.alpha(Theme.text, 0.07)
        }

        KeyLip {
            face: suffixFace
            color: Theme.fieldLip
        }

        Text {
            id: suffixText
            anchors.centerIn: parent
            text: root.suffix
            color: Theme.textMuted
            font.pixelSize: Theme.type.label.size
        }
    }

    Timer {
        id: holdTimer
        property int direction: 0
        interval: 80
        repeat: true
        onTriggered: root.bump(direction)
        function startWith(d) { direction = d; start() }
    }
}

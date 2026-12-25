import QtQuick
import omikuji 1.0

Item {
    id: root

    property string text: ""
    property string placeholder: ""
    property string label: ""
    property bool readOnly: false
    property bool secret: false
    property real fieldHeight: 44
    property var gameModel: null
    property bool expandHint: true
    property var expandWith: expandHint && gameModel ? (t) => gameModel.expandVars(t) : null

    readonly property real boxCenterY: field.y + field.height / 2

    signal textEdited(string text)
    signal accepted()

    implicitWidth: Theme.scaled(200)
    implicitHeight: (label ? labelText.height + 4 : 0) + field.height
                    + (hint.visible ? hint.implicitHeight + 3 + Theme.keyDepth : 0)

    onTextChanged: if (input.text !== text) input.text = text

    readonly property bool navigable: !readOnly
    readonly property Item navFocusTarget: input

    FieldLabel {
        id: labelText
        text: root.label
        active: input.activeFocus
        visible: root.label !== ""
    }

    FieldSurface {
        id: field
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.topMargin: root.label ? labelText.height + 4 : 0
        height: Theme.scaled(root.fieldHeight)
        focused: input.activeFocus

        TextInput {
            id: input
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            verticalAlignment: TextInput.AlignVCenter
            color: Theme.text
            font.pixelSize: Theme.type.body.size
            clip: true
            readOnly: root.readOnly
            echoMode: root.secret ? TextInput.Password : TextInput.Normal
            selectionColor: Theme.accent
            selectedTextColor: Theme.accentText
            selectByMouse: true

            onTextEdited: root.textEdited(input.text)
            onAccepted: root.accepted()

            Text {
                anchors.fill: parent
                verticalAlignment: Text.AlignVCenter
                text: root.placeholder
                color: Theme.textSubtle
                font.pixelSize: Theme.type.body.size
                visible: !input.text && !input.activeFocus
            }
        }
    }

    ExpansionHint {
        id: hint
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: field.bottom
        anchors.topMargin: 3 + Theme.keyDepth
        anchors.leftMargin: 2
        source: input.text
        resolver: root.expandWith
        revision: root.gameModel ? root.gameModel.draftRevision : 0
    }
}

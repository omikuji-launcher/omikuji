import QtQuick
import omikuji 1.0

FieldSurface {
    id: root

    property string text: ""
    property string placeholder: ""

    readonly property bool inputFocused: input.activeFocus
    readonly property bool navigable: true
    readonly property Item navFocusTarget: input

    signal textEdited(string text)
    signal dismissed()

    height: 34
    radius: Theme.radius.pill
    focused: inputFocused

    onTextChanged: if (input.text !== text) input.text = text

    function defocus() {
        input.focus = false
    }

    function focusInput() {
        input.forceActiveFocus()
        input.selectAll()
    }

    SvgIcon {
        id: icon
        anchors.left: parent.left
        anchors.leftMargin: Theme.space.md
        anchors.verticalCenter: parent.verticalCenter
        name: "search"
        size: 16
        color: Theme.textSubtle
    }

    TextInput {
        id: input
        anchors.left: icon.right
        anchors.leftMargin: Theme.space.sm
        anchors.right: parent.right
        anchors.rightMargin: Theme.space.md
        anchors.verticalCenter: parent.verticalCenter
        color: Theme.text
        font.pixelSize: Theme.type.body.size
        clip: true
        selectionColor: Theme.accent
        selectedTextColor: Theme.accentText

        onTextChanged: if (text !== root.text) root.textEdited(text)

        Keys.onShortcutOverride: (event) => event.accepted = event.key === Qt.Key_Escape && text !== ""
        Keys.onEscapePressed: {
            text = ""
            root.dismissed()
        }

        Text {
            anchors.fill: parent
            text: root.placeholder
            color: Theme.textSubtle
            font.pixelSize: Theme.type.body.size
            elide: Text.ElideRight
            visible: !input.text && !input.activeFocus
        }
    }
}

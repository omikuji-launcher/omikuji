import QtQuick
import omikuji 1.0
import QtQuick.Controls
import "../lib/Nav.js" as Nav

Popup {
    id: root

    property real zoomValue: 1.0
    property real zoomFrom: Math.min(0.6, root.zoomValue)
    property real zoomTo: Math.max(1.5, root.zoomValue)
    property real zoomStep: 0.05

    property int spacingValue: 16
    property int spacingFrom: Math.min(4, root.spacingValue)
    property int spacingTo: Math.max(40, root.spacingValue)
    property int spacingStep: 2

    property string sortValue: "default"
    property bool showSort: false
    property bool showHiddenValue: false
    property bool showHiddenOption: false
    property string cardStyleValue: "normal"
    property bool cardPlayButtonValue: false
    property bool showCardPlayButton: false

    signal zoomMoved(real value)
    signal spacingMoved(int value)
    signal sortSelected(string value)
    signal showHiddenToggled(bool value)
    signal cardStyleSelected(string value)
    signal cardPlayButtonToggled(bool value)

    padding: 16
    margins: 0
    width: 260
    height: Math.min(implicitHeight, _roomBelow)
    modal: false
    focus: true
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

    readonly property int edgeGap: 4
    readonly property real _roomBelow: parent && parent.Window.height > 0
        ? Math.max(0, (parent.Window.height - edgeGap - parent.mapToItem(null, 0, y).y) / Theme.uiScale)
        : Infinity

    background: PopupSurface {}

    PopupZoom { target: root }

    PopupFocusReturn { popup: root }

    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.dur.sm; easing.type: Theme.ease.standard }
        NumberAnimation { property: "scale"; from: 0.96; to: 1; duration: Theme.dur.sm; easing.type: Theme.ease.standard }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Theme.dur.xs }
    }

    onAboutToShow: optionsFlick.contentY = 0
    onOpened: Nav.focusFirst(contentItem)

    contentItem: Item {
        id: optionsHost
        property bool isDropdownHost: true
        implicitWidth: optionsCol.implicitWidth
        implicitHeight: optionsCol.implicitHeight

        Keys.onPressed: (event) => {
            event.accepted = Nav.hostKey(event, optionsHost, [optionsHost], optionsHost.Window.activeFocusItem)
            Nav.revealAncestors(optionsHost.Window.activeFocusItem, optionsHost)
        }

        Flickable {
            id: optionsFlick
            anchors.fill: parent
            contentWidth: width
            contentHeight: optionsCol.height
            clip: interactive
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height

            Column {
                id: optionsCol
                width: parent.width
                spacing: 14

                M3Slider {
                    width: parent.width
                    label: qsTr("Card size")
                    valueText: Math.round(root.zoomValue * 100) + "%"
                    from: root.zoomFrom
                    to: root.zoomTo
                    stepSize: root.zoomStep
                    value: root.zoomValue
                    onMoved: (val) => root.zoomMoved(val)
                }

                M3Slider {
                    width: parent.width
                    label: qsTr("Card spacing")
                    valueText: Math.round(root.spacingValue) + "px"
                    from: root.spacingFrom
                    to: root.spacingTo
                    stepSize: root.spacingStep
                    value: root.spacingValue
                    onMoved: (val) => root.spacingMoved(Math.round(val))
                }

                Column {
                    width: parent.width
                    spacing: 8
                    visible: root.showSort

                    Text {
                        text: qsTr("Sort by")
                        color: Theme.textMuted
                        font.pixelSize: Theme.type.label.size
                        font.weight: Font.Medium
                    }

                    M3Dropdown {
                        width: parent.width
                        options: CardSorts.options()
                        currentIndex: Math.max(0, options.findIndex(o => o.value === root.sortValue))
                        onSelected: (value) => root.sortSelected(value)
                    }
                }

                Column {
                    width: parent.width
                    spacing: 8

                    Text {
                        text: qsTr("Card style")
                        color: Theme.textMuted
                        font.pixelSize: Theme.type.label.size
                        font.weight: Font.Medium
                    }

                    M3Dropdown {
                        width: parent.width
                        options: CardStyles.options()
                        currentIndex: Math.max(0, options.findIndex(o => o.value === root.cardStyleValue))
                        onSelected: (value) => root.cardStyleSelected(value)
                    }
                }

                LabeledSwitch {
                    width: parent.width
                    visible: root.showHiddenOption
                    label: qsTr("Show hidden games")
                    checked: root.showHiddenValue
                    onToggled: (val) => root.showHiddenToggled(val)
                }

                LabeledSwitch {
                    width: parent.width
                    visible: root.showCardPlayButton
                    label: qsTr("Play button on cards")
                    checked: root.cardPlayButtonValue
                    onToggled: (val) => root.cardPlayButtonToggled(val)
                }
            }
        }

        ScrollEdgeFade {
            anchors.fill: parent
            anchors.margins: -root.padding
            flickable: optionsFlick
            fade: false
        }
    }
}

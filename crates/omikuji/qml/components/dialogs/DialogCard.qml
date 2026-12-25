pragma ComponentBehavior: Bound

import QtQuick
import omikuji 1.0
import QtQuick.Controls
import QtQuick.Effects
import "../lib/Nav.js" as Nav

Item {
    id: root

    anchors.fill: parent
    z: 2000
    enabled: shown

    property bool shown: false
    property string title: ""
    property var titleType: Theme.type.title
    property string errorText: ""
    property bool errorAtTop: true
    property real maxWidth: 440
    property real demandWidth: 0
    readonly property real logDemandWidth: 800
    readonly property real wideDemandWidth: 640
    property var tabs: []
    property int currentTab: 0
    readonly property bool tabbed: tabs.length > 1
    readonly property var _activeTab: tabs.length > 0 ? tabs[Math.min(currentTab, tabs.length - 1)] : null
    readonly property Component _activeBody: _activeTab ? _activeTab.body : body
    property bool scrollable: true
    property bool fillHeight: false
    property real preferredHeight: 560
    property Component body: null
    property Component actions: null
    property Component footerLeft: null
    property Component headerRight: null

    readonly property alias bodyItem: bodyLoader.item
    readonly property alias bodyHeight: bodyFlick.height
    readonly property real maxBodyHeight: Math.max(0, height - resizer.frameMargin - cardWrap.chromeHeight)
    readonly property bool bodyOverflows: cardWrap.bodyNaturalHeight > maxBodyHeight

    signal closeRequested()

    property bool escEnabled: true

    property bool resizable: true
    property bool resizableHeight: true
    property string sizeKey: ""
    property real minWidth: 320
    property real minHeight: 220

    function open() { shown = true }
    function close() { shown = false }

    function _clampBody() {
        const max = Math.max(0, bodyFlick.contentHeight - bodyFlick.height)
        if (bodyFlick.contentY > max) {
            revealAnim.stop()
            bodyFlick.contentY = max
        }
    }

    function revealInBody(item, margin) {
        const to = Nav.revealY(bodyFlick, item, { margin: margin === undefined ? Theme.space.xxl : margin })
        if (to === null) return
        revealAnim.stop()
        revealAnim.to = to
        revealAnim.start()
    }

    NumberAnimation {
        id: revealAnim
        target: bodyFlick
        property: "contentY"
        duration: Theme.dur.xl
        easing.type: Theme.ease.standard
    }

    onCurrentTabChanged: {
        revealAnim.stop()
        bodyFlick.contentY = 0
    }

    function _cycleTab(step) {
        currentTab = (currentTab + step + tabs.length) % tabs.length
    }

    onShownChanged: {
        resizer.markUnsettled()
        if (shown) {
            currentTab = 0
            if (sizeKey !== "") resizer.loadSize()
            OverlayStack.push(root)
        } else {
            OverlayStack.pop(root)
        }
    }

    Component.onDestruction: OverlayStack.pop(root)

    Shortcut {
        sequence: "Escape"
        enabled: root.shown && root.escEnabled && OverlayStack.top === root
        onActivated: root.closeRequested()
    }

    FocusTrap {
        id: focusTrap
        host: root
        scope: cardWrap
        active: root.shown
        sections: [folderTabs, bodyFlick, footerLeftLoader, actionsLoader]
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.scrim
        opacity: root.shown ? 1 : 0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: Theme.dur.xl } }

        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.AllButtons
            onClicked: {
                forceActiveFocus()
                root.closeRequested()
            }
            onWheel: (wheel) => wheel.accepted = true
        }
    }

    Item {
        id: cardWrap
        property bool isDropdownHost: true
        x: Math.round((root.width - width) / 2)
        y: Math.round((root.height - height) / 2 + (root.tabbed ? folderTabs.height / 2 : 0))
        width: sizeMorph.width
        height: sizeMorph.height

        SizeMorph {
            id: sizeMorph
            targetWidth: resizer.widthFor(Theme.scaled(root.maxWidth))
            targetHeight: resizer.heightFor(root.fillHeight ? Theme.scaled(root.preferredHeight) : cardWrap.naturalHeight)
            animated: root.shown && resizer.settled
        }

        opacity: root.shown ? 1 : 0
        scale: root.shown ? 1 : 0.96
        visible: opacity > 0.01

        Keys.onPressed: (event) => {
            const step = Nav.tabCycleStep(event)
            if (step === 0 || !root.tabbed || !focusTrap.onTop) {
                focusTrap.handleKey(event)
                return
            }
            root._cycleTab(step)
            event.accepted = true
        }

        readonly property bool footerActive: actionsLoader.active || footerLeftLoader.active
        readonly property real footerHeight: Math.max(
            actionsLoader.active ? actionsLoader.implicitHeight : 0,
            footerLeftLoader.active ? footerLeftLoader.implicitHeight : 0)
        readonly property real chromeHeight: header.height
            + (errorChip.visible ? errorChip.height + Theme.space.md : 0)
            + Theme.space.lg * 2 + (footerActive ? footerHeight + Theme.space.xl : 0)
        readonly property real bodyNaturalHeight: bodyLoader.implicitHeight + Theme.keyDepth
        readonly property real naturalHeight: chromeHeight + cardWrap.bodyNaturalHeight

        Behavior on opacity { NumberAnimation { duration: Theme.dur.xl; easing.type: Theme.ease.standard } }
        Behavior on scale { BounceAnimation {} }

        RectangularShadow {
            anchors.fill: card
            blur: 26
            radius: card.radius
            color: Theme.shadow
            opacity: 1 - resizer.hugT
        }

        Squircle {
            id: card
            anchors.fill: parent
            radius: Theme.radius.xl * (1 - resizer.hugT)
            squareTopLeft: root.tabbed
            fillColor: Theme.surface
        }

        MouseArea {
            anchors.fill: card
            acceptedButtons: Qt.AllButtons
            onClicked: forceActiveFocus()
            onWheel: (wheel) => wheel.accepted = true
        }

        FolderTabs {
            id: folderTabs
            visible: root.tabbed
            anchors.bottom: card.top
            anchors.bottomMargin: -1
            tabs: root.tabs
            currentIndex: root.currentTab
            fill: Theme.surface
            onSelected: (index) => root.currentTab = index
        }

        Item {
            id: header
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.topMargin: Theme.space.lg
            anchors.leftMargin: Theme.space.xl
            anchors.rightMargin: Theme.space.xl
            height: titleText.text !== "" ? titleText.implicitHeight + Theme.space.md : 0

            Loader {
                id: headerRightLoader
                anchors.right: parent.right
                anchors.verticalCenter: titleText.verticalCenter
                active: root.headerRight !== null
                sourceComponent: root.headerRight
            }

            Text {
                id: titleText
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: headerRightLoader.active ? headerRightLoader.left : parent.right
                anchors.rightMargin: headerRightLoader.active ? Theme.space.md : 0
                text: root.title
                color: Theme.text
                font.pixelSize: root.titleType.size
                font.weight: root.titleType.weight
                wrapMode: Text.Wrap
                visible: text !== ""
            }
        }

        NoteChip {
            id: errorChip
            anchors.top: header.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: Theme.space.xl
            anchors.rightMargin: Theme.space.xl
            visible: root.errorAtTop && root.errorText !== ""
            height: visible ? implicitHeight : 0
            text: root.errorText
            icon: "error"
            tone: Theme.error
        }

        Flickable {
            id: bodyFlick
            anchors.top: errorChip.bottom
            anchors.topMargin: errorChip.visible ? Theme.space.md : 0
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: actionsLoader.active ? actionsLoader.top
                : (footerLeftLoader.active ? footerLeftLoader.top : parent.bottom)
            anchors.leftMargin: Theme.space.xl
            anchors.rightMargin: Theme.space.xl
            anchors.bottomMargin: cardWrap.footerActive ? (root.fillHeight ? Theme.space.md : Theme.space.xl) : Theme.space.lg
            contentWidth: width
            contentHeight: root.fillHeight ? height : cardWrap.bodyNaturalHeight
            clip: true
            interactive: root.scrollable && !root.fillHeight && contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            onContentHeightChanged: root._clampBody()
            onHeightChanged: root._clampBody()
            ScrollBar.vertical: ThinScrollBar {
                parent: cardWrap
                anchors.top: bodyFlick.top
                anchors.bottom: bodyFlick.bottom
                anchors.right: parent.right
                anchors.rightMargin: Theme.space.xs
            }

            MouseArea {
                width: bodyFlick.contentWidth
                height: Math.max(bodyFlick.contentHeight, bodyFlick.height)
                z: -1
                onClicked: forceActiveFocus()
            }

            Loader {
                id: bodyLoader
                width: bodyFlick.width
                height: root.fillHeight ? bodyFlick.height - Theme.keyDepth : implicitHeight
                active: cardWrap.visible
                sourceComponent: root._activeBody
            }
        }

        Loader {
            id: footerLeftLoader
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.bottomMargin: Theme.space.lg
            anchors.leftMargin: Theme.space.xl
            active: root.footerLeft !== null && cardWrap.visible
            sourceComponent: root.footerLeft
        }

        Loader {
            id: actionsLoader
            anchors.bottom: parent.bottom
            anchors.right: parent.right
            anchors.bottomMargin: Theme.space.lg
            anchors.rightMargin: Theme.space.xl
            active: root.actions !== null && cardWrap.visible
            sourceComponent: root.actions
        }

        ResizeGrips {
            id: resizer
            visible: root.resizable
            resizableHeight: root.resizableHeight && !root.tabbed
            frameMargin: Theme.space.xxl * 2 + (root.tabbed ? folderTabs.height * 2 : 0)
            sizeKey: root.sizeKey
            minWidth: root.minWidth
            minHeight: root.minHeight
            demandW: Theme.scaled(Math.max(root.demandWidth, root._activeTab?.demandWidth ?? 0))
            demandH: root.fillHeight ? 0 : cardWrap.naturalHeight
        }
    }
}

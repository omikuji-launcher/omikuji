pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import mitsuki 1.0
import "../lib/CategoryFilter.js" as CF

Item {
    id: root

    required property var modelData
    required property int index

    property var controller: null
    property string searchText: ""
    property var localCover: null
    property CardGrid cardGrid: null
    property bool keyFocused: false

    readonly property bool cardVisible: CF.nameMatches(modelData.title, searchText)
    readonly property bool inLibrary: modelData.cardState === "imported"
    readonly property var download: controller ? controller.activeDownloads[modelData.downloadKey] || null : null
    readonly property bool activatable: controller !== null && (!inLibrary || controller.repairable)

    readonly property var _artSources: [
        modelData.banner,
        modelData.coverart,
        localCover ? localCover(modelData.appName) : ""
    ].filter(source => source)
    property int _artIndex: 0
    readonly property int _artWidth: Math.ceil(width / 160) * 160
    on_ArtSourcesChanged: _artIndex = 0

    function _tryNextArt() {
        if (art.status === Image.Error) root._artIndex++
    }

    function primaryAction() {
        if (activatable && !download) controller.activate(index, modelData)
    }

    width: cardGrid ? cardGrid.cardWidth : 0
    height: Math.round(width * 9 / 16)
    opacity: cardVisible ? 1 : 0
    visible: opacity > 0.01
    Behavior on opacity { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }

    Item {
        id: banner
        anchors.fill: parent
        layer.enabled: true
        layer.textureSize: Theme.layerTextureSize(width, height, Screen.devicePixelRatio)
        layer.effect: RoundedRectMask { radius: Theme.radius.lg }

        Rectangle {
            anchors.fill: parent
            color: Theme.alpha(Theme.accent, 0.12)
        }

        Text {
            anchors.centerIn: parent
            text: root.modelData.title.charAt(0)
            color: Theme.textFaint
            font.pixelSize: Theme.type.display.size * 2
            font.weight: Font.Bold
            visible: art.status !== Image.Ready
        }

        Image {
            id: art
            anchors.fill: parent
            source: root._artSources[root._artIndex] || ""
            sourceSize: Theme.layerTextureSize(root._artWidth, root._artWidth * 9 / 16, Screen.devicePixelRatio)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            retainWhileLoading: true
            onStatusChanged: Qt.callLater(root._tryNextArt)
        }

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.35; color: "transparent" }
                GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.88) }
            }
        }
    }

    CardProgressOverlay {
        id: progress
        anchors.fill: parent
        visible: root.download !== null
        status: root.download ? root.download.status : ""
        progress: root.download ? root.download.progress : 0
    }

    RowLayout {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.leftMargin: Theme.space.md
        anchors.rightMargin: Theme.space.sm
        anchors.bottomMargin: Theme.space.sm + (progress.visible ? progress.panelHeight : 0)
        height: action.height
        spacing: Theme.space.sm

        ShadowedText {
            Layout.fillWidth: true
            text: root.modelData.title
            color: "#ffffff"
            font.pixelSize: Theme.type.subtitle.size
            font.weight: Font.DemiBold
            elide: Text.ElideRight
        }

        StoreCardAction {
            id: action
            icon: root.inLibrary ? "bookmark_check" : "add"
            primary: root.activatable
            visible: !root.download
            onClicked: root.primaryAction()
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radius.lg
        color: "transparent"
        border.width: 2
        border.color: Theme.accent
        visible: root.keyFocused
    }
}

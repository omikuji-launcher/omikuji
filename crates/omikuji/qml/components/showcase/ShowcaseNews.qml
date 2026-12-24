pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import omikuji 1.0

ShowcasePanel {
    id: root

    property var banners: []
    property var tabs: []
    property real availableWidth: 0
    property real availableHeight: 0
    property real zoom: 1
    property int fadeDuration: 0

    readonly property int baseWidth: 300
    readonly property int basePostsHeight: 134
    readonly property real bannerRatio: 320 / 690
    readonly property real roomyZoom: Math.min((availableWidth - padding * 2) / baseWidth,
        (availableHeight - padding * 2 - Theme.space.sm) / (baseWidth * bannerRatio + basePostsHeight))
    readonly property real fittedZoom: Math.min(zoom, Math.max(1, roomyZoom))
    readonly property int contentWidth: Math.floor(baseWidth * fittedZoom)
    readonly property int bannerHeight: Math.round(contentWidth * bannerRatio)
    readonly property int postsHeight: Math.floor(basePostsHeight * fittedZoom)
    property var shown: ({ banners: [], tabs: [] })
    readonly property bool hasBanners: shown.banners.length > 0
    readonly property int postsY: hasBanners ? bannerHeight + Theme.space.sm : 0
    readonly property bool hasPosts: shown.tabs.length > 0
        && availableHeight >= postsY + postsHeight + padding * 2

    visible: hasBanners || hasPosts
    width: contentWidth + padding * 2
    height: (hasPosts ? postsY + postsHeight : bannerHeight) + padding * 2

    onBannersChanged: Qt.callLater(root._refresh)
    onTabsChanged: Qt.callLater(root._refresh)

    function _refresh() {
        const next = JSON.stringify({ banners: root.banners, tabs: root.tabs })
        if (next !== JSON.stringify(root.shown)) swap.restart()
    }

    SequentialAnimation {
        id: swap

        NumberAnimation { target: root; property: "opacity"; to: 0; duration: Theme.dur.md; easing.type: Theme.ease.standard }
        ScriptAction {
            script: {
                root.shown = { banners: root.banners, tabs: root.tabs }
                tabBar.currentIndex = 0
                flick.contentY = 0
            }
        }
        NumberAnimation { target: root; property: "opacity"; to: 1; duration: root.fadeDuration; easing.type: Theme.ease.standard }
    }

    ShowcaseBanners {
        width: parent.width
        height: root.bannerHeight
        visible: root.hasBanners
        banners: root.shown.banners
    }

    Item {
        y: root.postsY
        width: parent.width / scale
        height: root.postsHeight / scale
        scale: root.fittedZoom
        transformOrigin: Item.TopLeft
        visible: root.hasPosts

        SegmentedControl {
            id: tabBar
            width: Math.min(parent.width, options.length * 100)
            height: 32
            options: root.shown.tabs.map(tab => tab.title)
            onSelected: (index) => {
                currentIndex = index
                flick.contentY = 0
            }
        }

        Flickable {
            id: flick
            anchors.top: tabBar.bottom
            anchors.topMargin: Theme.space.xs
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            contentHeight: postColumn.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ThinScrollBar {}

            Column {
                id: postColumn
                width: flick.width

                Repeater {
                    model: root.shown.tabs[tabBar.currentIndex] ? root.shown.tabs[tabBar.currentIndex].posts : []

                    PressArea {
                        id: post

                        required property var modelData
                        readonly property bool lit: containsMouse || InputMode.keyFocus(post)

                        width: postColumn.width
                        height: titleText.height + Theme.space.xs * 2
                        hoverEnabled: true
                        onActivated: Qt.openUrlExternally(modelData.link)

                        Tooltip {
                            text: post.modelData.title
                            tipVisible: post.lit && titleText.truncated
                        }

                        Text {
                            id: titleText
                            anchors.left: parent.left
                            anchors.leftMargin: Theme.space.sm
                            anchors.right: dateText.left
                            anchors.rightMargin: Theme.space.md
                            y: Theme.space.xs
                            text: post.modelData.title
                            textFormat: Text.PlainText
                            color: post.lit ? Theme.accent : Theme.text
                            font.pixelSize: Theme.type.label.size
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                        }

                        Text {
                            id: dateText
                            anchors.right: parent.right
                            anchors.rightMargin: Theme.space.sm
                            anchors.baseline: titleText.baseline
                            text: post.modelData.date
                            textFormat: Text.PlainText
                            color: Theme.textMuted
                            font.pixelSize: Theme.type.caption.size
                        }
                    }
                }
            }
        }
    }
}

pragma ComponentBehavior: Bound

import QtQuick
import mitsuki 1.0
import QtQuick.Effects

Item {
    id: root

    property string title: ""
    property string note: ""
    property url imageSource: ""
    property url imageFallback: ""
    property color placeholderTint: "#1a1a2e"
    property string letter: ""
    property int letterFontSize: 48
    property color letterColor: Theme.textFaint
    property real imageOpacity: 1.0
    property string cardStyle: "normal"

    readonly property color onArtColor: "#ffffff"

    readonly property var styleDefaults: ({
        artMargin: 8,
        artBottomGap: 44,
        artRadius: Theme.radius.md,
        artClipBleed: false,
        fitImage: false,
        baseHeight: 240,
        aspectHeight: false,
        nameOnArt: false,
        nameMargin: 8,
        nameBottomMargin: 10,
        hoverReveal: false
    })

    readonly property var onArtSpec: ({ artBottomGap: 16, nameOnArt: true, nameMargin: 16, nameBottomMargin: 16 })

    readonly property var styleOverrides: ({
        fit: { baseHeight: 290, fitImage: true },
        frameless: {
            artMargin: 0,
            artBottomGap: 40,
            artRadius: Theme.radius.lg,
            artClipBleed: true,
            aspectHeight: true
        },
        vignette: root.onArtSpec,
        poster: Object.assign({ hoverReveal: true }, root.onArtSpec)
    })

    readonly property var spec: Object.assign({}, root.styleDefaults,
        root.styleOverrides[root.cardStyle] || ({}))

    readonly property real imageAspect: bannerImg.implicitWidth > 0 && bannerImg.implicitHeight > 0
        ? bannerImg.implicitWidth / bannerImg.implicitHeight
        : 0

    readonly property real styledHeight: spec.aspectHeight && imageAspect > 0
        ? Math.round(width / imageAspect) + spec.artBottomGap
        : spec.baseHeight * (width / 180)

    property string leftIconName: ""
    property int leftIconSize: 20
    property color leftIconColor: Theme.icon

    property bool selected: false
    property bool keyFocused: false
    property real selectedBorderWidth: 2
    property color selectedBorderColor: Theme.accent
    property color selectedBgTint: "transparent"

    property bool cardVisible: true
    property bool animateVisibility: true
    property bool dimmed: false

    property bool elevation: false

    property bool clickable: true
    property bool contextEnabled: false
    property bool reorderable: false
    property bool reordering: false

    property Component actionComponent: null
    property Component overlayComponent: null
    readonly property alias bannerArea: bannerClip
    readonly property alias hovered: cardHoverHandler.hovered
    readonly property alias labelArea: nameRow

    property real onArtOpacity: !root.spec.hoverReveal || root.hovered || root.keyFocused ? 1 : 0
    Behavior on onArtOpacity { NumberAnimation { duration: Theme.dur.md; easing.type: Theme.ease.standard } }

    readonly property real overlayBottomInset: root.spec.nameOnArt
        ? root.height - nameRow.y
        : root.height - (bannerClip.y + bannerClip.height)

    signal clicked(int modifiers)
    signal doubleClicked()
    signal rightClicked(real winX, real winY)
    signal reorderStarted(real grabX, real grabY)
    signal reorderMoved(real winX, real winY)
    signal reorderEnded()

    readonly property bool nameHovered: {
        if (!cardHoverHandler.hovered) return false
        let pos = cardHoverHandler.point.position
        let p = nameLabel.mapFromItem(root, pos.x, pos.y)
        return p.x >= 0 && p.x <= nameLabel.width
            && p.y >= 0 && p.y <= nameLabel.height
    }

    HoverHandler {
        id: cardHoverHandler
        enabled: root.cardVisible
        cursorShape: root.reordering ? Qt.ClosedHandCursor
            : root.clickable ? Qt.PointingHandCursor
            : Qt.ArrowCursor
    }

    implicitWidth: 180
    implicitHeight: 240
    z: keyFocused ? 2 : hovered ? 1 : 0

    opacity: !cardVisible ? 0 : dimmed ? 0.55 : 1
    visible: animateVisibility ? opacity > 0.01 : cardVisible
    Behavior on opacity { NumberAnimation { duration: Theme.dur.lg; easing.type: Theme.ease.standard } }

    // declared before frame so only the halo outside the card shows
    RectangularShadow {
        anchors.fill: frame
        visible: opacity > 0.01
        opacity: root.elevation || root.keyFocused ? 1 : 0
        offset.y: 8
        blur: 24
        radius: frame.radius
        color: Theme.shadow
        scale: frame.scale
        transformOrigin: Item.Center
        Behavior on opacity { NumberAnimation { duration: Theme.dur.md } }
    }

    Rectangle {
        id: frame
        anchors.fill: parent
        radius: Theme.radius.lg
        color: root.selected && root.selectedBgTint.a > 0
            ? root.selectedBgTint
            : Theme.cardBg
        scale: root.reordering ? 1.0
            : cardHover.containsPress ? 0.96
            : root.keyFocused ? 1.04
            : (root.hovered ? 1.02 : 1.0)

        Behavior on scale { NumberAnimation { duration: Theme.dur.sm; easing.type: Theme.ease.standard } }

        Item {
            id: bannerClip
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: root.spec.artMargin
            height: parent.height - root.spec.artBottomGap

            Rectangle {
                anchors.fill: parent
                color: root.placeholderTint
                radius: root.spec.artRadius
                visible: !bannerImg.visible
            }

            Item {
                id: imageFrame
                anchors.fill: parent

                layer.enabled: true
                layer.smooth: true
                layer.textureSize: Qt.size(width * 2, height * 2)

                Image {
                    id: bannerImg
                    anchors.fill: parent
                    source: root.imageSource
                    fillMode: root.spec.fitImage ? Image.PreserveAspectFit : Image.PreserveAspectCrop
                    asynchronous: true
                    sourceSize.width: 360
                    sourceSize.height: 480
                    onStatusChanged: {
                        if (status === Image.Error && root.imageFallback !== "" && source !== root.imageFallback) {
                            source = root.imageFallback
                        }
                    }
                    // without cache false QQuickPixmapCache holds decoded pixmaps long after the Image dies, so idle-unloading a store tab doesnt free RAM. some days update: IT STILL DOESNT FREE THE RAM. Fuck you Qt.
                    cache: false
                    visible: status === Image.Ready
                    opacity: root.imageOpacity
                }

                Rectangle {
                    anchors.fill: parent
                    visible: root.spec.nameOnArt
                    opacity: root.onArtOpacity
                    gradient: Gradient {
                        GradientStop { position: 0.5; color: "transparent" }
                        GradientStop { position: 0.78; color: Qt.rgba(0, 0, 0, 0.42) }
                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.88) }
                    }
                }

                layer.effect: RoundedRectMask {
                    readonly property real maskWidth: root.spec.fitImage && !root.spec.artClipBleed && bannerImg.visible
                        ? bannerImg.paintedWidth : imageFrame.width
                    readonly property real maskHeight: root.spec.artClipBleed
                        ? imageFrame.height + root.spec.artRadius
                        : root.spec.fitImage && bannerImg.visible ? bannerImg.paintedHeight : imageFrame.height

                    radius: root.spec.artRadius
                    maskRect: Qt.rect((imageFrame.width - maskWidth) / 2,
                        root.spec.artClipBleed ? 0 : (imageFrame.height - maskHeight) / 2,
                        maskWidth, maskHeight)
                }
            }

            Text {
                anchors.centerIn: parent
                text: root.letter !== ""
                    ? root.letter
                    : (root.title.length > 0 ? root.title.charAt(0) : "")
                color: root.letterColor
                font.pixelSize: root.letterFontSize
                font.weight: Font.Bold
                visible: !bannerImg.visible
            }

            Loader {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.margins: 8
                active: root.spec.nameOnArt && root.leftIconName !== ""
                visible: active

                sourceComponent: Squircle {
                    width: root.leftIconSize + 10
                    height: width
                    radius: Theme.radius.md
                    fillColor: Qt.rgba(0, 0, 0, 0.45)
                    opacity: root.onArtOpacity

                    SvgIcon {
                        anchors.centerIn: parent
                        name: root.leftIconName
                        size: root.leftIconSize
                        color: root.onArtColor
                    }
                }
            }
        }

        Item {
            id: nameRow
            anchors.bottom: parent.bottom
            anchors.bottomMargin: root.spec.nameBottomMargin
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: root.spec.nameMargin
            anchors.rightMargin: root.spec.nameMargin
            height: 20
            opacity: root.onArtOpacity

            SvgIcon {
                id: leftIcon
                anchors.verticalCenter: parent.verticalCenter
                anchors.left: parent.left
                name: root.leftIconName
                size: root.leftIconSize
                color: root.leftIconColor
                visible: root.leftIconName !== "" && !root.spec.nameOnArt
            }

            Loader {
                id: actionLoader
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: parent.right
                sourceComponent: root.actionComponent
                active: root.actionComponent !== null
            }

            readonly property real leftReserve: leftIcon.visible ? leftIcon.width + 4 : 0
            readonly property real rightReserve: actionLoader.active ? actionLoader.width + 4 : 0
            readonly property real reserve: Math.max(leftReserve, rightReserve)

            Item {
                id: nameArea
                anchors.fill: parent
                anchors.leftMargin: root.spec.nameOnArt ? 0 : nameRow.reserve
                anchors.rightMargin: root.spec.nameOnArt || root.note !== "" ? nameRow.rightReserve : nameRow.reserve

                readonly property real noteReserve: root.note !== "" ? noteLabel.width + noteLabel.anchors.leftMargin : 0

                Text {
                    id: nameLabel
                    anchors.verticalCenter: parent.verticalCenter
                    x: root.spec.nameOnArt ? 0 : (nameArea.width - width - nameArea.noteReserve) / 2
                    width: Math.min(implicitWidth, nameArea.width - nameArea.noteReserve)
                    text: root.title
                    color: root.spec.nameOnArt ? root.onArtColor : Theme.text
                    font.pixelSize: Theme.type.label.size
                    font.weight: Font.Medium
                    elide: Text.ElideRight
                    maximumLineCount: 1

                    Tooltip {
                        text: root.title
                        tipVisible: nameLabel.truncated && root.nameHovered
                    }
                }

                Text {
                    id: noteLabel
                    anchors.left: nameLabel.right
                    anchors.leftMargin: Theme.space.xs
                    anchors.baseline: nameLabel.baseline
                    visible: root.note !== ""
                    width: Math.min(implicitWidth, nameArea.width / 2)
                    text: root.note
                    color: root.spec.nameOnArt ? Qt.alpha(root.onArtColor, 0.7) : Theme.textMuted
                    font.pixelSize: Theme.type.caption.size
                    elide: Text.ElideRight
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            radius: Theme.radius.lg
            color: "transparent"
            border.width: root.keyFocused || root.selected ? root.selectedBorderWidth : 1
            border.color: root.keyFocused || root.selected ? root.selectedBorderColor
                : root.hovered ? Theme.cardBorderHover : Theme.cardBorder

            Behavior on border.color { ColorAnimation { duration: Theme.dur.md } }
            Behavior on border.width { NumberAnimation { duration: Theme.dur.xs } }
        }
    }

    MouseArea {
        id: cardHover
        anchors.fill: parent
        enabled: root.cardVisible
        acceptedButtons: root.clickable
            ? (root.contextEnabled ? Qt.LeftButton | Qt.RightButton : Qt.LeftButton)
            : Qt.NoButton
        preventStealing: root.reordering

        onClicked: (mouse) => {
            if (!root.cardVisible) return
            if (mouse.wasHeld && root.reorderable) return
            mouse.accepted = true
            if (mouse.button === Qt.RightButton) {
                let winPos = root.mapToItem(null, mouse.x, mouse.y)
                root.rightClicked(winPos.x, winPos.y)
            } else {
                root.clicked(mouse.modifiers)
            }
        }

        onDoubleClicked: (mouse) => {
            if (!root.cardVisible) return
            if (mouse.button !== Qt.LeftButton) return
            mouse.accepted = true
            root.doubleClicked()
        }

        onPressAndHold: (mouse) => {
            if (!root.reorderable || mouse.button !== Qt.LeftButton) return
            root.reordering = true
            root.reorderStarted(mouse.x, mouse.y)
        }

        onPositionChanged: (mouse) => {
            if (!root.reordering) return
            let p = root.mapToItem(null, mouse.x, mouse.y)
            root.reorderMoved(p.x, p.y)
        }

        onReleased: root._finishReorder()
        onCanceled: root._finishReorder()
    }

    Loader {
        id: overlayLoader
        anchors.fill: parent
        scale: frame.scale
        transformOrigin: Item.Center
        sourceComponent: root.overlayComponent
        active: root.overlayComponent !== null
    }

    function _finishReorder() {
        if (!reordering) return
        reordering = false
        reorderEnded()
    }
}

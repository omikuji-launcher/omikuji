pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import mitsuki 1.0

DialogCard {
    id: root

    sizeKey: "welcome"

    property var appSettings: null
    property var componentsBridge: null
    property var archiveManager: null

    property var runners: []
    property bool installUmu: true
    property bool startTour: true
    property int shellIndex: appSettings ? Shells.indexOf(appSettings.shell) : 0

    readonly property string recommendedRunner: {
        for (let i = 0; i < runners.length; i++) {
            if (runners[i].name.toLowerCase().indexOf("cachyos") >= 0) return runners[i].name
        }
        return runners.length > 0 ? runners[0].name : ""
    }

    signal manageRequested(string category, string source, string kind)
    signal umuInstallRequested()
    signal tourRequested()

    property var umuStatus: ({ status: "missing", path: "" })
    readonly property bool umuFromSystem: umuStatus.status === "system"
    readonly property bool umuPresent: umuStatus.status === "system" || umuStatus.status === "completed"

    maxWidth: 560
    scrollable: true
    title: qsTr("Welcome to Mitsuki's shrine~")

    function refresh() {
        if (archiveManager) {
            try { runners = JSON.parse(archiveManager.listSources("runners")) || [] }
            catch (e) { runners = [] }
        }
        if (componentsBridge) {
            try {
                umuStatus = JSON.parse(componentsBridge.statusJson())["umu-run"]
                    || ({ status: "missing", path: "" })
            } catch (e) {
                umuStatus = ({ status: "missing", path: "" })
            }
        }
    }

    function show() {
        refresh()
        open()
    }

    function finish() {
        if (appSettings) appSettings.applyWelcomeSeen(true)
        if (installUmu && !umuPresent && componentsBridge) {
            componentsBridge.installComponent("umu-run")
            umuInstallRequested()
        }
        close()
        if (startTour) tourRequested()
        // after the tour starts or the picked interface flashes before it
        if (appSettings) appSettings.applyShell(Shells.options()[shellIndex].value)
    }

    onCloseRequested: root.finish()

    body: ColumnLayout {
        width: parent.width
        spacing: Theme.space.lg

        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.space.md

            ToriiGate {
                Layout.preferredWidth: 88
                Layout.preferredHeight: 76
                Layout.alignment: Qt.AlignVCenter
                spiritColor: Theme.accent
            }

            Text {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignVCenter
                text: qsTr("Everything here is optional, you can close this at any time and set it all up later from Settings.")
                color: Theme.textMuted
                font.pixelSize: Theme.type.body.size
                wrapMode: Text.WordWrap
            }
        }

        DialogSection {
            Layout.fillWidth: true
            visible: root.appSettings !== null && !root.appSettings.consoleLocked()
            label: qsTr("Interface")

            SegmentedControl {
                width: parent.width
                options: Shells.options()
                currentIndex: root.shellIndex
                onSelected: (index) => root.shellIndex = index
            }

            Text {
                width: parent.width
                text: Shells.options()[root.shellIndex].description
                color: Theme.textSubtle
                font.pixelSize: Theme.type.caption.size
                wrapMode: Text.WordWrap
            }
        }

        DialogSection {
            Layout.fillWidth: true
            label: qsTr("Runners")
            hint: qsTr("Games run through a Wine or Proton build, you'll need at least one.")

            Item {
                width: parent.width
                height: 40
                visible: root.recommendedRunner !== ""

                Text {
                    anchors.left: parent.left
                    anchors.right: openRunners.left
                    anchors.rightMargin: Theme.space.md
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Install a runner")
                    color: Theme.text
                    font.pixelSize: Theme.type.body.size
                    elide: Text.ElideRight
                }

                IconButton {
                    id: openRunners
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    size: 36
                    icon: "open_in_new"
                    squircle: true
                    tonal: true
                    onClicked: {
                        for (let i = 0; i < root.runners.length; i++) {
                            if (root.runners[i].name === root.recommendedRunner) {
                                root.manageRequested("runners", root.runners[i].name, root.runners[i].kind)
                                return
                            }
                        }
                    }
                }
            }

            Text {
                width: parent.width
                visible: root.runners.length === 0
                text: qsTr("No runner sources configured yet.")
                color: Theme.textSubtle
                font.pixelSize: Theme.type.caption.size
                wrapMode: Text.WordWrap
            }
        }

        DialogSection {
            Layout.fillWidth: true
            visible: !root.umuPresent
            label: qsTr("Proton support")

            SwitchField {
                width: parent.width
                label: qsTr("Install umu-run")
                description: qsTr("Proton runners launch through it")
                checked: root.installUmu
                onToggled: (val) => root.installUmu = val
            }
        }

        DialogSection {
            Layout.fillWidth: true
            label: qsTr("Tour")

            SwitchField {
                width: parent.width
                label: qsTr("Start app tour")
                description: qsTr("Shows you around once this closes")
                checked: root.startTour
                onToggled: (val) => root.startTour = val
            }
        }
    }

    footerLeft: M3Button {
        text: qsTr("Docs")
        variant: "tonal"
        onClicked: Qt.openUrlExternally("https://mitsuki-launcher.github.io/mitsuki/")
    }

    actions: M3Button {
        text: qsTr("Get started")
        variant: "filled"
        onClicked: root.finish()
    }
}

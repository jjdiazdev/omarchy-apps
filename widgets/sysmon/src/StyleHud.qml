import QtQuick
import "util.js" as U

// Style A: thin bars with scale marks, percent on the right, used and free below.
Item {
    id: hud
    readonly property var rows: U.rows(metrics)

    implicitWidth: 300
    implicitHeight: column.implicitHeight + 24

    Column {
        id: column
        x: 14; y: 12
        width: parent.width - 28
        spacing: 6

        Row {
            spacing: 8
            height: 18
            Rectangle {
                id: dot
                anchors.verticalCenter: parent.verticalCenter
                width: 6; height: 6; radius: 3
                color: theme.accent
                SequentialAnimation on opacity {
                    loops: Animation.Infinite
                    NumberAnimation { to: 0.3; duration: 1000 }
                    NumberAnimation { to: 1; duration: 1000 }
                }
            }
            HaloText {
                anchors.verticalCenter: parent.verticalCenter
                text: ("sys // " + (theme.name || "omarchy")).toUpperCase()
                font.pixelSize: 9
                font.letterSpacing: 2.2
                color: theme.dim
                opacity: 0.8
            }
        }

        Repeater {
            model: hud.rows
            Item {
                id: row
                required property var modelData
                readonly property color tone: U.level(theme, modelData.percent)
                width: column.width
                height: 32

                HaloText {
                    y: 0
                    width: 36
                    text: row.modelData.label
                    font.pixelSize: 10
                    font.letterSpacing: 2.2
                    color: theme.dim
                }
                Item {
                    id: track
                    x: 46; y: 5
                    width: parent.width - 46 - 54
                    height: 4
                    Rectangle {
                        anchors.fill: parent
                        radius: 2
                        color: U.withAlpha(theme.muted, 0.45)
                    }
                    Repeater {
                        model: [0.25, 0.5, 0.75]
                        Rectangle {
                            required property real modelData
                            x: track.width * modelData; y: -3
                            width: 1; height: 10
                            color: U.withAlpha(theme.foreground, 0.25)
                        }
                    }
                    Rectangle {
                        height: parent.height
                        radius: 2
                        width: track.width * Math.min(100, row.modelData.percent) / 100
                        color: row.tone
                        Behavior on width { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } }
                        Behavior on color { ColorAnimation { duration: 300 } }
                        Rectangle {
                            x: parent.width - 1; y: -3
                            width: 2; height: 10
                            color: row.tone
                        }
                    }
                }
                HaloText {
                    anchors.right: parent.right
                    y: -2
                    text: U.pct(row.modelData.percent)
                    font.pixelSize: 13
                    font.bold: true
                    color: row.tone
                }
                HaloText {
                    x: 46; y: 15
                    text: row.modelData.used
                    font.pixelSize: 10
                }
                HaloText {
                    anchors.right: parent.right
                    y: 15
                    text: row.modelData.free
                    font.pixelSize: 10
                    color: theme.dim
                }
            }
        }
    }
}

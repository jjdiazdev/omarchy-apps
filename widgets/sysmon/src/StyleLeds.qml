import QtQuick
import "util.js" as U

// Style C: 20 segments per metric, lit cells colored by zone so the risky
// part of the scale stands out even without reading the number.
Item {
    id: leds
    readonly property var rows: U.rows(metrics)
    readonly property int cells: 20

    implicitWidth: 330
    implicitHeight: column.implicitHeight + 24

    Column {
        id: column
        x: 14; y: 12
        width: parent.width - 28
        spacing: 10

        Item {
            width: column.width - 44
            height: 14
            HaloText {
                text: "// SYSTEM LOAD"
                font.pixelSize: 9; font.letterSpacing: 2.2
                color: theme.dim; opacity: 0.8
            }
            HaloText {
                anchors.right: parent.right
                text: (theme.name || "omarchy").toUpperCase()
                font.pixelSize: 9; font.letterSpacing: 2.2
                color: theme.dim; opacity: 0.8
            }
        }

        Repeater {
            model: leds.rows
            Column {
                id: row
                required property var modelData
                readonly property int lit: Math.round(Math.min(100, modelData.percent) / 5)
                width: column.width
                spacing: 4

                Item {
                    width: parent.width; height: 18
                    HaloText {
                        anchors.bottom: parent.bottom
                        text: row.modelData.key === "cpu" ? "CPU · " + metrics.cpuThreads + " THREADS"
                            : row.modelData.key === "mem" ? "MEMORY" : "DISK " + metrics.diskPath
                        font.pixelSize: 10; font.letterSpacing: 2.2
                        color: theme.dim
                    }
                    HaloText {
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        text: U.pct(row.modelData.percent)
                        font.pixelSize: 15; font.bold: true
                        color: U.level(theme, row.modelData.percent)
                    }
                }
                Row {
                    spacing: 3
                    Repeater {
                        model: leds.cells
                        Rectangle {
                            required property int index
                            readonly property bool on: index < row.lit
                            width: (column.width - 3 * (leds.cells - 1)) / leds.cells
                            height: 12
                            radius: 1
                            color: on ? U.zone(theme, index, leds.cells) : U.withAlpha(theme.muted, 0.28)
                            Behavior on color { ColorAnimation { duration: 200 } }
                        }
                    }
                }
                Item {
                    width: parent.width; height: 14
                    HaloText { text: row.modelData.used; font.pixelSize: 10 }
                    HaloText { anchors.right: parent.right; text: row.modelData.free; font.pixelSize: 10; color: theme.dim }
                }
            }
        }
    }
}

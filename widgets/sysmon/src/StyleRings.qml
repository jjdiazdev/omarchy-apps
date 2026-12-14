import QtQuick
import QtQuick.Shapes
import "util.js" as U

// Style B: three concentric 270° gauges (CPU outside, memory, disk inside)
// with the CPU in the middle and a legend beside them.
Item {
    id: rings
    readonly property var rows: U.rows(metrics)
    readonly property var radii: [88, 70, 52]

    implicitWidth: 14 + 170 + 16 + legend.width + 18
    implicitHeight: 198

    Item {
        id: dial
        x: 14; y: 14
        width: 170; height: 170

        Repeater {
            model: 3
            Shape {
                id: gauge
                required property int index
                readonly property real r: rings.radii[index] * 170 / 200
                readonly property real percent: Math.min(100, rings.rows[index].percent)
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer

                ShapePath {
                    strokeColor: U.withAlpha(theme.muted, 0.4)
                    strokeWidth: 6
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc { centerX: 85; centerY: 85; radiusX: gauge.r; radiusY: gauge.r; startAngle: 135; sweepAngle: 270 }
                }
                ShapePath {
                    strokeColor: U.level(theme, gauge.percent)
                    strokeWidth: 6
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    PathAngleArc {
                        centerX: 85; centerY: 85; radiusX: gauge.r; radiusY: gauge.r; startAngle: 135
                        sweepAngle: Math.max(0.5, 270 * gauge.percent / 100)
                        Behavior on sweepAngle { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } }
                    }
                }
            }
        }

        Column {
            anchors.centerIn: parent
            HaloText {
                anchors.horizontalCenter: parent.horizontalCenter
                text: U.pct(metrics.cpuPercent)
                font.pixelSize: 28
                font.bold: true
                color: U.level(theme, metrics.cpuPercent)
            }
            HaloText {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "CPU"
                font.pixelSize: 9
                font.letterSpacing: 2.2
                color: theme.dim
            }
        }
    }

    Column {
        id: legend
        x: dial.x + dial.width + 16
        anchors.verticalCenter: dial.verticalCenter
        spacing: 10
        width: 150

        Repeater {
            model: rings.rows
            Item {
                id: entry
                required property var modelData
                width: legend.width
                height: 44
                Rectangle {
                    width: 2; height: parent.height
                    color: U.level(theme, entry.modelData.percent)
                }
                Column {
                    x: 10
                    HaloText {
                        text: entry.modelData.key === "disk" ? "DISK" : entry.modelData.label
                        font.pixelSize: 10; font.letterSpacing: 2.2
                        color: theme.dim
                    }
                    HaloText {
                        text: U.pct(entry.modelData.percent) + " · " + entry.modelData.used
                        font.pixelSize: 12; font.bold: true
                    }
                    HaloText {
                        text: entry.modelData.free
                        font.pixelSize: 10
                        color: theme.dim
                    }
                }
            }
        }
    }
}

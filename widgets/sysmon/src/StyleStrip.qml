import QtQuick
import QtQuick.Shapes
import "util.js" as U

// Style D: one low row for a screen edge. CPU and memory carry a faint
// sparkline of the last 60 samples behind their numbers.
Item {
    id: strip
    readonly property var rows: U.rows(metrics)
    readonly property int segment: 168

    implicitWidth: 8 + segment * 3 + 40
    implicitHeight: 58

    Row {
        x: 8
        anchors.verticalCenter: parent.verticalCenter

        Repeater {
            model: strip.rows
            Item {
                id: seg
                required property var modelData
                required property int index
                readonly property color tone: U.level(theme, modelData.percent)
                readonly property var history: modelData.key === "cpu" ? metrics.cpuHistory
                                             : modelData.key === "mem" ? metrics.memHistory : []
                width: strip.segment
                height: 42

                Rectangle {
                    visible: seg.index > 0
                    width: 1; height: parent.height
                    color: U.withAlpha(theme.foreground, 0.18)
                }

                Shape {
                    id: spark
                    visible: seg.history.length > 1
                    x: 14; y: 2
                    width: parent.width - 28; height: 24
                    preferredRendererType: Shape.CurveRenderer
                    readonly property var points: {
                        const h = seg.history, pts = []
                        for (let i = 0; i < h.length; ++i)
                            pts.push(Qt.point(i / (h.length - 1) * width, height - Math.min(100, h[i]) / 100 * (height - 1)))
                        return pts
                    }
                    ShapePath {
                        strokeColor: "transparent"
                        fillColor: U.withAlpha(seg.tone, 0.12)
                        PathPolyline { path: spark.points.length ? [Qt.point(0, spark.height)].concat(spark.points, [Qt.point(spark.width, spark.height)]) : [] }
                    }
                    ShapePath {
                        strokeColor: U.withAlpha(seg.tone, 0.55)
                        strokeWidth: 1.2
                        fillColor: "transparent"
                        joinStyle: ShapePath.RoundJoin
                        PathPolyline { path: spark.points }
                    }
                }

                Column {
                    x: 14
                    width: parent.width - 28
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4

                    Item {
                        width: parent.width; height: 20
                        HaloText {
                            anchors.bottom: parent.bottom; anchors.bottomMargin: 2
                            text: seg.modelData.label
                            font.pixelSize: 10; font.letterSpacing: 2.2
                            color: theme.dim
                        }
                        HaloText {
                            anchors.right: parent.right; anchors.bottom: parent.bottom
                            text: U.pct(seg.modelData.percent)
                            font.pixelSize: 16; font.bold: true
                            color: seg.tone
                        }
                    }
                    Rectangle {
                        width: parent.width; height: 3; radius: 2
                        color: U.withAlpha(theme.muted, 0.4)
                        Rectangle {
                            height: parent.height; radius: 2
                            width: parent.width * Math.min(100, seg.modelData.percent) / 100
                            color: seg.tone
                            Behavior on width { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } }
                        }
                    }
                    HaloText {
                        text: seg.modelData.short
                        font.pixelSize: 10
                        color: theme.dim
                        elide: Text.ElideRight
                        width: parent.width
                    }
                }
            }
        }
    }
}

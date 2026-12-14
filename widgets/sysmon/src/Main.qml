import QtQuick
import QtQuick.Shapes
import "util.js" as U

// The widget surface. It picks one of the four styles, scales it to the
// configured size, and adds the drag grip and the layer pin on hover.
Item {
    id: root

    readonly property bool vertical: widget.style === "strip"

    width: Math.ceil(content.width * widget.scale)
    height: Math.ceil(content.height * widget.scale)

    HoverHandler { id: hover }

    Item {
        id: content
        width: style.item ? style.item.implicitWidth : 10
        height: style.item ? style.item.implicitHeight : 10
        transformOrigin: Item.TopLeft
        scale: widget.scale

        // Glass: a translucent panel; Hyprland blurs what is behind it
        // through the layer rule in ~/.config/hypr/sysmon.lua.
        Rectangle {
            anchors.fill: parent
            visible: widget.glass
            radius: theme.radius
            color: U.withAlpha(theme.background, 0.5)
            border.width: 1
            border.color: U.withAlpha(theme.foreground, 0.1)
        }

        // Drag mode: a backdrop and an accent frame show that the widget is
        // being placed, and it can be dragged from anywhere on it.
        Rectangle {
            anchors.fill: parent
            visible: widget.dragMode
            radius: theme.radius
            color: U.withAlpha(theme.background, 0.85)
            border.width: 2
            border.color: theme.accent
            SequentialAnimation on border.color {
                running: widget.dragMode
                loops: Animation.Infinite
                ColorAnimation { to: U.withAlpha(theme.accent, 0.35); duration: 700 }
                ColorAnimation { to: theme.accent; duration: 700 }
            }
        }

        Loader {
            id: style
            source: {
                switch (widget.style) {
                case "rings": return "StyleRings.qml"
                case "leds": return "StyleLeds.qml"
                case "strip": return "StyleStrip.qml"
                default: return "StyleHud.qml"
                }
            }
        }

        MouseArea {
            id: mover
            anchors.fill: parent
            enabled: widget.dragMode
            cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
            preventStealing: true
            property point start
            onPressed: (mouse) => start = mapToItem(null, mouse.x, mouse.y)
            onPositionChanged: (mouse) => {
                const p = mapToItem(null, mouse.x, mouse.y)
                widget.dragBy(p.x - start.x, p.y - start.y)
            }
            onReleased: widget.dragEnd()
            onCanceled: widget.dragEnd()
        }

        // Tools fade in only while the pointer is over the widget, and stay
        // in drag mode so the check button is always there to finish.
        Grid {
            id: tools
            visible: !widget.locked
            opacity: widget.dragMode || hover.hovered || grip.pressed ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 150 } }
            columns: root.vertical ? 1 : 2
            spacing: 6
            anchors.right: parent.right
            anchors.rightMargin: 8
            y: root.vertical ? (parent.height - height) / 2 : 6

            // Check: finish drag mode and fix the widget where it is.
            Rectangle {
                visible: widget.dragMode
                width: 16; height: 16
                radius: 8
                color: theme.accent
                Shape {
                    anchors.centerIn: parent
                    width: 24; height: 24
                    scale: 11 / 24
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeColor: theme.background
                        strokeWidth: 3.5
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        joinStyle: ShapePath.RoundJoin
                        PathSvg { path: "M5 12l5 5L20 7" }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -3
                    cursorShape: Qt.PointingHandCursor
                    onClicked: widget.finishDrag()
                }
            }

            // Pin: overlay (above every window) when lit, desktop when dim.
            Item {
                visible: !widget.dragMode
                width: 16; height: 16
                Shape {
                    anchors.centerIn: parent
                    width: 24; height: 24
                    scale: 13 / 24
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeColor: widget.overlay ? theme.accent : theme.dim
                        strokeWidth: 2
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        joinStyle: ShapePath.RoundJoin
                        PathSvg { path: "M12 17v5 M9 3h6l-1 6 3 3v2H7v-2l3-3z" }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -3
                    cursorShape: Qt.PointingHandCursor
                    onClicked: widget.toggleLayer()
                }
            }

            // Grip: drag to move. The surface follows the pointer, so the
            // movement is always measured from the press point.
            Item {
                width: 16; height: 16
                Grid {
                    anchors.centerIn: parent
                    columns: 2; spacing: 3
                    Repeater {
                        model: 6
                        Rectangle { width: 3; height: 3; radius: 1.5; color: theme.dim }
                    }
                }
                MouseArea {
                    id: grip
                    anchors.fill: parent
                    anchors.margins: -3
                    cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    preventStealing: true
                    property point start
                    onPressed: (mouse) => start = mapToItem(null, mouse.x, mouse.y)
                    onPositionChanged: (mouse) => {
                        const p = mapToItem(null, mouse.x, mouse.y)
                        widget.dragBy(p.x - start.x, p.y - start.y)
                    }
                    onReleased: widget.dragEnd()
                    onCanceled: widget.dragEnd()
                }
            }
        }
    }
}

import QtQuick
import QtQuick.Shapes

// Мелкие монохромные значки трея в стиле Win8: arrow, flag, network, volume.
Item {
    id: icon
    property string kind: "arrow"
    property color color: Theme.text
    width: 16
    height: 16

    function arc(cx, cy, r, a0, a1) {
        let pts = []
        for (let i = 0; i <= 8; i++) {
            const a = (a0 + (a1 - a0) * i / 8) * Math.PI / 180
            pts.push(Qt.point(cx + r * Math.cos(a), cy + r * Math.sin(a)))
        }
        return pts
    }

    Shape {
        anchors.fill: parent
        visible: icon.kind === "arrow"
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: icon.color
            strokeColor: "transparent"
            PathPolyline { path: [Qt.point(4.5, 9.5), Qt.point(8, 6), Qt.point(11.5, 9.5), Qt.point(4.5, 9.5)] }
        }
    }

    Shape {
        anchors.fill: parent
        visible: icon.kind === "flag"
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: "transparent"
            strokeColor: icon.color
            strokeWidth: 1.4
            PathPolyline { path: [Qt.point(4, 2.5), Qt.point(4, 13.5)] }
        }
        ShapePath {
            fillColor: icon.color
            strokeColor: "transparent"
            PathPolyline { path: [Qt.point(4.5, 3), Qt.point(12.5, 3), Qt.point(12.5, 8.5), Qt.point(4.5, 8.5), Qt.point(4.5, 3)] }
        }
    }

    Item {
        anchors.fill: parent
        visible: icon.kind === "network"
        Repeater {
            model: 4
            Rectangle {
                required property int index
                width: 2.5
                height: 3 + index * 3
                x: 1.5 + index * 3.5
                y: 14 - height
                color: icon.color
            }
        }
    }

    Shape {
        anchors.fill: parent
        visible: icon.kind === "volume"
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: icon.color
            strokeColor: "transparent"
            PathPolyline {
                path: [Qt.point(1.5, 6), Qt.point(4.5, 6), Qt.point(8, 3), Qt.point(8, 13),
                       Qt.point(4.5, 10), Qt.point(1.5, 10), Qt.point(1.5, 6)]
            }
        }
        ShapePath {
            fillColor: "transparent"
            strokeColor: icon.color
            strokeWidth: 1.2
            capStyle: ShapePath.RoundCap
            PathPolyline { path: icon.arc(8, 8, 3.5, -50, 50) }
        }
        ShapePath {
            fillColor: "transparent"
            strokeColor: icon.color
            strokeWidth: 1.2
            capStyle: ShapePath.RoundCap
            PathPolyline { path: icon.arc(8, 8, 6, -50, 50) }
        }
    }
}

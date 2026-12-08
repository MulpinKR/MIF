import QtQuick
import QtQuick.Shapes

// Логотип Windows 8/8.1: флаг в перспективе (не четыре одинаковых квадрата, как в Win11).
Item {
    id: logo
    property color color: "white"
    property real size: 22
    width: size
    height: size

    Shape {
        width: 24; height: 24
        scale: logo.size / 24
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            fillColor: logo.color
            strokeColor: "transparent"
            PathPolyline { path: [Qt.point(0.00, 4.50), Qt.point(11.40, 2.84), Qt.point(11.40, 11.25), Qt.point(0.00, 11.25), Qt.point(0.00, 4.50)] }
        }
        ShapePath {
            fillColor: logo.color
            strokeColor: "transparent"
            PathPolyline { path: [Qt.point(12.60, 2.66), Qt.point(24.00, 1.00), Qt.point(24.00, 11.25), Qt.point(12.60, 11.25), Qt.point(12.60, 2.66)] }
        }
        ShapePath {
            fillColor: logo.color
            strokeColor: "transparent"
            PathPolyline { path: [Qt.point(0.00, 12.75), Qt.point(11.40, 12.75), Qt.point(11.40, 21.16), Qt.point(0.00, 19.50), Qt.point(0.00, 12.75)] }
        }
        ShapePath {
            fillColor: logo.color
            strokeColor: "transparent"
            PathPolyline { path: [Qt.point(12.60, 12.75), Qt.point(24.00, 12.75), Qt.point(24.00, 23.00), Qt.point(12.60, 21.34), Qt.point(12.60, 12.75)] }
        }
    }
}

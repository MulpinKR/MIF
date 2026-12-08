import Quickshell
import QtQuick

// Плитка стартового экрана в стиле Windows 8.1.
// Размер задаётся хостом: "small", "medium" или "wide".
// Перетаскивание меняет порядок, кнопки над плиткой меняют размер и открепляют её.
Item {
    id: cell
    required property var entry
    required property string size
    required property int tileIndex
    required property var host

    property bool dragged: false

    readonly property real smallSide: host.unit * 0.48
    width: size === "wide" ? host.unit * 2 + host.gap
         : size === "small" ? smallSide : host.unit
    height: size === "small" ? smallSide : host.unit

    z: dragArea.drag.active ? 20 : 1

    function tileColor(name) {
        let h = 0
        for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) >>> 0
        return Theme.tiles[h % Theme.tiles.length]
    }

    Rectangle {
        id: body
        width: cell.width
        height: cell.height
        color: cell.tileColor(cell.entry.name)
        scale: dragArea.pressed ? 0.96 : 1
        Behavior on scale { NumberAnimation { duration: 80 } }

        border {
            width: dragArea.containsMouse || dragArea.drag.active ? 2 : 0
            color: Qt.rgba(1, 1, 1, 0.85)
        }

        Image {
            anchors.centerIn: parent
            width: Math.min(parent.width, parent.height) * (cell.size === "small" ? 0.55 : 0.48)
            height: width
            sourceSize: Qt.size(width, height)
            source: Quickshell.iconPath(cell.entry.icon, "application-x-executable")
        }

        Text {
            anchors {
                left: parent.left; right: parent.right
                bottom: parent.bottom; margins: cell.size === "small" ? 3 : 7
            }
            visible: cell.size !== "small" && cell.height > host.unit * 0.6
            text: cell.entry.name
            elide: Text.ElideRight
            color: Theme.text
            font {
                family: Theme.fontFamily
                pixelSize: cell.size === "wide" ? 16 : 12
            }
        }

        MouseArea {
            id: dragArea
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            drag.target: body
            drag.threshold: 6
            onPressed: mouse => {
                cell.dragged = false
                if (mouse.button === Qt.RightButton) {
                    // mapToItem(null, ...) gives scene coordinates; the menu lives
                    // in a root-level FocusScope covering the whole window.
                    const p = dragArea.mapToItem(null, mouse.x, mouse.y)
                    cell.host.openTileMenu(cell.tileIndex, p.x, p.y)
                }
            }
            onPositionChanged: {
                if (dragArea.drag.active) cell.dragged = true
            }
            onReleased: {
                if (cell.dragged) {
                    cell.host.dropTile(cell.tileIndex,
                        cell.x + body.x + body.width / 2,
                        cell.y + body.y + body.height / 2,
                        cell.parent)
                }
                body.x = 0
                body.y = 0
            }
            onClicked: mouse => {
                if (mouse.button === Qt.LeftButton && !cell.dragged) {
                    cell.entry.execute()
                    cell.host.closeRequested()
                }
            }
        }

        Drag.active: dragArea.drag.active
        Drag.hotSpot.x: width / 2
        Drag.hotSpot.y: height / 2

        // Кнопки appear на hover: cycle размера и открепление (уход в «Все приложения»).
        Row {
            anchors { top: parent.top; right: parent.right; margins: 4 }
            spacing: 3
            visible: dragArea.containsMouse && !dragArea.drag.active

            Rectangle {
                width: 20; height: 20; radius: 2
                color: Qt.rgba(0, 0, 0, 0.45)
                Text {
                    anchors.centerIn: parent
                    text: "↔"
                    color: "white"
                    font { family: Theme.fontFamily; pixelSize: 13 }
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: cell.host.cycleSize(cell.tileIndex)
                }
            }
            Rectangle {
                width: 20; height: 20; radius: 2
                color: Qt.rgba(0, 0, 0, 0.45)
                Text {
                    anchors.centerIn: parent
                    text: "×"
                    color: "white"
                    font { family: Theme.fontFamily; pixelSize: 15 }
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: cell.host.unpinTile(cell.tileIndex)
                }
            }
        }
    }
}

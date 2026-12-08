import Quickshell
import QtQuick

Item {
    id: tile
    required property var entry
    signal launched()

    width: Theme.tile + Theme.gap
    height: Theme.tile + Theme.gap

    function colorFor(name) {
        let h = 0
        for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) >>> 0
        return Theme.tiles[h % Theme.tiles.length]
    }

    Rectangle {
        id: body
        x: Theme.gap / 2; y: Theme.gap / 2
        width: Theme.tile; height: Theme.tile
        color: tile.colorFor(tile.entry.name)
        scale: mouse.pressed ? 0.95 : 1
        Behavior on scale { NumberAnimation { duration: 80 } }

        border.width: mouse.containsMouse ? 2 : 0
        border.color: Qt.rgba(1, 1, 1, 0.6)

        Image {
            anchors.centerIn: parent
            width: 64; height: 64
            sourceSize: Qt.size(64, 64)
            source: Quickshell.iconPath(tile.entry.icon, "application-x-executable")
        }
        Text {
            anchors { left: parent.left; bottom: parent.bottom; margins: 8; right: parent.right }
            text: tile.entry.name
            elide: Text.ElideRight
            color: Theme.text
            font { family: Theme.fontFamily; pixelSize: 13 }
        }
        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            onClicked: { tile.entry.execute(); tile.launched() }
        }
    }
}

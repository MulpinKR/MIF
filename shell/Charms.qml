import Quickshell
import Quickshell.Wayland
import QtQuick

// Charms bar Win8: узкая панель у правого края. Открывается по hot corner (правые углы),
// закрывается, когда курсор уходит с неё.
PanelWindow {
    id: win
    signal closeRequested()
    signal startClicked()
    signal settingsClicked()

    anchors { top: true; bottom: true; right: true }
    implicitWidth: 86
    exclusionMode: ExclusionMode.Ignore
    color: Theme.charmsBg
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    WlrLayershell.namespace: "metro-charms"

    HoverHandler { id: hover }

    // Пока курсор не зашёл на панель или ушёл с неё — через 1.5 с закрываем.
    Timer {
        interval: 1500
        running: win.visible && !hover.hovered
        onTriggered: win.closeRequested()
    }

    Column {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width

        Repeater {
            model: ["Search", "Share", "Start", "Devices", "Settings"]
            Rectangle {
                required property string modelData
                width: win.width
                height: 96
                color: m.pressed ? Theme.pressed : m.containsMouse ? Theme.hover : "transparent"

                Column {
                    anchors.centerIn: parent
                    spacing: 6
                    CharmIcon { anchors.horizontalCenter: parent.horizontalCenter; kind: modelData }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: modelData
                        color: Theme.text
                        font { family: Theme.fontFamily; pixelSize: 12 }
                    }
                }
                MouseArea {
                    id: m
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        if (modelData === "Settings") win.settingsClicked()
                        else if (modelData === "Start" || modelData === "Search") win.startClicked()
                        else win.closeRequested()
                    }
                }
            }
        }
    }
}

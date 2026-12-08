import Quickshell
import Quickshell.Wayland
import QtQuick

// Фон рабочего стола (Background-слой). Пока простой градиент в духе Win8.1.
PanelWindow {
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "metro-wallpaper"
    color: "transparent"

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: Theme.wallTop }
            GradientStop { position: 1.0; color: Theme.wallBottom }
        }
    }
}

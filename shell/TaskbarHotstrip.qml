import Quickshell
import Quickshell.Wayland
import QtQuick

// Невидимая полоска у нижнего края: возвращает панель, когда та скрылась.
PanelWindow {
    id: strip
    signal hoverEntered()

    anchors { bottom: true; left: true; right: true }
    implicitHeight: 2
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.namespace: "metro-taskbar-hotstrip"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

    HoverHandler {
        onHoveredChanged: if (hovered) strip.hoverEntered()
    }
}

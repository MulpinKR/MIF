import Quickshell
import QtQuick

// Кнопка приложения на панели (как в Win7/8.1): закреплённое и/или с открытыми окнами.
// Клик: есть окна — переключиться (по кругу, если их несколько), иначе — запустить.
// Средняя кнопка мыши закрывает окно.
Rectangle {
    id: btn
    property var entry: null
    property var windows: []
    property string title: ""
    property string builtin: ""
    property bool active: false
    property bool minimized: false
    signal activated()

    readonly property bool builtinSettings: builtin === "settings"
    readonly property bool running: builtinSettings || windows.length > 0
    readonly property bool focused: builtinSettings ? active && !minimized
                                                   : windows.some(w => w.focused)

    width: Theme.taskButtonWidth
    height: parent ? parent.height : Theme.taskbarHeight
    color: mouse.pressed ? Theme.pressed
         : mouse.containsMouse ? Theme.hover
         : focused ? Theme.active
         : running ? Theme.hover : "transparent"

    // Встроенный Settings использует тот же нарисованный глиф, что и Charms.
    CharmIcon {
        visible: btn.builtinSettings
        anchors.centerIn: parent
        width: Theme.taskIcon; height: Theme.taskIcon
        opacity: btn.minimized ? 0.65 : 1
        kind: "Settings"
    }
    Image {
        visible: !btn.builtinSettings
        anchors.centerIn: parent
        width: Theme.taskIcon; height: Theme.taskIcon
        sourceSize: Qt.size(Theme.taskIcon, Theme.taskIcon)
        source: Quickshell.iconPath(btn.entry ? btn.entry.icon : "", "application-x-executable")
    }

    // нижняя полоска у запущенных приложений
    Rectangle {
        visible: btn.running
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 2
        color: btn.focused ? Theme.text : Theme.textDim
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        onClicked: event => {
            if (event.button === Qt.MiddleButton) {
                if (btn.builtinSettings) return
                if (btn.running) MetroIpc.close(btn.windows[0].id)
                return
            }
            // Встроенный Settings живёт в оболочке, а не в IPC композитора.
            if (btn.builtinSettings) {
                btn.activated()
                return
            }
            if (!btn.running) {
                if (btn.entry) btn.entry.execute()
                return
            }
            // следующее окно после сфокусированного (или первое)
            const i = btn.windows.findIndex(w => w.focused)
            MetroIpc.focus(btn.windows[(i + 1) % btn.windows.length].id)
        }
    }
}

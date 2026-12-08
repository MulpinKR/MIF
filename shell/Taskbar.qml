import Quickshell
import Quickshell.Wayland
import QtQuick

// Панель задач Win8.1 (по сути панель Win7): Пуск, закреплённые приложения слева,
// трей, часы и «Свернуть все окна» справа. Полупрозрачная тонированная подложка.
PanelWindow {
    id: bar
    property bool startOpen: false
    property var pinned: []
    property bool settingsActive: false
    property bool settingsMinimized: false
    // Панель сама уезжает вниз, когда курсор не на ней; снизу остаётся 2 px зона наведения.
    property bool autoHideEnabled: true
    property bool autoHidden: false
    property bool barHovered: false
    signal toggleStart()
    signal toggleSettings()
    signal hideRequested()
    signal showRequested()

    // Модель кнопок: закреплённые, встроенный Settings, затем остальные окна.
    readonly property var items: buildItems(MetroIpc.windows, pinned, settingsActive, settingsMinimized)

    function buildItems(windows, pinned, settingsActive, settingsMinimized) {
        let out = []
        let used = {}
        for (const name of pinned) {
            const entry = DesktopEntries.heuristicLookup(name)
            if (!entry) continue
            const wins = windows.filter(w => {
                const e = w.app_id ? DesktopEntries.heuristicLookup(w.app_id) : null
                return e && e.id === entry.id
            })
            wins.forEach(w => used[w.id] = true)
            out.push({ entry: entry, windows: wins, title: entry.name })
        }
        // Встроенное приложение «Параметры» живёт в оболочке, а не в IPC композитора.
        if (settingsActive) {
            out.push({
                builtin: "settings",
                entry: null,
                windows: [],
                title: "Settings",
                active: !settingsMinimized,
                minimized: settingsMinimized
            })
        }
        for (const w of windows) {
            if (used[w.id]) continue
            out.push({
                entry: w.app_id ? DesktopEntries.heuristicLookup(w.app_id) : null,
                windows: [w],
                title: w.title
            })
        }
        return out
    }

    anchors { bottom: true; left: true; right: true }
    implicitHeight: Theme.taskbarHeight
    visible: !bar.autoHidden
    color: Theme.taskbar
    WlrLayershell.namespace: "metro-taskbar"

    HoverHandler {
        id: barHover
        onHoveredChanged: {
            bar.barHovered = hovered
            if (hovered) bar.showRequested()
        }
    }
    // Не дёргаем Timer.running вручную: это сбросило бы привязку и панель
    // начала бы прятаться прямо под курсором.
    Timer {
        interval: 1500
        running: bar.autoHideEnabled && bar.visible && !bar.barHovered && !bar.autoHidden
        onTriggered: bar.hideRequested()
    }

    Row {
        id: left
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom }

        // Кнопка «Пуск»
        Rectangle {
            width: Theme.startButtonWidth
            height: bar.height
            color: startMouse.pressed ? Theme.pressed
                 : (startMouse.containsMouse || bar.startOpen) ? Theme.hover : "transparent"

            WinLogo {
                anchors.centerIn: parent
                color: Theme.text
                size: 22
            }
            MouseArea {
                id: startMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: bar.toggleStart()
            }
        }

        // Закреплённые приложения + запущенные окна
        Repeater {
            model: bar.items
            TaskButton {
                required property var modelData
                entry: modelData.entry
                windows: modelData.windows
                title: modelData.title
                builtin: modelData.builtin || ""
                active: modelData.active === true
                minimized: modelData.minimized === true
                onActivated: bar.toggleSettings()
            }
        }
    }

    SystemClock { id: clock; precision: SystemClock.Minutes }

    Row {
        anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
        spacing: 0

        // Трей
        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            rightPadding: 12
            TrayIcon { kind: "arrow" }
            TrayIcon { kind: "flag" }
            TrayIcon { kind: "network" }
            TrayIcon { kind: "volume" }
        }

        // Часы: время и дата в две строки, форматы — из theme/tokens.json
        Column {
            anchors.verticalCenter: parent.verticalCenter
            rightPadding: 10
            Text {
                anchors.right: parent.right
                text: Qt.formatDateTime(clock.date, Theme.timeFormat)
                color: Theme.text
                font { family: Theme.fontFamily; pixelSize: 12 }
            }
            Text {
                anchors.right: parent.right
                text: Qt.formatDateTime(clock.date, Theme.dateFormat)
                color: Theme.text
                font { family: Theme.fontFamily; pixelSize: 12 }
            }
        }

        // «Свернуть все окна» — узкая полоска у правого края
        Rectangle {
            width: Theme.showDesktopWidth
            height: bar.height
            color: showMouse.containsMouse ? Theme.hover : "transparent"
            Rectangle { width: 1; height: parent.height; color: "#40ffffff" }
            MouseArea { id: showMouse; anchors.fill: parent; hoverEnabled: true }
        }
    }
}

import Quickshell
import Quickshell.Io
import QtQuick

ShellRoot {
    id: root
    property bool startOpen: false
    property bool charmsOpen: false
    property bool settingsOpen: false
    property bool settingsMinimized: false
    property bool taskbarHidden: false

    MetroConfig { id: metroConfig }

    // закреплённые на панели приложения (имя .desktop-файла или класс окна)
    property var pinned: ["Alacritty", "org.gnome.Nautilus", "librewolf"]

    function openSettings() {
        root.settingsOpen = true
        root.settingsMinimized = false
    }
    function minimizeSettings() {
        if (root.settingsOpen) root.settingsMinimized = true
    }
    function closeSettings() {
        root.settingsOpen = false
        root.settingsMinimized = false
    }
    function toggleSettings() {
        if (!root.settingsOpen) root.openSettings()
        else if (root.settingsMinimized) root.settingsMinimized = false
        else root.settingsMinimized = true
    }

    Wallpaper {}

    AltTab {}

    Taskbar {
        pinned: root.pinned
        startOpen: root.startOpen
        settingsActive: root.settingsOpen
        settingsMinimized: root.settingsMinimized
        autoHideEnabled: metroConfig.taskbarAutoHide
        autoHidden: root.taskbarHidden && metroConfig.taskbarAutoHide
        onToggleStart: root.startOpen = !root.startOpen
        onToggleSettings: root.toggleSettings()
        onHideRequested: root.taskbarHidden = true
        onShowRequested: root.taskbarHidden = false
    }

    TaskbarHotstrip {
        onHoverEntered: root.taskbarHidden = false
    }

    Charms {
        visible: root.charmsOpen
        onCloseRequested: root.charmsOpen = false
        onStartClicked: { root.charmsOpen = false; root.startOpen = true }
        onSettingsClicked: { root.charmsOpen = false; root.openSettings() }
    }

    Settings {
        id: settings
        visible: root.settingsOpen && !root.settingsMinimized
        taskbarAutoHide: metroConfig.taskbarAutoHide
        onCloseRequested: root.closeSettings()
        onMinimizeRequested: root.minimizeSettings()
        onTaskbarAutoHideRequested: {
            metroConfig.taskbarAutoHide = !metroConfig.taskbarAutoHide
            if (!metroConfig.taskbarAutoHide) root.taskbarHidden = false
        }
    }

    // события композитора: Win-клавиша / Ctrl+Esc / угол, и hot corner справа
    Connections {
        target: MetroIpc
        function onStartRequested() { root.startOpen = !root.startOpen }
        function onCharmsRequested() { root.charmsOpen = true }
    }

    StartScreen {
        visible: root.startOpen
        onCloseRequested: root.startOpen = false
    }

    // qs -p shell ipc call start toggle  (композитор дёргает это по Win-клавише / hot corner)
    IpcHandler {
        target: "start"
        function toggle(): void { root.startOpen = !root.startOpen }
        function open(): void { root.startOpen = true }
        function close(): void { root.startOpen = false }
    }

    // qs -p shell ipc call settings open|close — тот же экран, что и чарм «Settings».
    IpcHandler {
        target: "settings"
        function toggle(): void { root.toggleSettings() }
        function open(): void { root.openSettings() }
        function close(): void { root.closeSettings() }
    }
}

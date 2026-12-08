import Quickshell
import Quickshell.Io
import QtQuick

// Небольшое состояние оболочки, которое должно переживать перезапуск Quickshell.
QtObject {
    id: config

    property bool taskbarAutoHide: true
    property bool loaded: false

    property FileView file: FileView {
        id: configFile
        path: Quickshell.statePath("metro-de/settings.json")
        printErrors: false
        blockLoading: true

        onLoaded: {
            try {
                const data = JSON.parse(configFile.text())
                if (typeof data.taskbarAutoHide === "boolean")
                    config.taskbarAutoHide = data.taskbarAutoHide
            } catch (e) {}
            config.loaded = true
        }
        onLoadFailed: config.loaded = true
    }

    function save() {
        if (!loaded) return
        file.setText(JSON.stringify({ taskbarAutoHide: taskbarAutoHide }, null, 2))
    }

    onTaskbarAutoHideChanged: save()
}

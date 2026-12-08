pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Клиент IPC композитора: список окон, события Start/Charms, команды focus/close.
// Протокол описан в compositor/src/ipc.rs.
Singleton {
    id: ipc

    property var windows: []
    // Состояние переключателя Alt+Tab: {windows, index, shot, output} или null.
    property var alttab: null
    property bool connected: sock.connected

    signal startRequested()
    signal charmsRequested()

    function send(obj) {
        sock.write(JSON.stringify(obj) + "\n")
        sock.flush()
    }
    function focus(id) { send({ cmd: "focus", id: id }) }
    function close(id) { send({ cmd: "close", id: id }) }

    Socket {
        id: sock
        path: Quickshell.env("XDG_RUNTIME_DIR") + "/metro-de.sock"
        connected: true

        parser: SplitParser {
            onRead: line => {
                let m
                try { m = JSON.parse(line) } catch (e) { return }
                if (m.event === "windows") ipc.windows = m.windows
                else if (m.event === "start") ipc.startRequested()
                else if (m.event === "charms") ipc.charmsRequested()
                else if (m.event === "alttab") ipc.alttab = m
                else if (m.event === "alttab_end") ipc.alttab = null
            }
        }
    }

    // если композитор ещё не поднялся или соединение оборвалось — пробуем снова
    Timer {
        interval: 1000
        repeat: true
        running: !sock.connected
        onTriggered: sock.connected = true
    }
}

import Quickshell
import Quickshell.Io
import QtQuick

// Свой каталог приложений: читаем .desktop-файлы напрямую, чтобы стартовый экран
// работал и там, где встроенный DesktopEntries Quickshell возвращает пустой список.
Item {
    id: store
    property var apps: []

    readonly property string scanScript: `
for d in /usr/share/applications /usr/local/share/applications "$HOME/.local/share/applications"; do
    [ -d "$d" ] || continue
    for f in "$d"/*.desktop; do
        [ -f "$f" ] || continue
        grep -qi '^Hidden=true' "$f" && continue
        grep -qi '^NoDisplay=true' "$f" && continue
        n=$(grep -m1 '^Name=' "$f" | sed 's/^Name=//')
        i=$(grep -m1 '^Icon=' "$f" | sed 's/^Icon=//')
        e=$(grep -m1 '^Exec=' "$f" | sed 's/^Exec=//')
        [ -z "$n" ] || [ -z "$e" ] && continue
        printf '%s\\t%s\\t%s\\t%s\\n' "$(basename "$f")" "$n" "$i" "$e"
    done
done
`

    Process {
        id: scanner
        command: ["sh", "-c", store.scanScript]
        stdout: StdioCollector {
            onStreamFinished: {
                const out = []
                for (const line of text.split("\n")) {
                    if (!line.trim()) continue
                    const p = line.split("\t")
                    if (p.length < 4) continue
                    const e = { id: p[0], name: p[1], icon: p[2], exec: p[3] }
                    e.execute = () => store.execute(e)
                    out.push(e)
                }
                store.apps = out.sort((a, b) => a.name.localeCompare(b.name))
            }
        }
    }

    Component.onCompleted: scanner.running = true

    Component {
        id: procComp
        Process {}
    }

    function execute(entry) {
        if (!entry || !entry.exec) return
        const cmd = entry.exec.replace(/%[uUfF%]/g, "")
        const p = procComp.createObject(store, {
            command: ["sh", "-c", cmd],
            running: true
        })
        if (p) p.exited.connect(() => p.destroy())
    }

    function byId(id) {
        return apps.find(e => e.id === id) || null
    }
}

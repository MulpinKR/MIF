import QtQuick
import QtQuick.LocalStorage 2.0

// Хранилище раскладки стартового экрана (плитки, их размер и порядок).
// Использует LocalStorage Qt — файл БД живёт в каталоге данных Quickshell.
QtObject {
    id: store
    property var db: null
    property bool ready: false

    Component.onCompleted: init()

    function init() {
        if (ready) return
        try {
            db = LocalStorage.openDatabaseSync("metro-de-start", "1.0", "Start screen layout", 100000)
            db.transaction(tx => tx.executeSql(
                "CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT)"))
            ready = true
        } catch (e) {
            console.warn("StartStore: persistence unavailable:", e)
        }
    }

    function load(key, fallback) {
        if (!ready) return fallback
        try {
            let out = fallback
            db.transaction(tx => {
                const rs = tx.executeSql("SELECT value FROM kv WHERE key = ?", [key])
                if (rs.rows.length) out = JSON.parse(rs.rows.item(0).value)
            })
            return out
        } catch (e) {
            return fallback
        }
    }

    function save(key, value) {
        if (!ready) return
        try {
            const text = JSON.stringify(value)
            db.transaction(tx => tx.executeSql(
                "INSERT OR REPLACE INTO kv (key, value) VALUES (?, ?)", [key, text]))
        } catch (e) {
            console.warn("StartStore: save failed:", e)
        }
    }
}

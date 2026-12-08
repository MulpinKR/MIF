import Quickshell
import Quickshell.Wayland
import QtQuick
import QtQuick.LocalStorage 2.0

// Стартовый экран Windows 8.1: жёлтый фон, плитки разного размера, которые можно
// перетаскивать, менять размер и откреплять (приложение остаётся в «Все приложения»).
PanelWindow {
    id: win
    signal closeRequested()

    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    color: Theme.startBg
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "metro-start"

    // Размеры плиток в духе оригинала: средняя 120, маленькая 58, широкая 250
    // при высоте экрана 900 — здесь масштабируются под текущее окно.
    readonly property real unit: Math.min(width / 12, height / 7)
    readonly property real gap: unit * 0.067
    readonly property real margin: width * 0.083
    readonly property real topH: 76

    property bool appsView: false
    property string query: ""
    property string letter: ""
    property var tiles: []
    property var menuIndex: -1

    StartStore { id: store }
    DesktopApps { id: apps }

    function defaultTiles() {
        const wanted = [
            ["librewolf.desktop", "wide"],
            ["Alacritty.desktop", "medium"],
            ["org.gnome.Nautilus.desktop", "medium"],
            ["steam.desktop", "medium"],
            ["mpv.desktop", "small"],
            ["org.gnome.Settings.desktop", "small"],
            ["htop.desktop", "small"],
            ["com.obsproject.Studio.desktop", "small"]
        ]
        return wanted.map(([id, size]) => ({ id: id, size: size }))
    }

    Component.onCompleted: {
        store.init()
        const saved = store.load("tiles", null)
        tiles = (Array.isArray(saved) && saved.length) ? saved : defaultTiles()
    }

    function persist() { store.save("tiles", tiles) }

    function allApps() { return apps.apps }

    function appById(id) {
        return apps.byId(id) || { name: id, icon: "application-x-executable", execute: () => {} }
    }

    function filteredApps() {
        const q = win.query.trim().toLowerCase()
        const letter = win.letter
        return allApps()
            .filter(e => !q || e.name.toLowerCase().includes(q))
            .filter(e => !letter || e.name.toUpperCase().startsWith(letter))
            .sort((a, b) => a.name.localeCompare(b.name))
    }

    function pinApp(entry) {
        if (!entry || tiles.some(t => t.id === entry.id)) return
        const next = tiles.slice()
        next.push({ id: entry.id, size: "medium" })
        tiles = next
        persist()
    }

    function unpinTile(idx) {
        if (idx < 0 || idx >= tiles.length) return
        const next = tiles.slice()
        next.splice(idx, 1)
        tiles = next
        persist()
    }

    function resizeTile(idx, size) {
        if (idx < 0 || idx >= tiles.length) return
        const next = tiles.slice()
        next[idx] = { id: next[idx].id, size: size }
        tiles = next
        persist()
    }

    function cycleSize(idx) {
        const order = ["small", "medium", "wide"]
        const cur = order.indexOf(tiles[idx] && tiles[idx].size)
        resizeTile(idx, order[(cur + 1) % order.length])
    }

    function moveTile(from, to) {
        if (from === to || from < 0 || to < 0 || from >= tiles.length || to >= tiles.length) return
        const next = tiles.slice()
        const item = next.splice(from, 1)[0]
        next.splice(to, 0, item)
        tiles = next
        persist()
    }

    // Перетаскивание: ищем плитку под отпущенным центром и меняем местами.
    function dropTile(idx, px, py, container) {
        if (!container) return
        let best = -1
        let bestDist = 1e9
        for (let i = 0; i < container.children.length; i++) {
            const c = container.children[i]
            if (c === container.children[idx]) continue
            const cx = c.x + c.width / 2
            const cy = c.y + c.height / 2
            const d = (cx - px) * (cx - px) + (cy - py) * (cy - py)
            if (d < bestDist) { bestDist = d; best = i }
        }
        if (best >= 0 && bestDist < (unit * 1.2) * (unit * 1.2)) moveTile(idx, best)
    }

    function openTileMenu(idx, x, y) {
        menuIndex = idx
        tileMenu.x = Math.min(x, width - tileMenu.width - 8)
        tileMenu.y = Math.min(y, height - tileMenu.height - 8)
        outsideClick.enabled = false
        menuGuard.restart()
        tileMenu.visible = true
    }

    FocusScope {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: {
            if (win.appsView) win.appsView = false
            else win.closeRequested()
        }

        // === Верхняя строка: пользователь, поиск, «Все приложения» ===
        Item {
            id: topBar
            anchors { top: parent.top; left: parent.left; right: parent.right }
            height: topH

            Rectangle {
                x: margin; y: 18; width: 40; height: 40; radius: 3
                color: Theme.tiles[4]
                Image {
                    anchors.centerIn: parent
                    width: 26; height: 26
                    source: Quickshell.iconPath("user-identity", "avatar-default")
                }
            }
            Text {
                x: margin + 50; y: 27
                text: "User"
                color: "white"
                font { family: Theme.fontFamily; pixelSize: 17; weight: Font.Light }
            }

            Rectangle {
                x: margin + (win.appsView ? 150 : 108); y: 25
                width: 36; height: 26; radius: 2
                color: backMouse.containsMouse ? Qt.rgba(0, 0, 0, 0.18) : "transparent"
                visible: win.appsView
                Text {
                    anchors.centerIn: parent
                    text: "‹"
                    color: "white"
                    font { family: Theme.fontFamily; pixelSize: 26 }
                }
                MouseArea {
                    id: backMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: win.appsView = false
                }
            }

            Rectangle {
                anchors { right: parent.right; rightMargin: margin + 124; verticalCenter: parent.verticalCenter }
                width: 250; height: 36; radius: 2
                color: "white"
                Text {
                    anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                    visible: search.text === ""
                    text: "Search apps"
                    color: "#999999"
                    font { family: Theme.fontFamily; pixelSize: 14 }
                }
                TextInput {
                    id: search
                    anchors { fill: parent; leftMargin: 10; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    color: "#222222"
                    font { family: Theme.fontFamily; pixelSize: 14 }
                    onTextEdited: { win.query = text; win.letter = "" }
                }
            }

            Rectangle {
                anchors { right: parent.right; rightMargin: margin; verticalCenter: parent.verticalCenter }
                width: 112; height: 36; radius: 2
                color: appsMouse.containsMouse ? Qt.rgba(0, 0, 0, 0.18) : Qt.rgba(0, 0, 0, 0.08)
                Text {
                    anchors.centerIn: parent
                    text: win.appsView ? "Apps  ▴" : "All apps  ▾"
                    color: "white"
                    font { family: Theme.fontFamily; pixelSize: 14 }
                }
                MouseArea {
                    id: appsMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: win.appsView = !win.appsView
                }
            }
        }

        // === Плитки на стартовом экране ===
        Item {
            anchors {
                top: topBar.bottom; bottom: parent.bottom
                left: parent.left; right: parent.right
            }
            visible: !win.appsView

            Flow {
                id: grid
                x: margin; y: 28
                width: parent.width - margin * 2
                spacing: gap
                flow: Flow.LeftToRight

                Repeater {
                    model: win.tiles
                    StartTile {
                        required property var modelData
                        required property int index
                        entry: win.appById(modelData.id) || { name: modelData.id, icon: "application-x-executable", execute: () => {} }
                        size: modelData.size || "medium"
                        tileIndex: index
                        host: win
                    }
                }
            }

            Text {
                anchors { centerIn: parent }
                visible: win.tiles.length === 0
                text: "No tiles pinned. Open All apps and click + on an app to pin it here."
                color: Qt.rgba(1, 1, 1, 0.85)
                font { family: Theme.fontFamily; pixelSize: 16 }
            }
        }

        // === Все приложения ===
        Item {
            anchors {
                top: topBar.bottom; bottom: parent.bottom
                left: parent.left; right: parent.right
            }
            visible: win.appsView

            // Алфавитный указатель слева, как в Win8.1.
            Column {
                x: margin; y: 8
                spacing: 1
                Repeater {
                    model: "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("")
                    Text {
                        required property string modelData
                        width: 22
                        text: modelData
                        color: letterMouse.containsMouse ? "white" : Qt.rgba(1, 1, 1, 0.72)
                        font { family: Theme.fontFamily; pixelSize: 13; bold: win.letter === modelData }
                        MouseArea {
                            id: letterMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: { win.letter = win.letter === modelData ? "" : modelData; win.query = ""; search.text = "" }
                        }
                    }
                }
            }

            Text {
                x: margin + 46; y: 10
                text: win.letter ? win.letter : (win.query ? "Results" : "All apps")
                color: "white"
                font { family: Theme.fontFamily; pixelSize: 18; weight: Font.Light }
            }

            GridView {
                id: appsGrid
                x: margin + 46; y: 48
                width: parent.width - margin * 2 - 46
                height: parent.height - 64
                cellWidth: unit * 0.92
                cellHeight: unit * 0.92
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: ScriptModel { values: win.filteredApps() }
                delegate: Item {
                    required property var modelData
                    width: appsGrid.cellWidth
                    height: appsGrid.cellHeight

                    readonly property bool pinned: win.tiles.some(t => t.id === modelData.id)

                    MouseArea {
                        id: appArea
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: mouse => {
                            // Кнопка «+» в левом верхнем углу ячейки закрепляет приложение.
                            if (!parent.pinned && mouse.x <= 28 && mouse.y <= 28) {
                                win.pinApp(modelData)
                            } else {
                                modelData.execute()
                                win.closeRequested()
                            }
                        }
                    }

                    Image {
                        anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 6 }
                        width: Math.min(48, unit * 0.45); height: width
                        sourceSize: Qt.size(width, height)
                        source: Quickshell.iconPath(modelData.icon, "application-x-executable")
                    }
                    Text {
                        anchors {
                            left: parent.left; right: parent.right
                            top: parent.top; topMargin: Math.min(48, unit * 0.45) + 10
                        }
                        horizontalAlignment: Text.AlignHCenter
                        text: modelData.name
                        elide: Text.ElideRight
                        maximumLineCount: 2
                        wrapMode: Text.WrapAnywhere
                        color: "white"
                        font { family: Theme.fontFamily; pixelSize: 11 }
                    }

                    // Закреплённые приложения помечаются точкой.
                    Rectangle {
                        anchors { top: parent.top; right: parent.right; margins: 8 }
                        width: 8; height: 8; radius: 4
                        visible: parent.pinned
                        color: "white"
                    }

                    Rectangle {
                        anchors { top: parent.top; left: parent.left; margins: 6 }
                        width: 20; height: 20; radius: 2
                        visible: appArea.containsMouse && !parent.pinned
                        color: Qt.rgba(0, 0, 0, 0.45)
                        Text {
                            anchors.centerIn: parent
                            text: "+"
                            color: "white"
                            font { pixelSize: 16 }
                        }
                    }
                }
            }
        }

        // === Контекстное меню плитки ===
        Timer {
            id: menuGuard
            interval: 150
            onTriggered: outsideClick.enabled = true
        }

        MouseArea {
            id: outsideClick
            anchors.fill: parent
            visible: tileMenu.visible
            enabled: false
            z: 90
            onClicked: { tileMenu.visible = false; outsideClick.enabled = false }
        }

        Rectangle {
            id: tileMenu
            width: 156
            height: 4 * 32 + 8
            radius: 3
            color: "#252525"
            border { width: 1; color: "#555555" }
            visible: false
            z: 100

            Column {
                anchors { fill: parent; margins: 4 }
                spacing: 0
                Repeater {
                    model: ["Small tile", "Medium tile", "Wide tile", "Unpin from Start"]
                    Rectangle {
                        required property string modelData
                        required property int index
                        width: 148; height: 32; radius: 2
                        color: itemMouse.containsMouse ? "#3d89ef" : "transparent"
                        Text {
                            anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                            text: modelData
                            color: "white"
                            font { family: Theme.fontFamily; pixelSize: 12 }
                        }
                        MouseArea {
                            id: itemMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                tileMenu.visible = false
                                outsideClick.enabled = false
                                if (index < 3) win.resizeTile(win.menuIndex, ["small", "medium", "wide"][index])
                                else win.unpinTile(win.menuIndex)
                            }
                        }
                    }
                }
            }
        }
    }
}

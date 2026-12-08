import Quickshell
import Quickshell.Wayland
import QtQuick

// Приложение «Параметры» в стиле Windows 8.1: тёмно-фиолетовая боковая панель
// категорий и белая область содержимого с плитками и переключателями.
PanelWindow {
    id: win
    signal closeRequested()
    signal minimizeRequested()
    signal taskbarAutoHideRequested()

    property bool taskbarAutoHide: true

    anchors { top: true; bottom: true; left: true; right: true }
    color: Theme.settingsBg
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    WlrLayershell.namespace: "metro-settings"

    property int category: 0
    readonly property var categories: [
        { name: "Your account",      icon: "person" },
        { name: "PC and devices",    icon: "devices" },
        { name: "Accounts",          icon: "people" },
        { name: "Appearance",        icon: "appearance" },
        { name: "Time and language", icon: "clock" },
        { name: "Ease of access",    icon: "access" },
        { name: "Privacy",           icon: "privacy" },
        { name: "Update and recovery", icon: "update" }
    ]

    // Содержимое правой панели для каждой категории: заголовок, подзаголовок и тип.
    readonly property var pages: [
        [
            { title: "Your account", sub: "Account picture and sign-in options" },
            { title: "Account picture", sub: "Add or change your picture", type: "link" },
            { title: "Sign-in options", sub: "Require a password on wake-up", type: "toggle", key: "signin" },
            { title: "Change your password", sub: "Update your password", type: "link" }
        ],
        [
            { title: "PC and devices", sub: "Bluetooth, devices, display and input" },
            { title: "Bluetooth", sub: "Turn Bluetooth on or off", type: "toggle", key: "bluetooth" },
            { title: "Devices", sub: "Manage devices connected to your PC", type: "link" },
            { title: "Display", sub: "Brightness and screen resolution", type: "link" },
            { title: "Mouse and touchpad", sub: "Adjust pointer and touch settings", type: "link" }
        ],
        [
            { title: "Accounts", sub: "Manage accounts on this PC" },
            { title: "Your account", sub: "Microsoft account settings", type: "link" },
            { title: "Work account", sub: "Connect to your workplace", type: "link" },
            { title: "Other accounts", sub: "Add or remove accounts", type: "link" }
        ],
        [
            { title: "Appearance", sub: "Personalize colors, lock screen and taskbar" },
            { title: "Personalize", sub: "Background, colors and themes", type: "link" },
            { title: "Colors", sub: "Choose your accent color", type: "link" },
            { title: "Lock screen", sub: "Choose apps and background", type: "link" },
            { title: "Taskbar and navigation", sub: "Customize the taskbar", type: "link" },
            { title: "Auto-hide taskbar", sub: "Hide the taskbar when not in use", type: "toggle", key: "taskbarAutoHide" }
        ],
        [
            { title: "Time and language", sub: "Date, time, region and input" },
            { title: "Date and time", sub: "Set the clock and time zone", type: "link" },
            { title: "Region and language", sub: "Add a language or change region", type: "link" },
            { title: "Keyboard input languages", sub: "Install language packs", type: "link" }
        ],
        [
            { title: "Ease of access", sub: "Make your PC easier to use" },
            { title: "Display", sub: "Text size and high contrast", type: "toggle", key: "contrast" },
            { title: "Mouse", sub: "Make it easier to use the mouse", type: "link" },
            { title: "Keyboard", sub: "Turn on Sticky Keys", type: "toggle", key: "sticky" },
            { title: "Narrator", sub: "Turn Narrator on or off", type: "toggle", key: "narrator" }
        ],
        [
            { title: "Privacy", sub: "Control what apps can access" },
            { title: "Location", sub: "Let apps use your location", type: "toggle", key: "location" },
            { title: "Camera and microphone", sub: "Let apps use your camera", type: "toggle", key: "camera" },
            { title: "Account info", sub: "Let apps access your account info", type: "toggle", key: "accountinfo" }
        ],
        [
            { title: "Update and recovery", sub: "Keep your PC up to date" },
            { title: "Windows Update", sub: "Check for updates", type: "link" },
            { title: "Recovery", sub: "Refresh or reset your PC", type: "link" },
            { title: "Automatic updates", sub: "Install updates automatically", type: "toggle", key: "updates" }
        ]
    ]

    // Состояние переключателей (чисто визуальное, как в исходном интерфейсе).
    property var switches: ({})
    property bool barHidden: false
    property bool barHovered: false

    onVisibleChanged: if (visible) barHidden = false

    function switchOn(key) {
        return key === "taskbarAutoHide" ? taskbarAutoHide : !!switches[key]
    }

    function toggle(key) {
        if (key === "taskbarAutoHide") {
            taskbarAutoHideRequested()
            return
        }
        const copy = Object.assign({}, switches)
        copy[key] = !copy[key]
        switches = copy
    }

    FocusScope {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: win.closeRequested()
    }

    // === Верхняя чёрная полоса Modern UI ===
    // Декларируется первой, но держится над остальным содержимым через z.
    Rectangle {
        id: topBar
        anchors { top: parent.top; left: parent.left; right: parent.right }
        height: Theme.settingsBarHeight
        visible: !win.barHidden
        color: Theme.settingsBarBg
        z: 10

        HoverHandler {
            id: barHover
            onHoveredChanged: {
                win.barHovered = hovered
                if (hovered) win.barHidden = false
            }
        }

        // Две отделочные линии из референса: почти чёрная и чуть светлее.
        Rectangle {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 1 }
            height: 1
            color: Theme.settingsBarDivider
        }
        Rectangle {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 1
            color: Theme.settingsBarEdge
        }

        // Маленькая фиолетовая шестерёнка — иконка приложения в шапке.
        Item {
            anchors { left: parent.left; leftMargin: 3; verticalCenter: parent.verticalCenter }
            width: 21; height: 21

            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0; color: Theme.settingsBarIconTop }
                    GradientStop { position: 1; color: Theme.settingsBarIconBottom }
                }
            }
            Canvas {
                anchors.fill: parent
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.clearRect(0, 0, width, height)
                    ctx.fillStyle = "white"
                    ctx.strokeStyle = "white"
                    ctx.save()
                    ctx.translate(width / 2, height / 2)
                    for (let i = 0; i < 8; i++) {
                        ctx.save()
                        ctx.rotate(i * Math.PI / 4)
                        ctx.fillRect(-1.2, -9.5, 2.4, 4)
                        ctx.restore()
                    }
                    ctx.lineWidth = 1.8
                    ctx.beginPath()
                    ctx.arc(0, 0, 5.4, 0, Math.PI * 2)
                    ctx.stroke()
                    ctx.restore()
                }
                Component.onCompleted: requestPaint()
            }
        }

        Text {
            anchors.centerIn: parent
            text: "Settings"
            color: Theme.settingsBarText
            font { family: Theme.fontFamily; pixelSize: 14; weight: Font.Light }
        }

        // Закрытие: прямой крестик, краснеет при наведении.
        Item {
            id: closeButton
            property bool glyphHovered: false
            anchors { right: parent.right; rightMargin: 11; verticalCenter: parent.verticalCenter }
            width: 24; height: parent.height
            onGlyphHoveredChanged: closeGlyph.requestPaint()

            Canvas {
                id: closeGlyph
                anchors.centerIn: parent
                width: 9; height: 9
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.clearRect(0, 0, width, height)
                    ctx.strokeStyle = closeButton.glyphHovered ? Theme.settingsBarCloseHover : "white"
                    ctx.lineWidth = 1.6
                    ctx.beginPath()
                    ctx.moveTo(1, 1); ctx.lineTo(8, 8)
                    ctx.moveTo(8, 1); ctx.lineTo(1, 8)
                    ctx.stroke()
                }
                Component.onCompleted: requestPaint()
            }
            MouseArea {
                id: closeMouse
                anchors.fill: parent
                hoverEnabled: true
                onEntered: closeButton.glyphHovered = true
                onExited: closeButton.glyphHovered = false
                onClicked: win.closeRequested()
            }
        }

        // Сворачивание: короткая линия слева от крестика, голубеет при наведении.
        Item {
            anchors { right: closeButton.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
            width: 24; height: parent.height

            Rectangle {
                anchors.centerIn: parent
                width: 9; height: 2
                color: minMouse.containsMouse ? Theme.settingsBarMinHover : "white"
            }
            MouseArea {
                id: minMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: win.minimizeRequested()
            }
        }
    }

    // Верхняя полоса уходит вверх, когда курсор покинул её; вернуть её можно
    // наведением на верхний край окна Parameters.
    Timer {
        interval: 1500
        running: win.visible && !win.barHidden && !win.barHovered
        onTriggered: win.barHidden = true
    }

    Rectangle {
        anchors { top: parent.top; left: parent.left; right: parent.right }
        height: Theme.settingsBarHeight
        color: "transparent"
        visible: win.barHidden
        z: 11

        HoverHandler {
            onHoveredChanged: if (hovered) win.barHidden = false
        }
    }

    // === Левая панель категорий ===
    Rectangle {
        id: sidebar
        anchors { top: topBar.bottom; bottom: parent.bottom; left: parent.left }
        width: Theme.settingsSidebarWidth
        color: Theme.settingsSidebar

        // Плитка учётной записи сверху.
        Rectangle {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 22 }
            width: 120; height: 120
            color: Theme.tiles[4]
            Image {
                anchors.centerIn: parent
                width: 64; height: 64
                source: Quickshell.iconPath("user-identity", "avatar-default")
            }
            Text {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 8 }
                horizontalAlignment: Text.AlignHCenter
                text: "User"
                color: Theme.text
                font { family: Theme.fontFamily; pixelSize: 13 }
            }
        }

        Column {
            anchors {
                top: parent.top; topMargin: 170
                left: parent.left; right: parent.right
            }
            spacing: 2

            Repeater {
                model: win.categories
                delegate: Rectangle {
                    required property var modelData
                    required property int index

                    width: sidebar.width
                    height: 46
                    color: win.category === index ? Qt.rgba(1, 1, 1, 0.16)
                         : area.containsMouse ? Qt.rgba(1, 1, 1, 0.08) : "transparent"

                    Rectangle {
                        anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
                        width: 4
                        color: win.category === index ? Theme.accent : "transparent"
                    }
                    Text {
                        anchors {
                            left: parent.left; leftMargin: 20
                            right: parent.right; rightMargin: 8
                            verticalCenter: parent.verticalCenter
                        }
                        text: modelData.name
                        elide: Text.ElideRight
                        color: Theme.text
                        font { family: Theme.fontFamily; pixelSize: 14 }
                    }
                    MouseArea {
                        id: area
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: win.category = index
                    }
                }
            }
        }

        // Кнопка «Назад» внизу боковой панели — закрывает параметры.
        Rectangle {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 20 }
            width: 110; height: 34
            radius: 2
            color: backArea.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
            border { width: 1; color: Qt.rgba(1, 1, 1, 0.5) }
            Text {
                anchors.centerIn: parent
                text: "Back"
                color: Theme.text
                font { family: Theme.fontFamily; pixelSize: 13 }
            }
            MouseArea {
                id: backArea
                anchors.fill: parent
                hoverEnabled: true
                onClicked: win.closeRequested()
            }
        }
    }

    // === Правая панель ===
    Rectangle {
        anchors {
            top: topBar.bottom; bottom: parent.bottom
            left: sidebar.right; right: parent.right
        }
        color: Theme.settingsBg

        // Заголовок категории.
        Text {
            id: heading
            anchors { left: parent.left; leftMargin: 36; top: parent.top; topMargin: 34 }
            text: win.categories[win.category].name
            color: Theme.settingsText
            font { family: Theme.fontFamily; pixelSize: 30; weight: Font.Light }
        }
        Rectangle {
            anchors { left: heading.left; right: parent.right; rightMargin: 36; top: heading.bottom; topMargin: 14 }
            height: 1
            color: Theme.settingsDivider
        }

        // Набор плиток/строк выбранной категории.
        Flickable {
            anchors {
                top: heading.bottom; topMargin: 28
                left: parent.left; leftMargin: 36
                right: parent.right; rightMargin: 36
                bottom: parent.bottom; bottomMargin: 28
            }
            contentHeight: list.implicitHeight
            clip: true
            flickableDirection: Flickable.VerticalFlick

            Column {
                id: list
                width: parent.width
                spacing: 8

                Repeater {
                    model: win.pages[win.category]
                    delegate: Rectangle {
                        required property var modelData
                        required property int index

                        width: list.width
                        height: index === 0 ? 74 : 66
                        color: index === 0 ? Theme.settingsAccent : Theme.settingsTile
                        radius: 2
                        border {
                            width: index === 0 ? 0 : 1
                            color: Theme.settingsDivider
                        }

                        Text {
                            anchors {
                                left: parent.left; leftMargin: 18
                                top: parent.top; topMargin: index === 0 ? 16 : 12
                            }
                            text: modelData.title
                            color: index === 0 ? "white" : Theme.settingsText
                            font {
                                family: Theme.fontFamily
                                pixelSize: index === 0 ? 22 : 16
                                weight: index === 0 ? Font.Light : Font.Normal
                            }
                        }
                        Text {
                            anchors {
                                left: parent.left; leftMargin: 18
                                bottom: parent.bottom; bottomMargin: 12
                            }
                            text: modelData.sub
                            color: index === 0 ? Qt.rgba(1, 1, 1, 0.8) : Theme.settingsTextDim
                            font { family: Theme.fontFamily; pixelSize: 12 }
                        }

                        // Переключатель в стиле Win8 (синий, когда включён).
                        Item {
                            anchors {
                                right: parent.right; rightMargin: 18
                                verticalCenter: parent.verticalCenter
                            }
                            visible: modelData.type === "toggle"
                            width: 58; height: 26

                            Rectangle {
                                anchors.fill: parent
                                radius: 13
                                color: on ? Theme.settingsAccent : "#a0a0a0"
                                property bool on: win.switchOn(modelData.key)
                                Behavior on color { ColorAnimation { duration: 120 } }
                            }
                            Rectangle {
                                x: on ? 32 : 3
                                y: 3
                                width: 20; height: 20
                                radius: 10
                                color: "white"
                                property bool on: win.switchOn(modelData.key)
                                Behavior on x { NumberAnimation { duration: 120 } }
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: win.toggle(modelData.key)
                            }
                        }

                        // Стрелка для строк-ссылок.
                        Text {
                            anchors {
                                right: parent.right; rightMargin: 18
                                verticalCenter: parent.verticalCenter
                            }
                            visible: modelData.type === "link"
                            text: "›"
                            color: Theme.settingsTextDim
                            font { pixelSize: 28 }
                        }
                    }
                }
            }
        }
    }
}

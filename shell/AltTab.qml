import Quickshell
import Quickshell.Wayland
import QtQuick

// Переключатель окон в стиле Windows 8/8.1: тёмная полоса с названием активного
// приложения сверху и ряд миниатюр под ней. Выбранная миниатюра обведена белым
// с зелёным акцентом. Состояние и снимок экрана приходят от композитора (MetroIpc).
PanelWindow {
    id: switcher

    visible: switcher.windows.length > 0
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "metro-alttab"

    readonly property var atState: MetroIpc.alttab
    readonly property var windows: atState && atState.windows ? atState.windows : []
    readonly property int current: atState && atState.index !== undefined ? atState.index : 0
    readonly property var selected: windows.length ? windows[Math.min(Math.max(current, 0), windows.length - 1)] : null
    // Снимок делается композитором в физических пикселях output.
    readonly property real srcScale: atState && atState.output && atState.output.scale ? atState.output.scale : 1
    readonly property string shotUrl: atState && atState.shot ? "file://" + atState.shot : ""
    readonly property int thumbW: Theme.altTabThumbWidth
    readonly property int thumbH: Theme.altTabThumbHeight
    readonly property int captionH: 24
    readonly property int spacing: 14
    readonly property int pad: 12
    readonly property int stripH: 46

    function appName(w) {
        if (!w) return ""
        const entry = w.app_id ? DesktopEntries.heuristicLookup(w.app_id) : null
        return entry && entry.name ? entry.name : (w.app_id || "Window")
    }

    function iconFor(w) {
        if (!w) return ""
        const entry = w.app_id ? DesktopEntries.heuristicLookup(w.app_id) : null
        return Quickshell.iconPath(entry ? entry.icon : "", "application-x-executable")
    }

    // Клик вне карточки отменяет переключение (Esc обрабатывает композитор).
    MouseArea {
        anchors.fill: parent
        z: 0
        onClicked: MetroIpc.send({ cmd: "alttab_cancel" })
    }

    Item {
        id: card
        z: 1
        width: Math.min(switcher.width - 40,
            switcher.windows.length * (switcher.thumbW + switcher.spacing)
                - switcher.spacing + switcher.pad * 2)
        height: switcher.stripH + switcher.thumbH + switcher.pad * 2
        anchors.centerIn: parent
        visible: switcher.windows.length > 0

        Rectangle {
            anchors.fill: parent
            color: Theme.altTabBg
            border { width: 1; color: "#40ffffff" }
            radius: 3
        }

        // Тёмная полоса с названием выбранного приложения.
        Rectangle {
            id: strip
            anchors { left: parent.left; right: parent.right; top: parent.top }
            height: switcher.stripH
            color: Theme.altTabStrip

            Image {
                anchors { left: parent.left; verticalCenter: parent.verticalCenter; leftMargin: 16 }
                width: 26; height: 26
                sourceSize: Qt.size(26, 26)
                source: switcher.iconFor(switcher.selected)
            }
            Text {
                anchors {
                    left: parent.left; right: parent.right
                    verticalCenter: parent.verticalCenter
                    leftMargin: 54; rightMargin: 16
                }
                text: switcher.appName(switcher.selected)
                color: Theme.text
                elide: Text.ElideRight
                font { family: Theme.fontFamily; pixelSize: 16; weight: Font.Light }
            }
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: 1
                color: "#30ffffff"
            }
        }

        Row {
            anchors {
                top: strip.bottom
                topMargin: switcher.pad
                horizontalCenter: parent.horizontalCenter
            }
            spacing: switcher.spacing

            Repeater {
                model: switcher.windows

                delegate: Item {
                    required property var modelData
                    required property int index

                    readonly property bool active: index === switcher.current
                    width: switcher.thumbW
                    height: switcher.thumbH

                    Rectangle {
                        anchors.fill: parent
                        color: "#101010"
                        border {
                            width: active ? 3 : 1
                            color: active ? Theme.altTabSelected : "#45ffffff"
                        }

                        // Миниатюра вырезается из снимка всего экрана по геометрии окна.
                        Item {
                            anchors {
                                left: parent.left; right: parent.right; top: parent.top
                                margins: active ? 3 : 1
                            }
                            height: switcher.thumbH - switcher.captionH - 8
                            clip: true

                            Rectangle { anchors.fill: parent; color: "#181818" }

                            Image {
                                anchors.fill: parent
                                visible: switcher.shotUrl !== ""
                                    && modelData.w > 0 && modelData.h > 0
                                source: switcher.shotUrl
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true
                                sourceClipRect: Qt.rect(
                                    modelData.x * switcher.srcScale,
                                    modelData.y * switcher.srcScale,
                                    modelData.w * switcher.srcScale,
                                    modelData.h * switcher.srcScale)
                            }

                            Image {
                                anchors.centerIn: parent
                                width: 48; height: 48
                                sourceSize: Qt.size(48, 48)
                                visible: switcher.shotUrl === ""
                                source: switcher.iconFor(modelData)
                            }
                        }

                        // Подпись окна.
                        Rectangle {
                            anchors {
                                left: parent.left; right: parent.right; bottom: parent.bottom
                                margins: active ? 3 : 1
                            }
                            height: switcher.captionH - 2
                            color: active ? Theme.altTabStrip : "#90080808"
                            Text {
                                anchors {
                                    fill: parent
                                    leftMargin: 6; rightMargin: 6
                                }
                                text: modelData.title || switcher.appName(modelData)
                                color: active ? Theme.text : Theme.textDim
                                elide: Text.ElideRight
                                verticalAlignment: Text.AlignVCenter
                                font { family: Theme.fontFamily; pixelSize: 11 }
                            }
                        }

                        // Зелёная акцентная полоска снизу у выбранного окна.
                        Rectangle {
                            anchors {
                                left: parent.left; right: parent.right; bottom: parent.bottom
                            }
                            height: active ? 3 : 0
                            color: Theme.altTabAccent
                            visible: active
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: MetroIpc.send({ cmd: "alttab_pick", id: modelData.id })
                    }
                }
            }
        }
    }
}

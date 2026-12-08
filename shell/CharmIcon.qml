import QtQuick

// Win8-подобные белые глифы для Charms bar, нарисованные в Canvas — без внешних иконок.
Item {
    id: icon
    required property string kind

    width: 34
    height: 34

    Canvas {
        anchors.fill: parent
        onPaint: {
            const ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            ctx.strokeStyle = "white"
            ctx.fillStyle = "white"
            ctx.lineWidth = 2.1
            ctx.lineCap = "round"
            ctx.lineJoin = "round"

            if (icon.kind === "Search") {
                ctx.beginPath()
                ctx.arc(14, 14, 8.5, 0, Math.PI * 2)
                ctx.stroke()
                ctx.beginPath()
                ctx.moveTo(20.5, 20.5)
                ctx.lineTo(29, 29)
                ctx.stroke()
            } else if (icon.kind === "Share") {
                // три узла, соединённые линиями — как в Win8
                ctx.beginPath()
                ctx.moveTo(9, 17)
                ctx.lineTo(25, 8)
                ctx.moveTo(9, 17)
                ctx.lineTo(25, 26)
                ctx.stroke()
                for (const p of [[8, 17, 3.6], [26, 8, 3.6], [26, 26, 3.6]]) {
                    ctx.beginPath()
                    ctx.arc(p[0], p[1], p[2], 0, Math.PI * 2)
                    ctx.fill()
                }
            } else if (icon.kind === "Start") {
                // флаг Windows: четыре скошенных квадрата
                ctx.beginPath()
                ctx.moveTo(3, 5); ctx.lineTo(15, 3); ctx.lineTo(15, 15); ctx.lineTo(3, 16); ctx.closePath()
                ctx.moveTo(17, 3); ctx.lineTo(31, 5); ctx.lineTo(31, 16); ctx.lineTo(17, 15); ctx.closePath()
                ctx.moveTo(3, 18); ctx.lineTo(15, 17); ctx.lineTo(15, 29); ctx.lineTo(3, 31); ctx.closePath()
                ctx.moveTo(17, 17); ctx.lineTo(31, 18); ctx.lineTo(31, 31); ctx.lineTo(17, 29); ctx.closePath()
                ctx.fill()
            } else if (icon.kind === "Devices") {
                // монитор + телефон
                ctx.strokeRect(2.5, 5.5, 21, 15)
                ctx.beginPath()
                ctx.moveTo(13, 21); ctx.lineTo(13, 24)
                ctx.moveTo(8, 25); ctx.lineTo(18, 25)
                ctx.stroke()
                ctx.strokeRect(23, 13, 8.5, 17)
                ctx.beginPath()
                ctx.moveTo(26, 28); ctx.lineTo(28.5, 28)
                ctx.stroke()
            } else if (icon.kind === "Settings") {
                // шестерёнка: 8 зубьев + кольцо + центр
                ctx.save()
                ctx.translate(17, 17)
                for (let i = 0; i < 8; i++) {
                    ctx.save()
                    ctx.rotate(i * Math.PI / 4)
                    ctx.fillRect(-2.3, -15.5, 4.6, 6.5)
                    ctx.restore()
                }
                ctx.beginPath()
                ctx.arc(0, 0, 9.5, 0, Math.PI * 2)
                ctx.lineWidth = 3.2
                ctx.stroke()
                ctx.restore()
                ctx.beginPath()
                ctx.arc(17, 17, 3.3, 0, Math.PI * 2)
                ctx.fill()
            }
        }
        Component.onCompleted: requestPaint()
        onWidthChanged: requestPaint()
    }
}

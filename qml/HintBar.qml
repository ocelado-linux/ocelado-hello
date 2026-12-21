import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.ocelado.hello

// Handheld footer with the controller buttons that do something here.
Rectangle {
    id: bar
    property var hints: []
    /// Only the page's hints (the page takes every button)
    property bool exclusive: false
    property bool wizard: false

    implicitHeight: 60
    color: Theme.ground

    Rectangle {
        width: parent.width
        height: 1
        color: "#22302a"
    }

    component Hint: RowLayout {
        property string key
        property string label
        spacing: 8
        Rectangle {
            readonly property bool round: ["A", "B", "X", "Y"].indexOf(parent.key) >= 0
            implicitWidth: round ? 30 : keyLabel.implicitWidth + 16
            implicitHeight: 30
            radius: round ? 15 : 6
            color: parent.key === "A" ? "#3a7d2a" : parent.key === "B" ? "#a33a3a"
                 : parent.key === "X" ? "#1f5fa0" : parent.key === "Y" ? "#8a6d12" : "#33433b"
            Label {
                id: keyLabel
                anchors.centerIn: parent
                text: parent.parent.key
                color: "white"
                font.pixelSize: 14
                font.weight: Font.Bold
            }
        }
        Label {
            text: parent.label
            color: Theme.textSoft
            font.pixelSize: 16
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 28
        anchors.rightMargin: 28
        spacing: 20
        // Fullscreen window: how to leave it with the controller. Shown when
        // there is room next to the page's hints (the top bar has buttons).
        RowLayout {
            id: windowHints
            spacing: 20
            visible: !bar.exclusive && Backend.handheld
                     && implicitWidth + pageHints.implicitWidth + 40 + 56 <= bar.width
            Hint { key: "View"; label: "Minimizar" }
            Hint { key: "Menu"; label: "Cerrar" }
        }
        Item { Layout.fillWidth: true }
        RowLayout {
            id: pageHints
            spacing: 20
            Hint { visible: !bar.exclusive; key: "A"; label: "Seleccionar" }
            Repeater {
                model: bar.hints
                delegate: Hint {
                    required property var modelData
                    key: modelData.key
                    label: modelData.text
                }
            }
            Hint { visible: !bar.exclusive; key: "B"; label: bar.wizard ? "Paso anterior" : "Atrás" }
            Hint { visible: !bar.wizard && !bar.exclusive; key: "L1 R1"; label: "Sección" }
        }
    }
}

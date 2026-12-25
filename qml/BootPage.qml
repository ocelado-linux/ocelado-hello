import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.ocelado.hello

// Session at power-on (editions with Game Mode).
PageBase {
    id: page
    title: "Arranque"
    description: "Qué sesión se abre al encender: el Modo Juego " + (Backend.irori ? "con Irori" : "de Steam") + " o el escritorio."

    SectionLabel { text: "Sesión al encender" }

    Repeater {
        model: [
            { mode: "last", text: "Repetir la última sesión", sub: "Como en SteamOS: si saliste al escritorio, vuelve al Modo Juego al reiniciar" },
            { mode: "gamemode", text: "Siempre Modo Juego", sub: "" },
            { mode: "desktop", text: "Siempre Escritorio", sub: "" }
        ]
        delegate: ListRow {
            required property var modelData
            Layout.fillWidth: true
            text: modelData.text
            subtitle: modelData.sub
            trailing: "radio"
            on: Backend.bootSession === modelData.mode
            onClicked: if (!on) Backend.changeBootSession(modelData.mode)
        }
    }
}

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.ocelado.hello

// Easy Anti-Cheat (Fortnite…) through the system tool ocelado-eac: the app
// only runs it and shows what it says (see src/eac.rs).
PageBase {
    id: page
    title: "Easy Anti-Cheat"
    description: "Para Fortnite y otros juegos con Easy Anti-Cheat. El modo anti-cheat es una entrada de arranque aparte: para jugar hay que arrancar en ella (el botón «Reiniciar en modo anti-cheat» lo hace por ti)."
    hints: [{ key: "X", text: "Comprobación completa" }]

    readonly property var status: Backend.eacJson !== "" ? JSON.parse(Backend.eacJson) : null
    readonly property var result: Backend.eacResultJson !== "" ? JSON.parse(Backend.eacResultJson) : null
    readonly property string phase: !Backend.eacAvailable ? "missing"
                                  : status === null ? "checking" : status.state
    /// Steam Deck with modified firmware (Secure Boot): ocelado-eac --force
    property bool force: false
    readonly property bool deckBlocked: Backend.steamDeck && !force
    /// Warnings and password before running install
    property bool setup: false
    /// The last install said there are boot keys to remove without password
    property bool passwordForced: false
    readonly property bool needPassword: passwordForced || status === null || status.keys_to_remove === true
    property bool showLog: false

    readonly property var steps: [
        "Entradas de arranque anti-cheat",
        "Claves de arranque",
        "Servicio de Easy Anti-Cheat (desde Epic)",
        "Comprobar la BIOS"
    ]

    Component.onCompleted: {
        if (Backend.eacAvailable && !Backend.eacRunning)
            Backend.eacCheck(false)
    }

    Connections {
        target: Backend
        function onEacResultJsonChanged() {
            var r = page.result
            if (!r)
                return
            if (r.needs_password) {
                page.passwordForced = true
                pw1.text = ""
                pw2.text = ""
                page.setup = true
                page.focusOn(pw1)
            }
            if (r.exit_code !== 0 && r.exit_code !== 3 && r.exit_code !== 126)
                page.showLog = true
        }
    }

    function gamepadAction(action) {
        if (action === "x") {
            fullCheck()
            return true
        }
        return false
    }

    function fullCheck() {
        if (Backend.eacAvailable && !Backend.eacChecking && !Backend.eacRunning)
            Backend.eacCheck(true)
    }

    function startSetup() {
        pw1.text = ""
        pw2.text = ""
        page.setup = true
        // The install button is disabled now: move the focus into the card.
        page.focusOn(page.needPassword ? pw1 : startButton)
    }

    // After the layout has placed the newly shown item.
    function focusOn(item) {
        focusTimer.target = item
        focusTimer.restart()
    }
    Timer {
        id: focusTimer
        property Item target: null
        interval: 50
        onTriggered: {
            if (!target || !target.visible)
                return
            target.forceActiveFocus(Qt.TabFocusReason)
            page.ensureVisible(target)
        }
    }

    function startInstall() {
        var pw = page.needPassword ? pw1.text : ""
        pw1.text = ""
        pw2.text = ""
        page.setup = false
        page.passwordForced = false
        page.showLog = false
        Backend.eacInstall(pw, page.force)
        page.focusOn(logButton)
    }

    function askBoot() {
        page.confirm("¿Reiniciar en modo anti-cheat?",
                     "El equipo se reinicia ahora en «Ocelado Linux (anti-cheat)». Guarda lo que tengas abierto. El siguiente arranque vuelve al modo normal.",
                     "Reiniciar", true, function () { Backend.eacBoot() })
    }

    function askReboot() {
        var mok = page.result && page.result.mok_pending
        page.confirm("¿Reiniciar ahora?",
                     mok ? "Aparecerá una pantalla azul (MokManager): Delete MOK → Continue → Yes → tu contraseña → Reboot. Después vuelve aquí y pulsa «Instalar / completar»."
                         : "Guarda lo que tengas abierto. Después vuelve aquí y pulsa «Instalar / completar»: se salta lo que ya está hecho.",
                     "Reiniciar", true, function () { Backend.reboot() })
    }

    function askFirmware() {
        var list = page.result ? page.result.firmware.join(", ") : ""
        page.confirm("¿Reiniciar a la BIOS?",
                     "El equipo se reinicia en la configuración de la BIOS. Activa: " + list + ". Guarda los cambios al salir.",
                     "Reiniciar a la BIOS", true, function () { Backend.rebootToFirmware() })
    }

    // ---- Status ----

    Card {
        Layout.fillWidth: true
        highlighted: page.phase === "boot" || page.phase === "ready"

        RowLayout {
            Layout.fillWidth: true
            spacing: 18
            Rectangle {
                Layout.alignment: Qt.AlignTop
                implicitWidth: Theme.handheld ? 56 : 52
                implicitHeight: implicitWidth
                radius: 12
                color: page.phase === "ready" || page.phase === "boot" ? Theme.accentSoft : Theme.surfaceHigh
                Icon {
                    anchors.centerIn: parent
                    path: Icons.shield
                    size: Theme.iconSize + 6
                    color: page.phase === "install" || page.phase === "error" || page.phase === "missing" ? Theme.amber : Theme.accent
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                RowLayout {
                    spacing: 10
                    Label {
                        text: page.phase === "missing" ? "Falta la herramienta ocelado-eac"
                            : page.phase === "checking" ? "Comprobando…"
                            : page.phase === "error" ? "No se pudo comprobar"
                            : page.phase === "ready" ? "Todo listo"
                            : page.phase === "boot" ? "Instalado: falta arrancar en modo anti-cheat"
                            : page.status.summary
                        color: Theme.text
                        font.pixelSize: Theme.fontLarge
                        font.weight: Font.DemiBold
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                    BusyIndicator {
                        visible: Backend.eacChecking
                        running: visible
                        implicitWidth: 24
                        implicitHeight: 24
                    }
                    Badge {
                        visible: page.status !== null && page.status.anticheat_mode === true
                        text: "Modo anti-cheat"
                        tone: "green"
                    }
                }
                Label {
                    Layout.fillWidth: true
                    text: page.phase === "missing" ? "Actualiza el sistema: viene con ocelado-release 1.56 o posterior."
                        : page.phase === "checking" ? "Mirando la BIOS, las claves de arranque y el servicio de Easy Anti-Cheat."
                        : page.phase === "error" ? page.status.error
                        : page.phase === "ready" ? (page.status.anticheat_mode ? "Estás en modo anti-cheat: ya puedes jugar." : page.status.summary)
                                                   + (page.status.keys_checked ? "" : " Falta comprobar las claves de arranque: pulsa «Comprobación completa».")
                        : page.phase === "boot" ? "Pulsa «Reiniciar en modo anti-cheat» para jugar. El siguiente arranque vuelve al modo normal."
                        : "«Instalar / completar» hace la parte de software y te dice qué activar en la BIOS. Si ya lo hiciste, reinicia y vuelve a pulsarlo: se salta lo que ya está hecho."
                    color: Theme.textMuted
                    font.pixelSize: Theme.fontSmall
                    wrapMode: Text.WordWrap
                }
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 10
            OButton {
                visible: page.phase === "missing"
                kind: "primary"
                text: "Ir a Actualizaciones"
                onClicked: page.navigate("updates")
            }
            OButton {
                visible: page.phase === "boot" || (page.phase === "ready" && !page.status.anticheat_mode)
                kind: "primary"
                iconPath: Icons.power
                text: "Reiniciar en modo anti-cheat"
                enabled: !Backend.busy
                onClicked: page.askBoot()
            }
            OButton {
                id: installButton
                visible: page.phase === "install" && !page.deckBlocked && !Backend.eacRunning
                kind: "primary"
                text: "Instalar / completar"
                enabled: !Backend.busy && !page.setup
                onClicked: page.startSetup()
            }
            OButton {
                visible: page.phase !== "missing"
                text: "Comprobación completa"
                enabled: !Backend.eacChecking && !Backend.eacRunning
                onClicked: page.fullCheck()
            }
        }
    }

    // ---- Steam Deck ----

    Card {
        visible: Backend.steamDeck
        Layout.fillWidth: true
        color: Theme.amberSoft
        border.color: Theme.amberBorder
        Label {
            Layout.fillWidth: true
            text: "Steam Deck: Epic no admite Easy Anti-Cheat para Linux en la Steam Deck. Su BIOS de serie no tiene lo que necesita el arranque seguro."
            color: Theme.amberText
            font.pixelSize: Theme.fontBody
            wrapMode: Text.WordWrap
        }
        ListRow {
            Layout.fillWidth: true
            text: "Tengo la BIOS modificada con Secure Boot activado"
            subtitle: "Opción avanzada. Epic no lo admite: si falla, no hay arreglo."
            trailing: "switch"
            on: page.force
            onClicked: page.force = !page.force
        }
    }

    // ---- Before installing: warnings and password ----

    Card {
        id: setupCard
        visible: page.setup
        Layout.fillWidth: true
        highlighted: true

        Label {
            text: "Antes de empezar"
            color: Theme.text
            font.pixelSize: Theme.fontLarge
            font.weight: Font.DemiBold
        }
        Repeater {
            model: [
                "Si tienes Windows con BitLocker o un disco cifrado que se abre con el TPM, puede que te pida su clave de recuperación una vez. Tenla a mano.",
                "En modo anti-cheat no se cargan drivers externos (DKMS), por ejemplo ryzen_smu o xpad-noone. En el modo normal siguen funcionando.",
                "Instala la entrada de arranque anti-cheat y descarga el servicio de Easy Anti-Cheat de Epic: puede tardar varios minutos."
            ]
            delegate: RowLayout {
                required property string modelData
                Layout.fillWidth: true
                spacing: 10
                Rectangle {
                    Layout.alignment: Qt.AlignTop
                    Layout.topMargin: Theme.fontBody * 0.55
                    implicitWidth: 6
                    implicitHeight: 6
                    radius: 3
                    color: Theme.amber
                }
                Label {
                    Layout.fillWidth: true
                    text: modelData
                    color: Theme.textSoft
                    font.pixelSize: Theme.fontBody
                    wrapMode: Text.WordWrap
                }
            }
        }

        ColumnLayout {
            visible: page.needPassword
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 10
            Label {
                text: "Contraseña para quitar claves de arranque"
                color: Theme.text
                font.pixelSize: Theme.fontBody
                font.weight: Font.DemiBold
            }
            Label {
                Layout.fillWidth: true
                text: (page.status === null && !page.passwordForced
                       ? "Puede que haya claves de arranque que Easy Anti-Cheat no acepta y haya que quitarlas. "
                       : "Hay claves de arranque que Easy Anti-Cheat no acepta y hay que quitarlas. ")
                      + "Elige una contraseña de un solo uso: al reiniciar aparecerá una pantalla azul (MokManager) donde tendrás que volver a escribirla: Delete MOK → Continue → Yes → contraseña → Reboot."
                color: Theme.textMuted
                font.pixelSize: Theme.fontSmall
                wrapMode: Text.WordWrap
            }
            Label {
                Layout.fillWidth: true
                text: "Usa solo letras sin tildes ni ñ y números: esa pantalla usa el teclado inglés. Si tu consola no tiene teclado, conecta uno USB para ese paso."
                color: Theme.textMuted
                font.pixelSize: Theme.fontSmall
                wrapMode: Text.WordWrap
            }
            GridLayout {
                Layout.fillWidth: true
                columns: page.width > 760 ? 2 : 1
                columnSpacing: Theme.gap
                rowSpacing: Theme.gap
                PasswordField { id: pw1; placeholderText: "Contraseña" }
                PasswordField { id: pw2; placeholderText: "Repítela" }
            }
            Label {
                Layout.fillWidth: true
                visible: text !== ""
                text: page.passwordProblem !== "" ? page.passwordProblem
                    : pw1.text !== "" ? "Apúntala o recuérdala: la pedirá la pantalla azul." : ""
                color: page.passwordProblem !== "" ? Theme.danger : Theme.accentSoftText
                font.pixelSize: Theme.fontSmall
                wrapMode: Text.WordWrap
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 10
            Item { Layout.fillWidth: true }
            OButton {
                text: "Cancelar"
                onClicked: {
                    page.setup = false
                    page.focusOn(installButton)
                }
            }
            OButton {
                id: startButton
                kind: "primary"
                text: "Empezar"
                enabled: !Backend.busy && (!page.needPassword || (pw1.text !== "" && page.passwordProblem === ""))
                onClicked: page.startInstall()
            }
        }
    }

    readonly property string passwordProblem: {
        var a = pw1.text, b = pw2.text
        if (a === "")
            return ""
        if (!/^[A-Za-z0-9]*$/.test(a))
            return "Solo letras (sin tildes ni ñ) y números."
        if (a.length < 4)
            return "Al menos 4 caracteres."
        if (b !== a)
            return b === "" ? "Repite la contraseña." : "Las dos contraseñas no coinciden."
        return ""
    }

    component PasswordField: TextField {
        id: field
        Layout.fillWidth: true
        implicitHeight: Theme.buttonHeight
        echoMode: TextInput.Password
        inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhLatinOnly
        placeholderTextColor: Theme.textFaint
        color: Theme.text
        font.pixelSize: Theme.fontBody
        background: Rectangle {
            radius: 10
            color: Theme.window
            border.width: field.activeFocus ? 2 : 1
            border.color: field.activeFocus ? Theme.accent : Theme.borderStrong
        }
    }

    // ---- Progress and result of install ----

    Card {
        id: runCard
        visible: Backend.eacRunning || page.result !== null
        Layout.fillWidth: true

        Label {
            Layout.fillWidth: true
            text: Backend.eacRunning ? "Preparando el modo anti-cheat…"
                : page.result === null ? ""
                : page.result.exit_code === 0 ? "Instalación terminada"
                : page.result.exit_code === 3 ? "Casi está: falta reiniciar"
                : "No se pudo terminar"
            color: Theme.text
            font.pixelSize: Theme.fontLarge
            font.weight: Font.DemiBold
            wrapMode: Text.WordWrap
        }

        Repeater {
            model: page.steps
            delegate: RowLayout {
                id: stepRow
                required property string modelData
                required property int index
                readonly property int number: index + 1
                readonly property bool finished: page.result !== null && !Backend.eacRunning
                readonly property bool failed: finished && page.result.exit_code !== 0 && page.result.exit_code !== 3
                                               && number === Math.max(1, Backend.eacStep)
                readonly property bool done: Backend.eacStep > number
                                             || (finished && !failed && Backend.eacStep >= number)
                readonly property bool current: Backend.eacRunning && Backend.eacStep === number
                Layout.fillWidth: true
                spacing: 12
                Item {
                    implicitWidth: Theme.iconSize + 4
                    implicitHeight: implicitWidth
                    BusyIndicator {
                        anchors.fill: parent
                        visible: stepRow.current
                        running: visible
                    }
                    Icon {
                        anchors.centerIn: parent
                        visible: stepRow.failed || stepRow.done
                        path: stepRow.failed ? Icons.cross : Icons.check
                        size: Theme.iconSize
                        color: stepRow.failed ? Theme.danger : Theme.accent
                    }
                    Rectangle {
                        // still to do
                        anchors.centerIn: parent
                        visible: !stepRow.current && !stepRow.failed && !stepRow.done
                        width: Theme.iconSize * 0.6
                        height: width
                        radius: width / 2
                        color: "transparent"
                        border.width: 2
                        border.color: Theme.borderStrong
                    }
                }
                Label {
                    Layout.fillWidth: true
                    text: stepRow.modelData
                          + (stepRow.current && stepRow.number === 1 ? " · puede tardar varios minutos" : "")
                    color: stepRow.current || stepRow.done ? Theme.text : stepRow.failed ? Theme.danger : Theme.textFaint
                    font.pixelSize: Theme.fontBody
                    font.weight: stepRow.current ? Font.DemiBold : Font.Normal
                    wrapMode: Text.WordWrap
                }
            }
        }

        // What to do next
        ColumnLayout {
            visible: !Backend.eacRunning && page.result !== null
            Layout.fillWidth: true
            Layout.topMargin: 4
            spacing: 8

            Label {
                Layout.fillWidth: true
                visible: text !== ""
                text: page.result === null ? ""
                    : page.result.exit_code === 0 ? "Todo listo. Reinicia en modo anti-cheat para jugar."
                    : page.result.error
                color: page.result !== null && page.result.exit_code === 0 ? Theme.accentSoftText : Theme.danger
                font.pixelSize: Theme.fontBody
                wrapMode: Text.WordWrap
            }
            Label {
                Layout.fillWidth: true
                visible: page.result !== null && page.result.service_failed
                text: "No se pudo descargar el servicio de Easy Anti-Cheat de Epic. Revisa la conexión a internet y vuelve a pulsar «Instalar / completar»."
                color: Theme.amberText
                font.pixelSize: Theme.fontBody
                wrapMode: Text.WordWrap
            }
            Repeater {
                model: page.result === null || page.result.exit_code !== 3 ? [] : page.nextSteps()
                delegate: RowLayout {
                    required property string modelData
                    required property int index
                    Layout.fillWidth: true
                    spacing: 10
                    Label {
                        Layout.alignment: Qt.AlignTop
                        text: (index + 1) + "."
                        color: Theme.accent
                        font.pixelSize: Theme.fontBody
                        font.weight: Font.DemiBold
                    }
                    Label {
                        Layout.fillWidth: true
                        text: modelData
                        color: Theme.textSoft
                        font.pixelSize: Theme.fontBody
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }

        Flow {
            Layout.fillWidth: true
            Layout.topMargin: 4
            spacing: 10
            OButton {
                // the status card above shows it too once the check is redone
                visible: !Backend.eacRunning && page.result !== null && page.result.exit_code === 0
                         && page.phase !== "boot"
                kind: "primary"
                iconPath: Icons.power
                text: "Reiniciar en modo anti-cheat"
                enabled: !Backend.busy
                onClicked: page.askBoot()
            }
            OButton {
                visible: !Backend.eacRunning && page.result !== null && page.result.exit_code === 3
                         && (page.result.restart || page.result.mok_pending)
                kind: "primary"
                iconPath: Icons.power
                text: "Reiniciar"
                onClicked: page.askReboot()
            }
            OButton {
                visible: !Backend.eacRunning && page.result !== null && page.result.firmware.length > 0
                kind: page.result !== null && (page.result.restart || page.result.mok_pending) ? "secondary" : "primary"
                text: "Reiniciar a la BIOS"
                onClicked: page.askFirmware()
            }
            OButton {
                id: logButton
                visible: Backend.eacLog !== "" || Backend.eacRunning
                text: page.showLog ? "Ocultar detalles" : "Ver detalles"
                onClicked: {
                    page.showLog = !page.showLog
                    if (page.showLog)
                        Qt.callLater(function () {
                            logView.contentY = Math.max(0, logView.contentHeight - logView.height)
                            page.ensureVisible(logBox)
                        })
                }
            }
        }

        Rectangle {
            id: logBox
            visible: page.showLog && Backend.eacLog !== ""
            Layout.fillWidth: true
            Layout.preferredHeight: Theme.handheld ? 300 : 260
            radius: 10
            color: Theme.ground
            border.color: Theme.border
            Flickable {
                id: logView
                anchors.fill: parent
                anchors.margins: 12
                clip: true
                contentWidth: width
                contentHeight: logText.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                TextEdit {
                    id: logText
                    width: logView.width
                    text: Backend.eacLog
                    readOnly: true
                    selectByMouse: true
                    activeFocusOnTab: false
                    wrapMode: TextEdit.WrapAnywhere
                    color: Theme.textSoft
                    font.family: "monospace"
                    font.pixelSize: Theme.fontSmall
                    // Follow the end while it runs
                    onTextChanged: if (Backend.eacRunning) Qt.callLater(function () {
                        logView.contentY = Math.max(0, logView.contentHeight - logView.height)
                    })
                }
            }
        }
    }

    function nextSteps() {
        var r = page.result, out = []
        if (r.mok_pending)
            out.push("Reinicia. Aparecerá una pantalla azul (MokManager): Delete MOK → Continue → Yes → tu contraseña → Reboot.")
        else if (r.restart)
            out.push("Reinicia para terminar de instalar la entrada de arranque anti-cheat.")
        if (r.firmware.length > 0)
            out.push("Activa en la BIOS: " + r.firmware.join("; ") + ". El botón «Reiniciar a la BIOS» te lleva allí.")
        out.push("Después vuelve aquí y pulsa «Instalar / completar» otra vez: se salta lo que ya está hecho.")
        return out
    }

    // ---- Checklist from ocelado-eac status ----

    Repeater {
        model: page.status !== null ? page.status.sections : []
        delegate: ColumnLayout {
            id: section
            required property var modelData
            Layout.fillWidth: true
            spacing: 8

            SectionLabel {
                Layout.topMargin: 6
                text: section.modelData.title
            }
            Repeater {
                model: section.modelData.notes
                delegate: Label {
                    required property string modelData
                    Layout.fillWidth: true
                    text: modelData
                    color: Theme.textMuted
                    font.pixelSize: Theme.fontSmall
                    wrapMode: Text.WordWrap
                }
            }
            Repeater {
                model: section.modelData.checks
                delegate: Rectangle {
                    id: checkRow
                    required property var modelData
                    Layout.fillWidth: true
                    // Controller: each row is a stop, so the list scrolls
                    activeFocusOnTab: Theme.handheld
                    implicitHeight: checkColumn.implicitHeight + (Theme.handheld ? 24 : 18)
                    radius: 10
                    color: Theme.surface
                    border.width: activeFocus ? Theme.focusWidth : 1
                    border.color: activeFocus ? Theme.accent : (modelData.ok ? Theme.border : "#5a3238")

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        spacing: 12
                        Icon {
                            Layout.alignment: Qt.AlignTop
                            Layout.topMargin: Theme.handheld ? 12 : 9
                            path: checkRow.modelData.ok ? Icons.check : Icons.cross
                            size: Theme.iconSize * 0.9
                            color: checkRow.modelData.ok ? Theme.accent : Theme.danger
                        }
                        ColumnLayout {
                            id: checkColumn
                            Layout.fillWidth: true
                            spacing: 3
                            Label {
                                Layout.fillWidth: true
                                text: checkRow.modelData.text
                                color: checkRow.modelData.ok ? Theme.textSoft : Theme.text
                                font.pixelSize: Theme.fontBody
                                font.weight: checkRow.modelData.ok ? Font.Normal : Font.Medium
                                wrapMode: Text.WordWrap
                            }
                            Repeater {
                                model: checkRow.modelData.notes
                                delegate: Label {
                                    required property string modelData
                                    Layout.fillWidth: true
                                    text: modelData
                                    color: checkRow.modelData.ok ? Theme.textMuted : Theme.danger
                                    font.pixelSize: Theme.fontSmall
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

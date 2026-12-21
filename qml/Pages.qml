pragma Singleton
import QtQuick
import org.ocelado.hello

// The app's sections, in navigation order.
QtObject {
    readonly property var all: [
        { id: "welcome", title: "Bienvenida", short: "Inicio", icon: Icons.home, file: "WelcomePage.qml" },
        { id: "updates", title: "Actualizaciones", short: "Actualizar", icon: Icons.updates, file: "UpdatesPage.qml" },
        { id: "boot", title: "Arranque", short: "Arranque", icon: Icons.power, file: "BootPage.qml", gameMode: true },
        { id: "storage", title: "Almacenamiento", short: "Discos", icon: Icons.storage, file: "StoragePage.qml" },
        { id: "decky", title: "Decky", short: "Decky", icon: Icons.decky, file: "DeckyPage.qml", gameMode: true },
        { id: "eac", title: "Easy Anti-Cheat", short: "Anti-cheat", icon: Icons.shield, file: "EacPage.qml" },
        { id: "controllers", title: "Mandos y hardware", short: "Mandos", icon: Icons.controllers, file: "ControllersPage.qml" },
        { id: "apps", title: "Aplicaciones", short: "Apps", icon: Icons.apps, file: "AppsPage.qml" },
        { id: "help", title: "Ayuda y comunidad", short: "Ayuda", icon: Icons.help, file: "HelpPage.qml" }
    ]

    /// Sections shown for this edition (Decky only with Game Mode).
    function visible(gameModeEdition) {
        return all.filter(function (p) { return !p.gameMode || gameModeEdition })
    }

    function find(id) {
        for (var i = 0; i < all.length; ++i)
            if (all[i].id === id)
                return all[i]
        return null
    }
}

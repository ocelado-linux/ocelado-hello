//! Recommended apps.
//!
//! Most come from Flathub and go to the user's Flatpak installation: no
//! polkit authorization is needed (Game Mode has no agent to ask for one),
//! and Flathub is added there if missing. A few are not on Flathub: they
//! come from their developer's own Flatpak repository (added to the user's
//! installation too) or as the developer's AppImage in ~/Applications.

use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::config::home_dir;

/// Where an app is installed from.
#[derive(Debug, Clone, Copy)]
pub enum Source {
    Flathub,
    /// The developer's own Flatpak repository.
    Remote { name: &'static str, url: &'static str },
    /// The x86_64 AppImage of the newest GitHub release (prereleases too),
    /// checked against the sha256 GitHub publishes. It updates itself.
    AppImage {
        repo: &'static str,
        /// File name in ~/Applications
        file: &'static str,
        /// Menu entry written to ~/.local/share/applications/<desktop>.desktop
        desktop: &'static str,
        wm_class: &'static str,
        /// URL scheme it handles ("" for none)
        scheme: &'static str,
        icon_url: &'static str,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    /// Shipped with Ocelado (shown as included, not installable here).
    pub bundled: bool,
    #[serde(skip)]
    pub source: Source,
}

pub const APPS: &[App] = &[
    App { id: "com.heroicgameslauncher.hgl", name: "Heroic Games Launcher", description: "Epic, GOG y Amazon", category: "Juegos de otras tiendas", bundled: false, source: Source::Flathub },
    App { id: "net.lutris.Lutris", name: "Lutris", description: "Juegos y lanzadores varios", category: "Juegos de otras tiendas", bundled: false, source: Source::Flathub },
    App { id: "com.usebottles.bottles", name: "Bottles", description: "Programas de Windows", category: "Juegos de otras tiendas", bundled: false, source: Source::Flathub },
    App { id: "protonplus", name: "ProtonPlus", description: "Versiones de Proton", category: "Compatibilidad", bundled: true, source: Source::Flathub },
    App { id: "faugus-launcher", name: "Faugus Launcher", description: "Juegos con UMU y Proton", category: "Compatibilidad", bundled: true, source: Source::Flathub },
    App { id: "net.retrodeck.retrodeck", name: "RetroDECK", description: "Emuladores todo en uno", category: "Emulación", bundled: false, source: Source::Flathub },
    App { id: "com.discordapp.Discord", name: "Discord", description: "Chat de voz y texto", category: "Comunicación y grabación", bundled: false, source: Source::Flathub },
    App { id: "com.obsproject.Studio", name: "OBS Studio", description: "Grabar y emitir", category: "Comunicación y grabación", bundled: false, source: Source::Flathub },
    App { id: "com.stremio.Stremio", name: "Stremio", description: "Películas, series y TV con complementos", category: "Multimedia", bundled: false, source: Source::Flathub },
    App {
        id: "com.recomplauncher.app",
        name: "RecompLauncher",
        description: "Ports nativos de juegos de consola (recomps). AppImage oficial",
        category: "Emulación",
        bundled: false,
        source: Source::AppImage {
            repo: "elripalda/RecompLauncher",
            file: "RecompLauncher.AppImage",
            desktop: "recomplauncher",
            wm_class: "recomplauncher",
            scheme: "recomplauncher",
            icon_url: "https://raw.githubusercontent.com/elripalda/RecompLauncher/main/src-tauri/icons/128x128.png",
        },
    },
    App {
        id: "ai.storyteller.artcraft-launcher",
        name: "ArtCraft Launcher",
        description: "Instala y actualiza las apps de ArtCraft. Desde el repositorio de ArtCraft",
        category: "Creatividad",
        bundled: false,
        source: Source::Remote { name: "artcraft-oci", url: "https://getartcraft.com/artcraft-oci.flatpakrepo" },
    },
];

pub const FLATHUB_REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

#[derive(Debug, Clone, Serialize)]
pub struct AppState {
    #[serde(flatten)]
    pub app: App,
    pub installed: bool,
}

fn flatpak_installed(id: &str) -> bool {
    Command::new("flatpak")
        .args(["info", id])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn applications_dir() -> PathBuf {
    home_dir().join("Applications")
}

fn is_installed(app: &App) -> bool {
    match app.source {
        Source::AppImage { file, .. } => applications_dir().join(file).is_file(),
        _ => app.bundled || flatpak_installed(app.id),
    }
}

pub fn app_states() -> Vec<AppState> {
    APPS.iter()
        .map(|a| AppState { app: a.clone(), installed: is_installed(a) })
        .collect()
}

/// Runs flatpak and turns a failure into its last error line.
fn flatpak(args: &[&str]) -> Result<(), String> {
    let out = Command::new("flatpak")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("No se pudo ejecutar flatpak: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let last = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    Err(if last.is_empty() {
        format!("flatpak terminó con error ({})", out.status)
    } else {
        format!("flatpak: {last}")
    })
}

/// Installs the chosen apps (Flatpaks in the user installation, AppImages
/// in ~/Applications). Blocking. Goes on with the rest when one fails and
/// reports every failure at the end.
pub fn install(ids: &[String]) -> Result<(), String> {
    let apps: Vec<&App> = APPS
        .iter()
        .filter(|a| !a.bundled && ids.iter().any(|id| id == a.id))
        .collect();
    if apps.is_empty() {
        return Ok(());
    }
    let mut errors = Vec::new();
    // Flathub first: the other repositories take their runtimes from it.
    if apps.iter().any(|a| !matches!(a.source, Source::AppImage { .. })) {
        flatpak(&["remote-add", "--user", "--if-not-exists", "flathub", FLATHUB_REPO])?;
    }
    let flathub: Vec<&str> = apps
        .iter()
        .filter(|a| matches!(a.source, Source::Flathub))
        .map(|a| a.id)
        .collect();
    if !flathub.is_empty() {
        let mut args = vec!["install", "--user", "-y", "--noninteractive", "flathub"];
        args.extend(flathub);
        if let Err(e) = flatpak(&args) {
            errors.push(e);
        }
    }
    for app in &apps {
        let result = match app.source {
            Source::Flathub => continue,
            Source::Remote { name, url } => {
                flatpak(&["remote-add", "--user", "--if-not-exists", name, url]).and_then(|_| {
                    flatpak(&["install", "--user", "-y", "--noninteractive", name, app.id])
                })
            }
            Source::AppImage { .. } => install_appimage(app),
        };
        if let Err(e) = result {
            errors.push(format!("{}: {e}", app.name));
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("\n")) }
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .build()
        .into()
}

const USER_AGENT: &str = concat!("ocelado-hello/", env!("CARGO_PKG_VERSION"));

/// Download URL and sha256 of the x86_64 AppImage in the newest release
/// that has one (GitHub's list is newest first and includes prereleases).
pub fn pick_appimage(releases_json: &str) -> Option<(String, String)> {
    let releases: Value = serde_json::from_str(releases_json).ok()?;
    releases.as_array()?.iter().filter(|r| r.get("draft").and_then(Value::as_bool) != Some(true)).find_map(|r| {
        r.get("assets")?.as_array()?.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?;
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".appimage") || !(lower.contains("amd64") || lower.contains("x86_64")) {
                return None;
            }
            let url = a.get("browser_download_url")?.as_str()?.to_string();
            let sha = a.get("digest")?.as_str()?.strip_prefix("sha256:")?.to_string();
            Some((url, sha))
        })
    })
}

fn download(url: &str, to: &PathBuf, timeout: u64) -> Result<(), String> {
    let mut response = agent(timeout)
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("no se pudo descargar: {e}"))?;
    let mut file = fs::File::create(to).map_err(|e| format!("no se pudo guardar: {e}"))?;
    std::io::copy(&mut response.body_mut().as_reader(), &mut file)
        .map_err(|e| format!("la descarga se cortó: {e}"))?;
    file.flush().map_err(|e| e.to_string())
}

fn sha256_of(path: &PathBuf) -> Option<String> {
    let out = Command::new("sha256sum").arg(path).output().ok()?;
    String::from_utf8_lossy(&out.stdout).split_whitespace().next().map(str::to_string)
}

fn install_appimage(app: &App) -> Result<(), String> {
    let Source::AppImage { repo, file, desktop, wm_class, scheme, icon_url } = app.source else {
        return Err("no es una AppImage".into());
    };
    let body = agent(20)
        .get(&format!("https://api.github.com/repos/{repo}/releases?per_page=10"))
        .header("User-Agent", USER_AGENT)
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| format!("no se pudo consultar GitHub: {e}"))?;
    let (url, sha) = pick_appimage(&body).ok_or("no hay ninguna AppImage publicada en GitHub")?;

    let dir = applications_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(file);
    let partial = dir.join(format!(".{file}.part"));
    let result = download(&url, &partial, 1800).and_then(|_| {
        if sha256_of(&partial).as_deref() == Some(sha.as_str()) {
            Ok(())
        } else {
            Err("la descarga no coincide con la publicada en GitHub".into())
        }
    });
    if let Err(e) = result {
        let _ = fs::remove_file(&partial);
        return Err(e);
    }
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    fs::rename(&partial, &target).map_err(|e| e.to_string())?;

    // Menu entry, with the icon if it can be fetched
    let icons = home_dir().join(".local/share/icons/hicolor/128x128/apps");
    let icon = icons.join(format!("{desktop}.png"));
    let have_icon = fs::create_dir_all(&icons).is_ok() && download(icon_url, &icon, 30).is_ok();
    let apps_dir = home_dir().join(".local/share/applications");
    fs::create_dir_all(&apps_dir).map_err(|e| e.to_string())?;
    fs::write(apps_dir.join(format!("{desktop}.desktop")), desktop_entry(app, &target, wm_class, scheme, have_icon.then_some(desktop)))
        .map_err(|e| e.to_string())?;
    let _ = Command::new("update-desktop-database").arg(&apps_dir).status();
    Ok(())
}

fn desktop_entry(app: &App, exec: &PathBuf, wm_class: &str, scheme: &str, icon: Option<&str>) -> String {
    let mut s = format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec=\"{}\"{}\nIcon={}\nCategories=Game;\nTerminal=false\nStartupWMClass={}\n",
        app.name,
        app.description,
        exec.display(),
        if scheme.is_empty() { "" } else { " %u" },
        icon.unwrap_or("applications-games"),
        wm_class,
    );
    if !scheme.is_empty() {
        s.push_str(&format!("MimeType=x-scheme-handler/{scheme};\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_newest_x86_appimage() {
        let json = r#"[
          {"draft":false,"assets":[{"name":"RecompLauncher_0.96.0_aarch64.AppImage","browser_download_url":"a","digest":"sha256:1"}]},
          {"draft":false,"assets":[
             {"name":"RecompLauncher_0.95.0_amd64.deb","browser_download_url":"b","digest":"sha256:2"},
             {"name":"RecompLauncher_0.95.0_amd64.AppImage","browser_download_url":"c","digest":"sha256:3"}]},
          {"draft":false,"assets":[{"name":"RecompLauncher_0.94.0_amd64.AppImage","browser_download_url":"d","digest":"sha256:4"}]}
        ]"#;
        assert_eq!(pick_appimage(json), Some(("c".into(), "3".into())));
        // no digest: not trusted
        assert_eq!(pick_appimage(r#"[{"assets":[{"name":"x_amd64.AppImage","browser_download_url":"e"}]}]"#), None);
    }

    #[test]
    fn every_app_has_a_unique_id() {
        let mut ids: Vec<&str> = APPS.iter().map(|a| a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), APPS.len());
    }
}

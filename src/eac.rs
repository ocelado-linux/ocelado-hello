//! Easy Anti-Cheat Linux v2 (Fortnite…) through the system tool
//! `ocelado-eac` (ocelado-release ≥ 1.56). Nothing is checked here: the app
//! runs the tool, reads its output and shows it in Spanish.
//!
//! `ocelado-eac status` prints sections (a line without indentation), then
//! `  OK    text` / `  NO    text` items, `        note` lines (8 spaces) for
//! the item above, a blank line and a one-line summary. Exit 0 = no
//! problems, 1 = some NO.
//!
//! `ocelado-eac install --yes --mok-password-stdin [--force]` prints
//! `1/4 …` … `4/4 …` step lines with indented details, then `Next:` lines.
//! Exit 0 = all set, 3 = restart and/or firmware changes pending, 1 = error,
//! 2 = bad option.

use serde::Serialize;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

/// The tool. `OCELADO_EAC` overrides it for development.
pub fn tool_path() -> PathBuf {
    std::env::var_os("OCELADO_EAC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/bin/ocelado-eac"))
}

pub fn available() -> bool {
    tool_path().is_file()
}

// ---- status ----

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Check {
    pub ok: bool,
    /// Spanish text (the tool's text when there is no translation).
    pub text: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Section {
    /// firmware, keys, eventlog, kernel, service or other
    pub id: String,
    pub title: String,
    /// Notes not attached to an item (e.g. "not checked").
    pub notes: Vec<String>,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Status {
    /// "ready" (in anti-cheat mode, nothing missing), "boot" (installed:
    /// only booting into the anti-cheat entry is missing), "install"
    /// (something to install or enable) or "error" (could not run it).
    pub state: String,
    pub exit_code: i32,
    /// Run as root (pkexec).
    pub full: bool,
    /// The boot keys in the TPM event log were checked (only as root).
    pub keys_checked: bool,
    pub problems: usize,
    pub summary: String,
    pub sections: Vec<Section>,
    /// Running from the anti-cheat boot entry now.
    pub anticheat_mode: bool,
    /// Boot keys to remove: `install` will want a password for MokManager.
    pub keys_to_remove: bool,
    /// Error text when state is "error".
    pub error: String,
}

const OK_PREFIX: &str = "  OK    ";
const NO_PREFIX: &str = "  NO    ";
const NOTE_PREFIX: &str = "        ";

/// Removes colour escapes, in case the tool thinks it writes to a terminal.
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn section_id(title: &str) -> &'static str {
    if title == "Firmware" {
        "firmware"
    } else if title == "Keys" {
        "keys"
    } else if title.starts_with("Boot keys") {
        "eventlog"
    } else if title.starts_with("Running kernel") {
        "kernel"
    } else if title.starts_with("Easy Anti-Cheat service") {
        "service"
    } else {
        "other"
    }
}

fn section_title(id: &str, raw: &str) -> String {
    match id {
        "firmware" => "BIOS / firmware".into(),
        "keys" => "Claves de arranque".into(),
        "eventlog" => "Claves con las que ha arrancado el equipo".into(),
        "kernel" => "Kernel en uso".into(),
        "service" => "Servicio de Easy Anti-Cheat".into(),
        _ => raw.into(),
    }
}

/// Text inside the last parentheses of `s` after `prefix`, e.g.
/// "IOMMU translating (domains: DMA )" → "DMA".
fn paren_after<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(prefix)?;
    let a = rest.find('(')?;
    let b = rest.rfind(')')?;
    (b > a).then(|| rest[a + 1..b].trim())
}

/// Spanish for an item of `ocelado-eac status`; unknown text is kept.
pub fn translate_check(text: &str) -> String {
    let t = text.trim();
    let fixed = match t {
        "UEFI boot" => "Arranque UEFI",
        "not booted in UEFI mode" => "El equipo no ha arrancado en modo UEFI",
        "Secure Boot enabled" => "Arranque seguro (Secure Boot) activado",
        "Secure Boot disabled" => "Arranque seguro (Secure Boot) desactivado",
        "TPM 2.0" => "Chip de seguridad TPM 2.0",
        "no TPM 2.0" => "Sin chip de seguridad TPM 2.0",
        "measured boot (TPM event log)" => "El arranque queda registrado en el TPM",
        "no TPM event log (measured boot)" => "El arranque no queda registrado en el TPM",
        "IOMMU available in firmware" => "IOMMU disponible en la BIOS",
        "IOMMU off in firmware" => "IOMMU desactivado en la BIOS",
        "Ocelado Linux Secure Boot CA enrolled: EAC does not accept it yet" => {
            "La clave de arranque de Ocelado está instalada y EAC aún no la acepta"
        }
        "no Ocelado CA in MOK (not accepted by EAC yet)" => {
            "La clave de arranque de Ocelado no está instalada (EAC aún no la acepta)"
        }
        "no other MOK keys" => "No hay otras claves de arranque",
        "other MOK keys enrolled (EAC accepts only well-known keys):" => {
            "Hay otras claves de arranque y EAC solo acepta las conocidas:"
        }
        "no boot keys recorded (Secure Boot off?)" => {
            "No hay claves registradas (¿arranque seguro desactivado?)"
        }
        "openSUSE kernel-default (openSUSE Secure Boot CA)" => "Kernel de openSUSE (kernel-default)",
        "not kernel-default: the anti-cheat entries boot it" => {
            "No es el kernel de openSUSE que usa el modo anti-cheat"
        }
        "booted from the anti-cheat entry" => "Arrancado en modo anti-cheat",
        "not booted from the anti-cheat entry" => "No has arrancado en modo anti-cheat",
        "kernel lockdown" => "Kernel protegido (lockdown)",
        "kernel lockdown off" => "Kernel sin proteger (lockdown desactivado)",
        "kexec disabled" => "kexec desactivado",
        "kexec enabled" => "kexec activado",
        "IOMMU not active" => "IOMMU sin activar",
        "BPF LSM" => "Módulo de seguridad BPF activo",
        "BPF LSM not active" => "Módulo de seguridad BPF sin activar",
        "kernel BTF" => "Kernel con BTF",
        "kernel without BTF (update the kernel)" => "Kernel sin BTF (actualiza el sistema)",
        "kernel not tainted" => "Sin drivers externos ni sin firmar",
        "easyanticheat_eos installed" => "Servicio de Easy Anti-Cheat instalado",
        "easyanticheat_eos not installed" => "Servicio de Easy Anti-Cheat sin instalar",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.into();
    }
    if let Some(d) = paren_after(t, "IOMMU translating") {
        return format!("IOMMU activo (dominios: {})", d.trim_start_matches("domains:").trim());
    }
    if let Some(d) = paren_after(t, "IOMMU in passthrough") {
        return format!("IOMMU en modo passthrough (dominios: {})", d.trim_start_matches("domains:").trim());
    }
    if let Some(n) = paren_after(t, "kernel tainted") {
        return format!("Hay drivers externos o sin firmar cargados ({n})");
    }
    if let Some(e) = t.strip_prefix("cannot read the TPM event log: ") {
        return format!("No se pudo leer el registro del TPM: {e}");
    }
    t.into()
}

/// Spanish for a note line; unknown text (key names, modules) is kept.
pub fn translate_note(text: &str) -> String {
    let t = text.trim();
    if t.starts_with("enable it in the firmware settings") {
        return "Actívalo en la BIOS (botón «Reiniciar a la BIOS»).".into();
    }
    if t.starts_with("enable fTPM") {
        return "Actívalo en la BIOS: fTPM en AMD o PTT en Intel.".into();
    }
    if t.starts_with("enable IOMMU") {
        return "Actívalo en la BIOS: IOMMU, AMD-Vi o VT-d.".into();
    }
    if t.starts_with("for EAC: sudo mokutil --delete") {
        return "«Instalar / completar» la quita. Los kernels de Ocelado necesitarán entonces el arranque seguro desactivado.".into();
    }
    if t.starts_with("remove them with:") {
        return "«Instalar / completar» las quita.".into();
    }
    if t.starts_with("not checked:") {
        return "Sin comprobar: pulsa «Comprobación completa».".into();
    }
    if t.starts_with("not a distribution key") {
        return "No es una clave de una distribución: EAC rechazará este arranque.".into();
    }
    if t == "run: ocelado-eac boot" {
        return "Se arregla arrancando en modo anti-cheat.".into();
    }
    if t.starts_with("launch the game once") {
        return "«Instalar / completar» lo instala desde Epic.".into();
    }
    if let Some(m) = t.strip_prefix("module ") {
        return format!("Driver {}", m.replace("O = out of tree, E = unsigned", "O = externo, E = sin firmar"));
    }
    t.into()
}

fn translate_summary(text: &str, problems: usize) -> String {
    let t = text.trim();
    if t.starts_with("Everything EAC Linux v2 checks is in place") {
        "Todo listo para Easy Anti-Cheat.".into()
    } else if t.starts_with("No problems found, but the boot keys were not checked") {
        "Sin problemas, pero faltan por comprobar las claves de arranque: pulsa «Comprobación completa».".into()
    } else if t.contains("problem(s)") {
        if problems == 1 { "Falta 1 cosa".into() } else { format!("Faltan {problems} cosas") }
    } else {
        t.into()
    }
}

/// Parses the output of `ocelado-eac status`.
pub fn parse_status(output: &str, exit_code: i32, full: bool) -> Status {
    let lines: Vec<String> = output.lines().map(strip_ansi).collect();
    let last = lines.iter().rposition(|l| !l.trim().is_empty());
    let mut sections: Vec<Section> = Vec::new();
    let mut raw_summary = String::new();
    let mut anticheat_mode = false;

    for (i, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(text) = line.strip_prefix(OK_PREFIX).or_else(|| line.strip_prefix(NO_PREFIX)) {
            let ok = line.starts_with(OK_PREFIX);
            if ok && text.trim() == "booted from the anti-cheat entry" {
                anticheat_mode = true;
            }
            if sections.is_empty() {
                sections.push(Section { id: "other".into(), title: String::new(), notes: vec![], checks: vec![] });
            }
            let s = sections.last_mut().unwrap();
            s.checks.push(Check { ok, text: translate_check(text), notes: vec![] });
        } else if let Some(text) = line.strip_prefix(NOTE_PREFIX) {
            let note = translate_note(text);
            if let Some(s) = sections.last_mut() {
                match s.checks.last_mut() {
                    Some(c) => c.notes.push(note),
                    None => s.notes.push(note),
                }
            }
        } else if !line.starts_with(' ') {
            if Some(i) == last && !sections.is_empty() {
                raw_summary = line.clone();
            } else {
                let id = section_id(line.trim());
                sections.push(Section {
                    id: id.into(),
                    title: section_title(id, line.trim()),
                    notes: vec![],
                    checks: vec![],
                });
            }
        }
    }

    let problems = sections.iter().flat_map(|s| &s.checks).filter(|c| !c.ok).count();
    let only_kernel_missing = sections
        .iter()
        .filter(|s| s.checks.iter().any(|c| !c.ok))
        .all(|s| s.id == "kernel");
    let keys_to_remove = sections.iter().any(|s| s.id == "keys" && s.checks.iter().any(|c| !c.ok));
    // Booted normally, what is missing can only be in the "running kernel"
    // section: installed, it only takes booting into the anti-cheat entry.
    let state = if sections.is_empty() {
        "error"
    } else if exit_code == 0 {
        "ready"
    } else if !anticheat_mode && only_kernel_missing {
        "boot"
    } else {
        "install"
    };
    let keys_checked = !sections.iter().any(|s| s.id == "eventlog" && s.checks.is_empty());
    Status {
        state: state.into(),
        exit_code,
        full,
        keys_checked,
        problems,
        summary: translate_summary(&raw_summary, problems),
        sections,
        anticheat_mode,
        keys_to_remove,
        error: if state == "error" { output.trim().to_string() } else { String::new() },
    }
}

fn error_status(message: String) -> Status {
    Status {
        state: "error".into(),
        exit_code: -1,
        full: false,
        keys_checked: false,
        problems: 0,
        summary: String::new(),
        sections: vec![],
        anticheat_mode: false,
        keys_to_remove: false,
        error: message,
    }
}

/// `ocelado-eac status`, as the user or (full) as root through pkexec.
pub fn status(full: bool) -> Status {
    if !available() {
        return error_status("Falta la herramienta ocelado-eac: actualiza el sistema.".into());
    }
    let mut cmd = if full {
        let mut c = Command::new("pkexec");
        c.arg(tool_path());
        c
    } else {
        Command::new(tool_path())
    };
    let output = match cmd.arg("status").stdin(Stdio::null()).output() {
        Ok(o) => o,
        Err(e) => return error_status(format!("No se pudo ejecutar ocelado-eac: {e}")),
    };
    let code = output.status.code().unwrap_or(-1);
    if full {
        match code {
            126 => return error_status("Autorización cancelada.".into()),
            127 => return error_status("No tienes permiso para hacer esto.".into()),
            _ => {}
        }
    }
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&output.stderr).into_owned();
    }
    parse_status(&text, code, full)
}

// ---- install ----

/// What `ocelado-eac install` said, for the screen after it finishes.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct InstallResult {
    /// 0 all set, 3 restart/firmware pending, 1 error, 2 bad option;
    /// 126/127 authorization cancelled or refused, -1 not started.
    pub exit_code: i32,
    /// Boot keys removal waits for the blue MokManager screen.
    pub mok_pending: bool,
    /// Things to enable in the BIOS, in Spanish.
    pub firmware: Vec<String>,
    /// A restart is needed (new boot entries, keys or both).
    pub restart: bool,
    /// The Easy Anti-Cheat service could not be downloaded from Epic.
    pub service_failed: bool,
    /// There are boot keys to remove and no password was given.
    pub needs_password: bool,
    /// Steam Deck without --force.
    pub steam_deck: bool,
    /// One-line message for errors.
    pub error: String,
}

/// `"2/4 Machine Owner Keys"` → `Some((2, 4))`.
pub fn step_of(line: &str) -> Option<(u32, u32)> {
    let line = strip_ansi(line);
    let head = line.split_whitespace().next()?;
    let (a, b) = head.split_once('/')?;
    if line.starts_with(' ') {
        return None;
    }
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn translate_firmware(item: &str) -> String {
    let t = item.trim();
    if t.starts_with("Secure Boot") {
        "Arranque seguro (Secure Boot), en modo estándar con las claves de Microsoft".into()
    } else if t.starts_with("TPM 2.0") {
        "Chip de seguridad TPM 2.0 (fTPM en AMD, PTT en Intel)".into()
    } else if t.starts_with("IOMMU") {
        "IOMMU (AMD-Vi en AMD, VT-d en Intel)".into()
    } else {
        t.into()
    }
}

/// Reads the whole log (stdout and stderr) of `install` and its exit code.
pub fn parse_install(log: &str, exit_code: i32) -> InstallResult {
    let mut r = InstallResult { exit_code, ..Default::default() };
    let mut in_next = false;
    let mut step = 0;
    let (mut step1_seen, mut step1_skipped) = (false, false);
    for raw in log.lines() {
        let line = strip_ansi(raw);
        let t = line.trim();
        if let Some((n, _)) = step_of(&line) {
            step = n;
            step1_seen |= n == 1;
        }
        if step == 1 && t == "already installed" {
            step1_skipped = true;
        }
        if let Some(item) = t.strip_prefix("enable: ") {
            r.firmware.push(translate_firmware(item));
        }
        if t.starts_with("not installed: download it by hand") || t == "download failed" {
            r.service_failed = true;
        }
        if t == "no password on stdin" {
            r.needs_password = true;
        }
        if t.starts_with("Steam Deck: Easy Anti-Cheat Linux v2 does not support it") {
            r.steam_deck = true;
        }
        if t == "Next:" {
            in_next = true;
            continue;
        }
        if in_next && t.starts_with("- ") {
            if t.contains("Delete MOK") {
                r.mok_pending = true;
            }
            if t.starts_with("- restart") {
                r.restart = true;
            }
        }
    }
    // New boot entries (a new snapshot): restart to use them.
    if exit_code == 3 && ((step1_seen && !step1_skipped) || r.firmware.is_empty()) {
        r.restart = true;
    }
    r.error = match exit_code {
        0 | 3 => String::new(),
        126 => "Autorización cancelada.".into(),
        127 => "No tienes permiso para hacer esto.".into(),
        2 => "La app llamó a ocelado-eac con una opción que no existe (fallo de ocelado-hello).".into(),
        _ if r.steam_deck => "Epic no admite Easy Anti-Cheat para Linux en la Steam Deck.".into(),
        _ if r.needs_password => "Hay claves de arranque que quitar: hace falta una contraseña.".into(),
        _ => {
            let last = log
                .lines()
                .map(strip_ansi)
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or_default();
            if last.trim().is_empty() {
                "La instalación falló.".into()
            } else {
                format!("La instalación falló: {}", last.trim())
            }
        }
    };
    r
}

/// Runs `pkexec ocelado-eac install --yes --mok-password-stdin [--force]`.
/// `password` goes to stdin (the tool reads one line only when there are
/// boot keys to remove); stdin is closed either way. Every output line
/// (stdout and stderr) is passed to `on_line` as it comes.
pub fn install(
    password: Option<String>,
    force: bool,
    on_line: impl Fn(String) + Send + Sync + 'static,
) -> (InstallResult, String) {
    if !available() {
        let r = InstallResult {
            exit_code: -1,
            error: "Falta la herramienta ocelado-eac: actualiza el sistema.".into(),
            ..Default::default()
        };
        return (r, String::new());
    }
    let mut cmd = Command::new("pkexec");
    cmd.arg(tool_path()).args(["install", "--yes", "--mok-password-stdin"]);
    if force {
        cmd.arg("--force");
    }
    let mut child = match cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => {
            let r = InstallResult {
                exit_code: -1,
                error: format!("No se pudo ejecutar pkexec: {e}"),
                ..Default::default()
            };
            return (r, String::new());
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        if let Some(pw) = password {
            // A closed pipe (nothing to remove, tool already gone) is fine.
            let _ = stdin.write_all(pw.as_bytes()).and_then(|_| stdin.write_all(b"\n"));
        }
        // dropped: EOF
    }

    let log = Arc::new(Mutex::new(String::new()));
    let on_line = Arc::new(on_line);
    let reader = |pipe: Box<dyn std::io::Read + Send>| {
        let log = Arc::clone(&log);
        let on_line = Arc::clone(&on_line);
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                let line = strip_ansi(&line);
                if let Ok(mut l) = log.lock() {
                    l.push_str(&line);
                    l.push('\n');
                }
                on_line(line);
            }
        })
    };
    let out = child.stdout.take().map(|p| reader(Box::new(p)));
    let err = child.stderr.take().map(|p| reader(Box::new(p)));
    let status = child.wait();
    for t in [out, err].into_iter().flatten() {
        let _ = t.join();
    }
    let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
    let log = log.lock().map(|l| l.clone()).unwrap_or_default();
    (parse_install(&log, code), log)
}

// ---- boot ----

/// `pkexec ocelado-eac boot`: restarts once into the anti-cheat entry.
/// Only returns when it failed (otherwise the computer restarts).
pub fn boot() -> Result<(), String> {
    if !available() {
        return Err("Falta la herramienta ocelado-eac: actualiza el sistema.".into());
    }
    let output = Command::new("pkexec")
        .arg(tool_path())
        .arg("boot")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("No se pudo ejecutar pkexec: {e}"))?;
    match output.status.code() {
        Some(0) => Ok(()),
        Some(126) => Err("Autorización cancelada.".into()),
        Some(127) => Err("No tienes permiso para hacer esto.".into()),
        _ => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("No anti-cheat entry in the boot menu") {
                Err("No hay entrada anti-cheat en el menú de arranque: pulsa «Instalar / completar».".into())
            } else {
                let last = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
                Err(if last.is_empty() { "No se pudo reiniciar en modo anti-cheat.".into() } else { last.to_string() })
            }
        }
    }
}

/// Restarts into the firmware settings (BIOS/UEFI setup).
pub fn reboot_to_firmware() -> Result<(), String> {
    Command::new("systemctl")
        .args(["reboot", "--firmware-setup"])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("No se pudo reiniciar a la BIOS: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Booted normally, as user, after `install` (only booting is missing).
    const NORMAL: &str = "\
Firmware
  OK    UEFI boot
  OK    Secure Boot enabled
  OK    TPM 2.0
  OK    measured boot (TPM event log)
  OK    IOMMU available in firmware
Keys
  OK    no Ocelado CA in MOK (not accepted by EAC yet)
  OK    no other MOK keys
Boot keys in the TPM event log (what EAC compares with its list)
        not checked: run 'sudo ocelado-eac status' to read the TPM event log
Running kernel (6.17.9-1-default)
  OK    openSUSE kernel-default (openSUSE Secure Boot CA)
  NO    not booted from the anti-cheat entry
        run: ocelado-eac boot
  NO    kernel lockdown off
  OK    kexec disabled
  NO    IOMMU in passthrough (domains: identity )
  OK    BPF LSM
  OK    kernel BTF
  NO    kernel tainted (12288)
        module ryzen_smu: OE (O = out of tree, E = unsigned)
Easy Anti-Cheat service
  OK    easyanticheat_eos installed

4 problem(s). Fix them in that order; 'ocelado-eac install' does the software part.
";

    #[test]
    fn parses_sections_items_and_notes() {
        let s = parse_status(NORMAL, 1, false);
        let ids: Vec<&str> = s.sections.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["firmware", "keys", "eventlog", "kernel", "service"]);
        assert_eq!(s.problems, 4);
        assert_eq!(s.summary, "Faltan 4 cosas");
        assert_eq!(s.sections[2].notes, ["Sin comprobar: pulsa «Comprobación completa»."]);
        assert!(s.sections[2].checks.is_empty());
        assert!(!s.keys_checked);
        assert_eq!(s.sections[3].title, "Kernel en uso");
        let kernel = &s.sections[3].checks;
        assert!(kernel[0].ok);
        assert!(!kernel[1].ok);
        assert_eq!(kernel[1].notes, ["Se arregla arrancando en modo anti-cheat."]);
        assert_eq!(kernel[4].text, "IOMMU en modo passthrough (dominios: identity)");
        assert_eq!(kernel[7].notes, ["Driver ryzen_smu: OE (O = externo, E = sin firmar)"]);
        // installed: booting into the anti-cheat entry is what is missing
        assert_eq!(s.state, "boot");
        assert!(!s.anticheat_mode);
        assert!(!s.keys_to_remove);
    }

    #[test]
    fn something_to_install() {
        let out = "\
Firmware
  OK    UEFI boot
  NO    Secure Boot disabled
        enable it in the firmware settings (UEFI Firmware Settings in the boot menu)
Keys
  NO    Ocelado Linux Secure Boot CA enrolled: EAC does not accept it yet
        for EAC: sudo mokutil --delete /usr/share/ocelado/secureboot/ocelado-secureboot-ca.der
  NO    other MOK keys enrolled (EAC accepts only well-known keys):
        CN=Some DKMS key
        remove them with: sudo mokutil --delete <cert>
Easy Anti-Cheat service
  NO    easyanticheat_eos not installed
        launch the game once and accept 'Easy Anti-Cheat service required'

4 problem(s). Fix them in that order; 'ocelado-eac install' does the software part.
";
        let s = parse_status(out, 1, true);
        assert_eq!(s.state, "install");
        assert!(s.keys_to_remove);
        assert_eq!(s.sections[1].checks[1].notes[0], "CN=Some DKMS key");
        assert_eq!(s.sections[1].checks[1].notes[1], "«Instalar / completar» las quita.");
    }

    #[test]
    fn ready_in_anticheat_mode_with_colours() {
        let out = "Running kernel (6.17.9-1-default)\n  \u{1b}[32mOK\u{1b}[0m    booted from the anti-cheat entry\n\nEverything EAC Linux v2 checks is in place.\n";
        let s = parse_status(out, 0, true);
        assert_eq!(s.state, "ready");
        assert!(s.anticheat_mode && s.keys_checked);
        assert_eq!(s.summary, "Todo listo para Easy Anti-Cheat.");
    }

    #[test]
    fn unknown_text_is_kept() {
        assert_eq!(translate_check("something new"), "something new");
        assert_eq!(translate_note("CN=Microsoft Corporation UEFI CA 2011"), "CN=Microsoft Corporation UEFI CA 2011");
        assert_eq!(parse_status("", 1, false).state, "error");
    }

    #[test]
    fn steps() {
        assert_eq!(step_of("1/4 Anti-cheat boot entries (openSUSE kernel-default)"), Some((1, 4)));
        assert_eq!(step_of("    already installed"), None);
        assert_eq!(step_of("Next:"), None);
    }

    #[test]
    fn install_results() {
        let log = "\
1/4 Anti-cheat boot entries (openSUSE kernel-default)
    already installed

2/4 Machine Owner Keys
    remove: CN = Ocelado Linux Secure Boot CA
    one-time password: type it again on the blue MokManager screen

3/4 Easy Anti-Cheat service
    downloading from Epic: https://example
    download failed
    not installed: download it by hand from

4/4 Firmware
    enable: TPM 2.0 (fTPM on AMD, PTT on Intel)

Next:
 - restart; on the blue screen: Delete MOK -> Continue -> Yes, password, Reboot
 - enable the items above in the firmware: sudo systemctl reboot --firmware-setup
 - then run 'ocelado-eac install' again (it skips what is done) or 'ocelado-eac boot'
";
        let r = parse_install(log, 3);
        assert!(r.mok_pending && r.restart && r.service_failed);
        assert_eq!(r.firmware, ["Chip de seguridad TPM 2.0 (fTPM en AMD, PTT en Intel)"]);
        assert!(r.error.is_empty());

        let r = parse_install("2/4 Machine Owner Keys\nno password on stdin\n", 1);
        assert!(r.needs_password);

        let r = parse_install("Steam Deck: Easy Anti-Cheat Linux v2 does not support it (Epic).\n", 1);
        assert!(r.steam_deck);
        assert_eq!(r.error, "Epic no admite Easy Anti-Cheat para Linux en la Steam Deck.");

        let r = parse_install("1/4 x\nAll set. Restart into the anti-cheat entry with: ocelado-eac boot\n", 0);
        assert!(!r.restart && r.firmware.is_empty() && r.error.is_empty());
    }
}

use std::path::Path;
use std::process::{Command, Stdio};

/// Devuelve true si `cmd` existe en el PATH.
pub fn command_exists(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let candidate = dir.join(cmd);
                candidate.is_file() && is_executable(&candidate)
            })
        })
        .unwrap_or(false)
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// Ejecuta un comando y devuelve stdout. En caso de fallo devuelve un mensaje
/// legible con el stderr del programa.
pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("no se pudo ejecutar `{cmd}`: {e}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        Err(if detail.is_empty() {
            format!("`{cmd}` terminó con {}", output.status)
        } else {
            detail.to_string()
        })
    }
}

/// Igual que [`run`], pero limita el tiempo de ejecución con `timeout(1)`.
/// Se usa con herramientas que pueden quedarse esperando a un daemon.
pub fn run_timeout(secs: u64, cmd: &str, args: &[&str]) -> Result<String, String> {
    if !command_exists("timeout") {
        return run(cmd, args);
    }

    let secs = secs.to_string();
    let mut full = Vec::with_capacity(args.len() + 2);
    full.push(secs.as_str());
    full.push(cmd);
    full.extend_from_slice(args);

    let output = Command::new("timeout")
        .args(&full)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("no se pudo ejecutar `timeout`: {e}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        Err(if detail.is_empty() {
            format!("`{cmd}` no respondió a tiempo")
        } else {
            detail.to_string()
        })
    }
}

/// Normaliza un nombre de dispositivo para poder comparar nombres que vienen
/// de fuentes distintas (xinput, Hyprland, /proc, ratbagctl).
///
/// Ejemplo: "ELAN1203:00 04F3:307A Touchpad" y
/// "elan1203:00-04f3:307a-touchpad" producen la misma cadena.
pub fn normalize_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

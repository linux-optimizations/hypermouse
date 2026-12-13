use eframe::egui;

use crate::devices;
use crate::hyprland;
use crate::model::{Device, Settings};
use crate::util::command_exists;
use crate::x11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendKind {
    X11,
    Hyprland,
    Unsupported,
}

impl BackendKind {
    pub fn label(self) -> &'static str {
        match self {
            BackendKind::X11 => "X11 · xinput",
            BackendKind::Hyprland => "Hyprland · hyprctl",
            BackendKind::Unsupported => "Sesión no compatible",
        }
    }

    pub fn supported(self) -> bool {
        !matches!(self, BackendKind::Unsupported)
    }

    pub fn accent(self) -> egui::Color32 {
        match self {
            BackendKind::X11 | BackendKind::Hyprland => crate::theme::OK,
            BackendKind::Unsupported => crate::theme::WARN,
        }
    }

    pub fn note(self) -> Option<&'static str> {
        match self {
            BackendKind::X11 => None,
            BackendKind::Hyprland => Some(
                "Los ajustes se aplican en caliente. Para conservarlos al reiniciar, ejecuta \
                 `hypermouse --apply` al iniciar Hyprland.",
            ),
            BackendKind::Unsupported => Some(
                "En KDE/GNOME Wayland solo se puede cambiar el polling rate con libratbag. \
                 Para sensibilidad, aceleración y touchpad usa la configuración del escritorio.",
            ),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SystemInfo {
    pub kind: BackendKind,
    pub devices: Vec<Device>,
    pub warnings: Vec<String>,
}

/// Detecta la sesión y enumera los dispositivos.
pub fn detect() -> SystemInfo {
    let proc_devices = devices::read_proc_devices();
    let ratbag = devices::read_ratbag_devices();

    let session = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_lowercase();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    let is_hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
    let has_display = std::env::var_os("DISPLAY").is_some();

    let mut warnings = Vec::new();

    if is_hyprland && command_exists("hyprctl") {
        match hyprland::list(&proc_devices, &ratbag) {
            Ok(devices) => {
                return SystemInfo {
                    kind: BackendKind::Hyprland,
                    devices,
                    warnings,
                };
            }
            Err(error) => warnings.push(error),
        }
    }

    let is_x11 = session == "x11" || (session.is_empty() && has_display);
    if is_x11 {
        if command_exists("xinput") {
            let devices = match x11::list(&proc_devices, &ratbag) {
                Ok(devices) => devices,
                Err(error) => {
                    warnings.push(error);
                    devices::generic_devices(&proc_devices, &ratbag)
                }
            };
            return SystemInfo {
                kind: BackendKind::X11,
                devices,
                warnings,
            };
        }
        warnings.push("xinput no está instalado; no se pueden aplicar ajustes en X11".to_string());
    } else if is_hyprland {
        warnings.push(
            "Hyprland está activo pero hyprctl no respondió; se muestra la detección genérica"
                .to_string(),
        );
    } else if session == "wayland" || !has_display {
        if desktop.contains("kde") || desktop.contains("gnome") {
            warnings.push(format!(
                "Sesión {desktop} Wayland no compatible: el compositor no expone ajustes de \
                 puntero por línea de comandos"
            ));
        } else {
            warnings.push(format!(
                "Sesión gráfica no compatible (XDG_SESSION_TYPE={session:?}, \
                 XDG_CURRENT_DESKTOP={desktop:?})"
            ));
        }
    } else {
        warnings.push("no se detectó un backend de configuración compatible".to_string());
    }

    SystemInfo {
        kind: BackendKind::Unsupported,
        devices: devices::generic_devices(&proc_devices, &ratbag),
        warnings,
    }
}

/// Aplica los ajustes del dispositivo. Devuelve avisos no fatales.
pub fn apply(
    device: &Device,
    settings: &Settings,
    kind: BackendKind,
) -> Result<Vec<String>, String> {
    // En sesiones sin backend de puntero (KDE/GNOME Wayland, etc.) el polling
    // rate sigue siendo independiente del compositor: se aplica con libratbag.
    if !kind.supported() {
        let rate = polling_only_rate(device, settings)?;
        devices::set_polling(device, rate)?;
        return Ok(Vec::new());
    }

    let mut warnings = match kind {
        BackendKind::X11 => x11::apply(device, settings)?,
        BackendKind::Hyprland => hyprland::apply(device, settings)?,
        BackendKind::Unsupported => unreachable!("la sesión no soportada se gestiona arriba"),
    };

    if let Some(rate) = settings.polling_rate {
        if device.has_polling() {
            if let Err(error) = devices::set_polling(device, rate) {
                warnings.push(error);
            }
        } else {
            warnings.push(
                "polling rate no aplicado: el dispositivo no está soportado por libratbag"
                    .to_string(),
            );
        }
    }

    Ok(warnings)
}

/// En sesiones sin backend de puntero solo se puede aplicar el polling rate,
/// y únicamente si libratbag reconoce el dispositivo.
fn polling_only_rate(device: &Device, settings: &Settings) -> Result<u32, String> {
    if !device.has_polling() {
        return Err(
            "en esta sesión solo se puede cambiar el polling rate, y este dispositivo no \
             está soportado por libratbag"
                .to_string(),
        );
    }
    settings.polling_rate.ok_or_else(|| {
        "selecciona una frecuencia de polling para aplicar en esta sesión".to_string()
    })
}

/// Lee el estado actual del dispositivo para inicializar la interfaz.
pub fn read_current(device: &Device, kind: BackendKind) -> Settings {
    match kind {
        BackendKind::X11 => x11::read(device),
        BackendKind::Hyprland => hyprland::read(device),
        BackendKind::Unsupported => {
            let mut settings = Settings::defaults_for(device.kind);
            settings.polling_rate = device.polling_current;
            settings
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccelProfile, DeviceKind};

    fn mouse_with_ratbag(ratbag: bool) -> Device {
        let mut device = Device::new("Logitech G305", DeviceKind::Mouse, "prueba");
        if ratbag {
            device.ratbag_name = Some("Logitech G305".to_string());
        }
        device
    }

    #[test]
    fn unsupported_rejects_devices_without_libratbag() {
        let device = mouse_with_ratbag(false);
        let mut settings = Settings::defaults_for(DeviceKind::Mouse);
        settings.polling_rate = Some(1000);

        let error = polling_only_rate(&device, &settings).unwrap_err();
        assert!(error.contains("no está soportado por libratbag"), "{error}");
    }

    #[test]
    fn unsupported_requires_a_polling_rate() {
        let device = mouse_with_ratbag(true);
        let settings = Settings::defaults_for(DeviceKind::Mouse);

        let error = polling_only_rate(&device, &settings).unwrap_err();
        assert!(error.contains("selecciona una frecuencia"), "{error}");
    }

    #[test]
    fn unsupported_accepts_polling_for_libratbag_device() {
        let device = mouse_with_ratbag(true);
        let mut settings = Settings::defaults_for(DeviceKind::Mouse);
        settings.polling_rate = Some(500);

        assert_eq!(polling_only_rate(&device, &settings), Ok(500));
    }

    #[test]
    fn unsupported_read_current_keeps_polling() {
        let mut device = mouse_with_ratbag(true);
        device.polling_current = Some(250);

        let settings = read_current(&device, BackendKind::Unsupported);

        assert_eq!(settings.polling_rate, Some(250));
        assert_eq!(settings.accel_profile, AccelProfile::Flat);
    }
}

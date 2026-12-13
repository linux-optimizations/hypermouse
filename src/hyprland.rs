use serde_json::Value;

use crate::devices::{self, ProcDevice, RatbagDevice};
use crate::model::{Device, DeviceKind, ScrollMethod, Settings};
use crate::util::{command_exists, normalize_name, run};

/// Lista ratones y touchpads desde `hyprctl devices -j`.
///
/// En Hyprland los touchpads aparecen dentro de `mice`; `touch` corresponde a
/// pantallas táctiles y no se gestiona aquí.
pub fn list(proc_devices: &[ProcDevice], ratbag: &[RatbagDevice]) -> Result<Vec<Device>, String> {
    if !command_exists("hyprctl") {
        return Err("hyprctl no está disponible".to_string());
    }

    let output = run("hyprctl", &["devices", "-j"])
        .map_err(|error| format!("no se pudo consultar Hyprland: {error}"))?;
    let json: Value = serde_json::from_str(&output)
        .map_err(|error| format!("respuesta inesperada de hyprctl: {error}"))?;

    parse_devices(&json, proc_devices, ratbag)
}

pub fn parse_devices(
    json: &Value,
    proc_devices: &[ProcDevice],
    ratbag: &[RatbagDevice],
) -> Result<Vec<Device>, String> {
    let mice = json
        .get("mice")
        .and_then(Value::as_array)
        .ok_or_else(|| "hyprctl no devolvió la lista de ratones".to_string())?;

    let mut devices: Vec<Device> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for entry in mice {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            continue;
        };
        if name.trim().is_empty() || name.to_lowercase().contains("virtual") {
            continue;
        }

        let meta = devices::find_proc(name, proc_devices);
        if let Some(meta) = meta {
            if meta.kind().is_none() {
                continue;
            }
        }

        let kind = meta
            .and_then(ProcDevice::kind)
            .or_else(|| devices::kind_from_name(name))
            .unwrap_or(DeviceKind::Mouse);

        let normalized = normalize_name(name);
        if normalized.is_empty() || !seen.insert(normalized) {
            continue;
        }

        let mut device = Device::new(name, kind, "Hyprland · hyprctl");
        device.hypr_name = Some(name.to_string());
        device.sensitivity_hint = entry
            .get("sensitivity")
            .and_then(Value::as_f64)
            .map(|value| value as f32);
        devices::enrich_device(&mut device, proc_devices);
        devices::attach_ratbag(&mut device, ratbag);
        devices.push(device);
    }

    let devices = devices::drop_touchpad_mouse_shadows(devices);

    if devices.is_empty() {
        return Err("Hyprland no reportó ningún ratón o touchpad".to_string());
    }

    Ok(devices)
}

pub fn read(device: &Device) -> Settings {
    let mut settings = Settings::defaults_for(device.kind);
    if let Some(value) = device.sensitivity_hint {
        settings.sensitivity = value.clamp(-1.0, 1.0);
    }
    settings.polling_rate = device.polling_current;
    settings
}

pub fn apply(device: &Device, settings: &Settings) -> Result<Vec<String>, String> {
    let name = device
        .hypr_name
        .as_deref()
        .ok_or_else(|| "el dispositivo no tiene un nombre de Hyprland".to_string())?;

    if name.contains('[') || name.contains(']') {
        return Err("el nombre del dispositivo contiene caracteres no compatibles".to_string());
    }

    // La sensibilidad es el ajuste principal: si falla, se considera un error.
    set_keyword(name, "sensitivity", &format!("{:.3}", settings.sensitivity))?;

    let mut warnings = Vec::new();
    let mut optional = vec![(
        "accel_profile",
        settings.accel_profile.hypr_value().to_string(),
    )];

    optional.push((
        "natural_scroll",
        bool_value(settings.natural_scroll).to_string(),
    ));

    if device.kind == DeviceKind::Touchpad {
        optional.push((
            "disable_while_typing",
            bool_value(settings.disable_while_typing).to_string(),
        ));
        optional.push((
            "tap-to-click",
            bool_value(settings.tap_to_click).to_string(),
        ));
        optional.push((
            "tap-and-drag",
            bool_value(settings.tap_and_drag).to_string(),
        ));
        optional.push((
            "tap-and-drag-lock",
            bool_value(settings.drag_lock).to_string(),
        ));
        optional.push((
            "scroll_method",
            settings.scroll_method.hypr_value().to_string(),
        ));

        if settings.scroll_method == ScrollMethod::Button {
            optional.push(("scroll_button", settings.scroll_button.to_string()));
        }
    }

    for (option, value) in optional {
        if let Err(error) = set_keyword(name, option, &value) {
            warnings.push(format!("{option}: {error}"));
        }
    }

    Ok(warnings)
}

fn set_keyword(name: &str, option: &str, value: &str) -> Result<(), String> {
    let keyword = format!("device[{name}]:{option}");
    let output = run("hyprctl", &["keyword", &keyword, value])
        .map_err(|error| format!("hyprctl rechazó {option}: {error}"))?;
    let lower = output.to_lowercase();
    if lower.contains("error") || lower.contains("invalid") || lower.contains("does not exist") {
        return Err(format!("hyprctl rechazó {option}: {output}"));
    }
    Ok(())
}

fn bool_value(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_hyprland_devices() {
        let json = json!({
            "mice": [
                {"name": "logitech-g305", "sensitivity": -0.35, "defaultSpeed": 0.0},
                {"name": "elan1203:00-04f3:3140-touchpad"},
                {"name": "hyprland-virtual-pointer"},
                {"name": "logitech-g305"}
            ],
            "touch": [
                {"name": "wacom-touchscreen"}
            ]
        });

        let devices = parse_devices(&json, &[], &[]).unwrap();
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "logitech-g305");
        assert_eq!(devices[0].kind, DeviceKind::Mouse);
        assert_eq!(devices[0].sensitivity_hint, Some(-0.35));
        assert_eq!(devices[1].kind, DeviceKind::Touchpad);
    }
}

use crate::devices::{self, ProcDevice, RatbagDevice};
use crate::model::{AccelProfile, Device, DeviceKind, ScrollMethod, Settings};
use crate::util::{command_exists, run};

/// Propiedades relevantes que expone `xinput list-props`.
struct Props {
    text: String,
}

impl Props {
    fn load(id: u32) -> Result<Self, String> {
        let id = id.to_string();
        run("xinput", &["list-props", &id]).map(|text| Self { text })
    }

    fn has(&self, name: &str) -> bool {
        self.values(name).is_some()
    }

    fn values(&self, name: &str) -> Option<Vec<f32>> {
        let line = self.text.lines().find_map(|line| {
            let line = line.trim_start();
            let rest = line.strip_prefix(name)?;
            if !rest.starts_with(" (") {
                return None;
            }
            Some(line)
        })?;

        let (_, rest) = line.split_once("):")?;
        let values: Vec<f32> = rest
            .trim()
            .split(',')
            .filter_map(|value| value.trim().parse::<f32>().ok())
            .collect();
        (!values.is_empty()).then_some(values)
    }

    fn float(&self, name: &str) -> Option<f32> {
        self.values(name).and_then(|values| values.first().copied())
    }

    fn boolean(&self, name: &str) -> Option<bool> {
        self.float(name).map(|value| value != 0.0)
    }
}

fn is_pointer(device: &str) -> bool {
    device.contains("[slave") && device.contains("pointer")
}

/// Parsea `xinput list --short`.
///
/// Ejemplo de línea:
/// `⎜   ↳ Logitech G305                           	id=10	[slave  pointer  (2)]`
pub fn parse_xinput_list(output: &str) -> Vec<(u32, String)> {
    output
        .lines()
        .filter(|line| is_pointer(line))
        .filter_map(|line| {
            let id_pos = line.rfind("id=")?;
            let id = line[id_pos + 3..]
                .split_whitespace()
                .next()?
                .parse::<u32>()
                .ok()?;

            let mut name = line[..id_pos].trim_end();
            name = name.trim_start_matches(|c: char| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '⎜' | '⎡'
                            | '⎣'
                            | '↳'
                            | '┣'
                            | '┃'
                            | '┗'
                            | '┠'
                            | '└'
                            | '├'
                            | '│'
                            | '|'
                    )
            });
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            Some((id, name.to_string()))
        })
        .collect()
}

/// Lista los punteros reales de la sesión X11.
pub fn list(proc_devices: &[ProcDevice], ratbag: &[RatbagDevice]) -> Result<Vec<Device>, String> {
    if !command_exists("xinput") {
        return Err("xinput no está instalado".to_string());
    }

    let output = run("xinput", &["list", "--short"])
        .map_err(|error| format!("no se pudo consultar xinput: {error}"))?;
    let entries = parse_xinput_list(&output);

    let mut devices: Vec<Device> = Vec::new();

    for (id, name) in entries {
        let Ok(props) = Props::load(id) else {
            continue;
        };

        // Descartar dispositivos que no son punteros configurables.
        let pointer_props = [
            "libinput Accel Speed",
            "Device Accel Constant Deceleration",
            "libinput Tapping Enabled",
        ];
        if !pointer_props.iter().any(|property| props.has(property)) {
            continue;
        }

        // Si /proc conoce el dispositivo y dice que no es ratón/touchpad
        // (por ejemplo, una pantalla táctil), no lo mostramos.
        if let Some(meta) = devices::find_proc(&name, proc_devices) {
            if meta.kind().is_none() {
                continue;
            }
        }

        let kind = devices::find_proc(&name, proc_devices)
            .and_then(ProcDevice::kind)
            .or_else(|| devices::kind_from_name(&name))
            .or_else(|| {
                if props.has("libinput Tapping Enabled") {
                    Some(DeviceKind::Touchpad)
                } else {
                    Some(DeviceKind::Mouse)
                }
            });

        let Some(kind) = kind else {
            continue;
        };

        let mut device = Device::new(&name, kind, "X11 · xinput");
        device.xinput_id = Some(id);
        devices::enrich_device(&mut device, proc_devices);
        devices::attach_ratbag(&mut device, ratbag);

        // Dos ratones con el mismo nombre necesitan claves distintas.
        if devices.iter().any(|other| other.name == device.name) {
            device.key = format!("{} (id {})", device.name, id);
        }

        devices.push(device);
    }

    let devices = devices::drop_touchpad_mouse_shadows(devices);

    if devices.is_empty() {
        return Err("xinput no reportó ningún ratón o touchpad".to_string());
    }

    Ok(devices)
}

/// Lee los ajustes actuales desde las propiedades de libinput/Xorg.
pub fn read(device: &Device) -> Settings {
    let mut settings = Settings::defaults_for(device.kind);
    settings.polling_rate = device.polling_current;

    let Some(id) = device.xinput_id else {
        return settings;
    };
    let Ok(props) = Props::load(id) else {
        return settings;
    };

    if let Some(value) = props.float("libinput Accel Speed") {
        settings.sensitivity = value.clamp(-1.0, 1.0);
    }

    if let Some(values) = props.values("libinput Accel Profile Enabled") {
        // [adaptive, flat]
        if values.get(1).is_some_and(|flat| *flat != 0.0) {
            settings.accel_profile = AccelProfile::Flat;
        } else {
            settings.accel_profile = AccelProfile::Adaptive;
        }
    }

    if let Some(value) = props.boolean("libinput Natural Scrolling Enabled") {
        settings.natural_scroll = value;
    }
    if let Some(value) = props.boolean("libinput Disable While Typing Enabled") {
        settings.disable_while_typing = value;
    }
    if let Some(value) = props.boolean("libinput Tapping Enabled") {
        settings.tap_to_click = value;
    }
    if let Some(value) = props.boolean("libinput Tapping Drag Enabled") {
        settings.tap_and_drag = value;
    }
    if let Some(value) = props.boolean("libinput Tapping Drag Lock Enabled") {
        settings.drag_lock = value;
    }

    if let Some(values) = props.values("libinput Scroll Method Enabled") {
        settings.scroll_method = if values.first().is_some_and(|v| *v != 0.0) {
            ScrollMethod::TwoFinger
        } else if values.get(1).is_some_and(|v| *v != 0.0) {
            ScrollMethod::Edge
        } else if values.get(2).is_some_and(|v| *v != 0.0) {
            ScrollMethod::Button
        } else {
            ScrollMethod::Disabled
        };
    }

    if let Some(value) = props.float("libinput Button Scrolling Button") {
        settings.scroll_button = value as u8;
    }

    settings
}

fn value_arg(value: f32) -> String {
    if (value - value.round()).abs() < 0.0001 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.6}")
    }
}

fn set_prop(id: u32, property: &str, values: &[f32]) -> Result<(), String> {
    let id = id.to_string();
    let args: Vec<String> = values.iter().map(|value| value_arg(*value)).collect();
    let mut full = vec!["set-prop", &id, property];
    full.extend(args.iter().map(String::as_str));
    run("xinput", &full).map(|_| ())
}

/// Aplica los ajustes y devuelve avisos no fatales.
pub fn apply(device: &Device, settings: &Settings) -> Result<Vec<String>, String> {
    let id = device
        .xinput_id
        .ok_or_else(|| "el dispositivo no tiene un ID de xinput".to_string())?;

    let props = Props::load(id)?;
    let mut warnings = Vec::new();

    // Sensibilidad: libinput es lo habitual. Si no existe, se intenta la
    // propiedad clásica de Xorg con un mapeo equivalente.
    if props.has("libinput Accel Speed") {
        set_prop(id, "libinput Accel Speed", &[settings.sensitivity])
            .map_err(|error| format!("no se pudo cambiar la sensibilidad: {error}"))?;
    } else if props.has("Device Accel Constant Deceleration") {
        let deceleration = 1.0 / (1.0 + settings.sensitivity.clamp(-0.9, 1.0));
        set_prop(id, "Device Accel Constant Deceleration", &[deceleration])
            .map_err(|error| format!("no se pudo cambiar la sensibilidad: {error}"))?;
        warnings.push(
            "usando la aceleración clásica de Xorg (el driver no expone libinput)".to_string(),
        );
    } else {
        return Err("este dispositivo no expone una propiedad de sensibilidad".to_string());
    }

    if props.has("libinput Accel Profile Enabled") {
        let values = match settings.accel_profile {
            AccelProfile::Adaptive => [1.0, 0.0],
            AccelProfile::Flat => [0.0, 1.0],
        };
        if let Err(error) = set_prop(id, "libinput Accel Profile Enabled", &values) {
            warnings.push(format!("perfil de aceleración: {error}"));
        }
    }

    if props.has("libinput Natural Scrolling Enabled") {
        if let Err(error) = set_prop(
            id,
            "libinput Natural Scrolling Enabled",
            &[bool_value(settings.natural_scroll)],
        ) {
            warnings.push(format!("desplazamiento natural: {error}"));
        }
    }

    if props.has("libinput Disable While Typing Enabled") {
        if let Err(error) = set_prop(
            id,
            "libinput Disable While Typing Enabled",
            &[bool_value(settings.disable_while_typing)],
        ) {
            warnings.push(format!("desactivar mientras se escribe: {error}"));
        }
    }

    if props.has("libinput Tapping Enabled") {
        if let Err(error) = set_prop(
            id,
            "libinput Tapping Enabled",
            &[bool_value(settings.tap_to_click)],
        ) {
            warnings.push(format!("toque para hacer clic: {error}"));
        }
    }

    if props.has("libinput Tapping Drag Enabled") {
        if let Err(error) = set_prop(
            id,
            "libinput Tapping Drag Enabled",
            &[bool_value(settings.tap_and_drag)],
        ) {
            warnings.push(format!("tocar y arrastrar: {error}"));
        }
    }

    if props.has("libinput Tapping Drag Lock Enabled") {
        if let Err(error) = set_prop(
            id,
            "libinput Tapping Drag Lock Enabled",
            &[bool_value(settings.drag_lock)],
        ) {
            warnings.push(format!("bloqueo de arrastre: {error}"));
        }
    }

    if props.has("libinput Scroll Method Enabled") {
        if let Err(error) = set_prop(
            id,
            "libinput Scroll Method Enabled",
            &settings.scroll_method.libinput_flags(),
        ) {
            warnings.push(format!("método de desplazamiento: {error}"));
        }
    }

    if settings.scroll_method == ScrollMethod::Button
        && props.has("libinput Button Scrolling Button")
    {
        if let Err(error) = set_prop(
            id,
            "libinput Button Scrolling Button",
            &[settings.scroll_button as f32],
        ) {
            warnings.push(format!("botón de desplazamiento: {error}"));
        }
    }

    Ok(warnings)
}

fn bool_value(value: bool) -> f32 {
    if value { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xinput_list() {
        let output = "\
⎡ Virtual core pointer                    \tid=2\t[master pointer  (3)]
⎜   ↳ Virtual core XTEST pointer              \tid=4\t[slave  pointer  (2)]
⎜   ↳ Logitech G305                           \tid=10\t[slave  pointer  (2)]
⎜   ↳ ELAN1203:00 04F3:3140 Touchpad          \tid=12\t[slave  pointer  (2)]
⎣ Virtual core keyboard                  \tid=3\t[master keyboard (2)]
    ↳ AT Translated Set 2 keyboard            \tid=6\t[slave  keyboard (3)]
";
        let devices = parse_xinput_list(output);
        assert_eq!(devices.len(), 3);
        assert_eq!(devices[1], (10, "Logitech G305".to_string()));
        assert_eq!(
            devices[2],
            (12, "ELAN1203:00 04F3:3140 Touchpad".to_string())
        );
    }

    #[test]
    fn parses_properties() {
        let props = Props {
            text: "\
\tlibinput Accel Speed (334):\t0.123456
\tlibinput Accel Profile Enabled (336):\t0, 1
\tlibinput Tapping Enabled (335):\t1
\tlibinput Tapping Drag Lock Enabled (340):\t0
"
            .to_string(),
        };
        assert_eq!(props.float("libinput Accel Speed"), Some(0.123456));
        assert_eq!(
            props.values("libinput Accel Profile Enabled"),
            Some(vec![0.0, 1.0])
        );
        assert_eq!(props.boolean("libinput Tapping Enabled"), Some(true));
        assert_eq!(
            props.boolean("libinput Tapping Drag Lock Enabled"),
            Some(false)
        );
        assert!(!props.has("libinput Natural Scrolling Enabled"));
    }
}

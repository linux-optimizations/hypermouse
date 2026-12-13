use crate::model::{Device, DeviceKind};
use crate::util::{normalize_name, run_timeout};

/// Un dispositivo tal y como aparece en `/proc/bus/input/devices`.
#[derive(Clone, Debug, Default)]
pub struct ProcDevice {
    pub name: String,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
    pub phys: String,
    pub sysfs: String,
    pub handlers: String,
    pub prop: u64,
    pub rel: u64,
    pub abs: u64,
}

impl ProcDevice {
    pub fn event_node(&self) -> Option<String> {
        self.handlers
            .split_whitespace()
            .find(|handler| handler.starts_with("event"))
            .map(|handler| format!("/dev/input/{handler}"))
    }

    /// Clasifica el dispositivo usando su nombre y sus capacidades.
    pub fn kind(&self) -> Option<DeviceKind> {
        if let Some(kind) = kind_from_name(&self.name) {
            return Some(kind);
        }

        // ABS_X + ABS_Y sin INPUT_PROP_DIRECT y con slots multitáctiles.
        const ABS_X: u64 = 1 << 0x00;
        const ABS_Y: u64 = 1 << 0x01;
        const ABS_MT_SLOT: u64 = 1 << 0x2f;
        const INPUT_PROP_DIRECT: u64 = 1 << 1;

        let has_abs_xy = self.abs & (ABS_X | ABS_Y) == (ABS_X | ABS_Y);
        let has_mt = self.abs & ABS_MT_SLOT != 0;
        let is_direct = self.prop & INPUT_PROP_DIRECT != 0;

        if has_abs_xy && has_mt && !is_direct {
            return Some(DeviceKind::Touchpad);
        }

        let rel_x = 1 << 0x00;
        let rel_y = 1 << 0x01;
        let has_rel_xy = self.rel & (rel_x | rel_y) == (rel_x | rel_y);
        let has_mouse_handler = self
            .handlers
            .split_whitespace()
            .any(|handler| handler.starts_with("mouse"));

        if has_rel_xy || has_mouse_handler {
            return Some(DeviceKind::Mouse);
        }

        None
    }
}

/// Clasificación por nombre. Devuelve `None` si el nombre no da pistas.
pub fn kind_from_name(name: &str) -> Option<DeviceKind> {
    let name = name.to_lowercase();

    const IGNORED: &[&str] = &[
        "touchscreen",
        "touch screen",
        "pen",
        "stylus",
        "wacom",
        "tablet",
        "gamepad",
        "joystick",
        "controller",
        "xbox",
        "dualsense",
        "dualshock",
        "nintendo",
        "8bitdo",
        "power button",
        "sleep button",
        "lid switch",
        "video bus",
        "pc speaker",
        "keyboard",
        "consumer control",
        "wireless radio",
        "hda ",
        "hdmi",
        "acpi",
        "camera",
    ];
    if IGNORED.iter().any(|word| name.contains(word)) {
        return None;
    }

    const TOUCHPADS: &[&str] = &[
        "touchpad",
        "touch pad",
        "trackpad",
        "clickpad",
        "synaptics",
        "elan",
        "alps",
        "glidepoint",
        "precision touchpad",
        "focaltech",
        "goodix",
        "cypress",
    ];
    if TOUCHPADS.iter().any(|word| name.contains(word)) {
        return Some(DeviceKind::Touchpad);
    }

    if name.contains("mouse") {
        return Some(DeviceKind::Mouse);
    }

    None
}

/// Lee y parsea `/proc/bus/input/devices`.
pub fn read_proc_devices() -> Vec<ProcDevice> {
    std::fs::read_to_string("/proc/bus/input/devices")
        .map(|text| parse_proc_devices(&text))
        .unwrap_or_default()
}

pub fn parse_proc_devices(text: &str) -> Vec<ProcDevice> {
    let mut devices = Vec::new();
    let mut current = ProcDevice::default();

    for line in text.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            if !current.name.is_empty() {
                devices.push(std::mem::take(&mut current));
            } else {
                current = ProcDevice::default();
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix("N: Name=") {
            current.name = rest.trim().trim_matches('"').to_string();
        } else if let Some(rest) = line.strip_prefix("P: Phys=") {
            current.phys = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("S: Sysfs=") {
            current.sysfs = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("H: Handlers=") {
            current.handlers = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("I: ") {
            for field in rest.split_whitespace() {
                if let Some(value) = field.strip_prefix("Vendor=") {
                    current.vendor = u16::from_str_radix(value, 16).ok();
                } else if let Some(value) = field.strip_prefix("Product=") {
                    current.product = u16::from_str_radix(value, 16).ok();
                }
            }
        } else if let Some(rest) = line.strip_prefix("B: ") {
            if let Some(value) = rest.strip_prefix("PROP=") {
                current.prop = parse_hex(value);
            } else if let Some(value) = rest.strip_prefix("REL=") {
                current.rel = parse_hex(value);
            } else if let Some(value) = rest.strip_prefix("ABS=") {
                current.abs = parse_hex(value);
            }
        }
    }

    devices
}

fn parse_hex(value: &str) -> u64 {
    // Los bitmaps largos (por ejemplo KEY o ABS) se imprimen como dos palabras
    // separadas por un espacio; los bits 0..63 están en la última.
    value
        .split_whitespace()
        .last()
        .and_then(|word| u64::from_str_radix(word, 16).ok())
        .unwrap_or(0)
}

/// Busca los metadatos de `/proc` que corresponden a un nombre de otra fuente.
pub fn find_proc<'a>(name: &str, proc_devices: &'a [ProcDevice]) -> Option<&'a ProcDevice> {
    let wanted = normalize_name(name);
    if wanted.is_empty() {
        return None;
    }
    proc_devices
        .iter()
        .find(|device| normalize_name(&device.name) == wanted)
        .or_else(|| {
            proc_devices.iter().find(|device| {
                let other = normalize_name(&device.name);
                !other.is_empty()
                    && (other.contains(&wanted) || wanted.contains(&other))
                    && wanted.len().min(other.len()) >= 6
            })
        })
}

pub fn enrich_device(device: &mut Device, proc_devices: &[ProcDevice]) {
    if let Some(proc_device) = find_proc(&device.name, proc_devices) {
        device.vendor = proc_device.vendor;
        device.product = proc_device.product;
        device.event = proc_device.event_node();
    }
}

/// Lista de dispositivos obtenida solo de `/proc`, usada cuando no hay un
/// backend de configuración disponible.
pub fn generic_devices(proc_devices: &[ProcDevice], ratbag: &[RatbagDevice]) -> Vec<Device> {
    let mut devices: Vec<Device> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for proc_device in proc_devices {
        let Some(kind) = proc_device.kind() else {
            continue;
        };
        let normalized = normalize_name(&proc_device.name);
        if normalized.is_empty() || !seen.insert(normalized) {
            continue;
        }

        let mut device = Device::new(&proc_device.name, kind, "detección genérica");
        device.vendor = proc_device.vendor;
        device.product = proc_device.product;
        device.event = proc_device.event_node();
        attach_ratbag(&mut device, ratbag);
        devices.push(device);
    }

    drop_touchpad_mouse_shadows(devices)
}

/// Algunos touchpads exponen dos nodos de entrada: el touchpad real y un nodo
/// "Mouse" de compatibilidad. Este último no debe aparecer como un ratón aparte.
pub fn drop_touchpad_mouse_shadows(devices: Vec<Device>) -> Vec<Device> {
    let touchpad_bases: std::collections::HashSet<String> = devices
        .iter()
        .filter(|device| device.kind == DeviceKind::Touchpad)
        .map(|device| base_name(&device.name))
        .collect();

    if touchpad_bases.is_empty() {
        return devices;
    }

    devices
        .into_iter()
        .filter(|device| {
            device.kind != DeviceKind::Mouse || !touchpad_bases.contains(&base_name(&device.name))
        })
        .collect()
}

/// Nombre sin el sufijo de tipo, para emparejar nodos del mismo hardware.
fn base_name(name: &str) -> String {
    let normalized = normalize_name(name);
    for suffix in ["touchpad", "trackpad", "clickpad", "mouse"] {
        if let Some(stripped) = normalized.strip_suffix(suffix) {
            if !stripped.is_empty() {
                return stripped.to_string();
            }
        }
    }
    normalized
}

// ---------------------------------------------------------------------------
// libratbag / ratbagctl
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct RatbagDevice {
    /// ID que acepta ratbagctl. Puede ser aleatorio; se usa solo en esta sesión.
    pub id: String,
    /// Nombre completo del dispositivo, útil para mostrarlo y para hacer match.
    pub name: String,
    pub rates: Vec<u32>,
    pub current: Option<u32>,
}

pub fn read_ratbag_devices() -> Vec<RatbagDevice> {
    if !crate::util::command_exists("ratbagctl") {
        return Vec::new();
    }

    let Ok(output) = run_timeout(3, "ratbagctl", &["list"]) else {
        return Vec::new();
    };

    let entries = parse_ratbag_list(&output);
    let mut devices = Vec::with_capacity(entries.len());

    for (id, mut name) in entries.into_iter().take(8) {
        if name.is_empty() || name.starts_with('/') {
            if let Ok(full_name) = run_timeout(2, "ratbagctl", &[&id, "name", "get"]) {
                if !full_name.is_empty() {
                    name = full_name;
                }
            }
        }

        let mut rates = run_timeout(2, "ratbagctl", &[&id, "rate", "get-all"])
            .map(|output| parse_rates(&output))
            .unwrap_or_default();
        rates.sort_unstable();
        rates.dedup();

        let current = run_timeout(2, "ratbagctl", &[&id, "rate", "get"])
            .ok()
            .and_then(|output| parse_rate(&output));

        devices.push(RatbagDevice {
            id,
            name,
            rates,
            current,
        });
    }

    devices
}

pub fn parse_ratbag_list(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .filter_map(|line| {
            let (id, name) = line.split_once(':')?;
            let id = id.trim();
            if id.is_empty() {
                return None;
            }
            Some((id.to_string(), name.trim().to_string()))
        })
        .collect()
}

fn parse_rates(output: &str) -> Vec<u32> {
    output
        .split_whitespace()
        .filter_map(|token| token.parse::<u32>().ok())
        .filter(|rate| (1..=16_000).contains(rate))
        .collect()
}

fn parse_rate(output: &str) -> Option<u32> {
    parse_rates(output).into_iter().next()
}

/// Busca la entrada de libratbag que corresponde a un dispositivo detectado.
pub fn match_ratbag<'a>(name: &str, ratbag: &'a [RatbagDevice]) -> Option<&'a RatbagDevice> {
    let wanted = normalize_name(name);
    if wanted.is_empty() {
        return None;
    }

    ratbag
        .iter()
        .find(|device| normalize_name(&device.name) == wanted)
        .or_else(|| {
            ratbag.iter().find(|device| {
                let other = normalize_name(&device.name);
                !other.is_empty()
                    && (other.contains(&wanted) || wanted.contains(&other))
                    && wanted.len().min(other.len()) >= 6
            })
        })
}

pub fn attach_ratbag(device: &mut Device, ratbag: &[RatbagDevice]) {
    if let Some(entry) = match_ratbag(&device.name, ratbag) {
        device.ratbag_name = Some(entry.id.clone());
        device.polling_rates = entry.rates.clone();
        device.polling_current = entry.current;
    }
}

/// Cambia el polling rate con ratbagctl. Requiere libratbag + ratbagd.
pub fn set_polling(device: &Device, rate: u32) -> Result<(), String> {
    let Some(name) = device.ratbag_name.as_deref() else {
        return Err("polling rate no disponible: instala libratbag y activa ratbagd".to_string());
    };

    if !device.polling_rates.is_empty() && !device.polling_rates.contains(&rate) {
        return Err(format!(
            "el dispositivo no admite {rate} Hz (opciones: {})",
            device
                .polling_rates
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    let rate = rate.to_string();
    run_timeout(5, "ratbagctl", &[name, "rate", "set", &rate])
        .map(|_| ())
        .map_err(|error| format!("ratbagctl no pudo fijar {rate} Hz: {error}"))
}

/// Valores por defecto de polling cuando libratbag no informa de las opciones.
pub fn default_polling_rates() -> Vec<u32> {
    vec![125, 250, 500, 1000, 2000, 4000, 8000]
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROC_SAMPLE: &str = r#"
I: Bus=0003 Vendor=046d Product=c53f Version=0110
N: Name="Logitech G305"
P: Phys=usb-0000:00:15.0-2/input2:1
S: Sysfs=/devices/pci0000:00/0000:00:15.0/usb1/1-2/1-2:1.2/0003:046D:C53F.0003/input/input23
U: Uniq=
H: Handlers=event11 mouse2 
B: PROP=0
B: EV=17
B: REL=1943

I: Bus=0018 Vendor=04f3 Product=3140 Version=0100
N: Name="ELAN1203:00 04F3:3140 Touchpad"
P: Phys=i2c-ELAN1203:00
S: Sysfs=/devices/pci0000:00/0000:00:15.0/i2c_designware.0/i2c-0/i2c-ELAN1203:00/0018:04F3:3140.0001/input/input12
U: Uniq=
H: Handlers=event8 mouse1 
B: PROP=5
B: EV=1b
B: REL=100
B: ABS=2608000 1000003

I: Bus=0011 Vendor=0001 Product=0001 Version=ab41
N: Name="AT Translated Set 2 keyboard"
P: Phys=isa0060/serio0/input0
S: Sysfs=/devices/platform/i8042/serio0/input/input3
U: Uniq=
H: Handlers=sysrq kbd leds event3 
B: PROP=0
B: EV=120013
B: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe

I: Bus=0003 Vendor=0bda Product=58b0 Version=0100
N: Name="USB Camera"
P: Phys=usb-0000:00:14.0-1/input0
S: Sysfs=/devices/pci0000:00/0000:00:14.0/usb2/2-1/2-1:1.0/input/input99
H: Handlers=event20 video4linux video4linux2 
B: PROP=0
B: EV=3
"#;

    #[test]
    fn parses_proc_devices() {
        let devices = parse_proc_devices(PROC_SAMPLE);
        assert_eq!(devices.len(), 4);
        assert_eq!(devices[0].name, "Logitech G305");
        assert_eq!(devices[0].vendor, Some(0x046d));
        assert_eq!(devices[0].product, Some(0xc53f));
        assert_eq!(
            devices[0].event_node().as_deref(),
            Some("/dev/input/event11")
        );
        assert_eq!(devices[1].vendor, Some(0x04f3));
    }

    #[test]
    fn classifies_devices() {
        let devices = parse_proc_devices(PROC_SAMPLE);
        assert_eq!(devices[0].kind(), Some(DeviceKind::Mouse));
        assert_eq!(devices[1].kind(), Some(DeviceKind::Touchpad));
        assert_eq!(devices[2].kind(), None);
        assert_eq!(devices[3].kind(), None);
    }

    #[test]
    fn generic_list_ignores_keyboards_and_cameras() {
        let devices = generic_devices(&parse_proc_devices(PROC_SAMPLE), &[]);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "Logitech G305");
        assert_eq!(devices[1].kind, DeviceKind::Touchpad);
    }

    #[test]
    fn finds_proc_metadata_by_normalized_name() {
        let devices = parse_proc_devices(PROC_SAMPLE);
        let meta = find_proc("elan1203:00-04f3:3140-touchpad", &devices).unwrap();
        assert_eq!(meta.vendor, Some(0x04f3));
        assert_eq!(meta.kind(), Some(DeviceKind::Touchpad));
    }

    #[test]
    fn parses_ratbag_output() {
        let entries = parse_ratbag_list(
            "hooting-chinchilla: Logitech G203 Prodigy Gaming Mouse\n\
             sobbing-zokor:  Logitech G500s Laser Gaming Mouse\n\n",
        );
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, "hooting-chinchilla");
        assert_eq!(entries[0].1, "Logitech G203 Prodigy Gaming Mouse");
        assert_eq!(entries[1].1, "Logitech G500s Laser Gaming Mouse");
    }

    #[test]
    fn parses_polling_rates() {
        assert_eq!(parse_rates("125 250 500 1000"), vec![125, 250, 500, 1000]);
        assert_eq!(parse_rate("1000"), Some(1000));
        assert_eq!(parse_rate("sin datos"), None);
    }

    #[test]
    fn hides_touchpad_mouse_companion_node() {
        let devices = vec![
            Device::new(
                "TPD1019:00 093A:0255 Touchpad",
                DeviceKind::Touchpad,
                "test",
            ),
            Device::new("TPD1019:00 093A:0255 Mouse", DeviceKind::Mouse, "test"),
            Device::new("Logitech G305", DeviceKind::Mouse, "test"),
        ];
        let devices = drop_touchpad_mouse_shadows(devices);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[1].name, "Logitech G305");
    }

    #[test]
    fn matches_ratbag_names() {
        let entries = vec![RatbagDevice {
            id: "abc".into(),
            name: "Logitech G305".into(),
            rates: vec![125, 1000],
            current: Some(1000),
        }];
        assert!(match_ratbag("logitech-g305", &entries).is_some());
        assert!(match_ratbag("Otro ratón", &entries).is_none());
    }
}

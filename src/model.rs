use serde::{Deserialize, Serialize};

/// Tipo de dispositivo que gestiona HyperMouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceKind {
    Mouse,
    Touchpad,
}

impl DeviceKind {
    pub const ALL: [DeviceKind; 2] = [DeviceKind::Mouse, DeviceKind::Touchpad];

    pub fn label(self) -> &'static str {
        match self {
            DeviceKind::Mouse => "Ratón",
            DeviceKind::Touchpad => "Touchpad",
        }
    }

    pub fn index(self) -> usize {
        match self {
            DeviceKind::Mouse => 0,
            DeviceKind::Touchpad => 1,
        }
    }
}

/// Perfil de aceleración de libinput.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccelProfile {
    /// La sensibilidad efectiva cambia con la velocidad del movimiento.
    Adaptive,
    /// La sensibilidad es constante; recomendado para jugar.
    Flat,
}

impl AccelProfile {
    pub const ALL: [AccelProfile; 2] = [AccelProfile::Adaptive, AccelProfile::Flat];

    pub fn label(self) -> &'static str {
        match self {
            AccelProfile::Adaptive => "Adaptativa",
            AccelProfile::Flat => "Plana (gaming)",
        }
    }

    pub fn hypr_value(self) -> &'static str {
        match self {
            AccelProfile::Adaptive => "adaptive",
            AccelProfile::Flat => "flat",
        }
    }
}

/// Método de desplazamiento de un touchpad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScrollMethod {
    Disabled,
    TwoFinger,
    Edge,
    Button,
}

impl ScrollMethod {
    pub const ALL: [ScrollMethod; 4] = [
        ScrollMethod::Disabled,
        ScrollMethod::TwoFinger,
        ScrollMethod::Edge,
        ScrollMethod::Button,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ScrollMethod::Disabled => "Deshabilitado",
            ScrollMethod::TwoFinger => "Dos dedos",
            ScrollMethod::Edge => "Borde",
            ScrollMethod::Button => "Botón",
        }
    }

    pub fn hypr_value(self) -> &'static str {
        match self {
            ScrollMethod::Disabled => "none",
            ScrollMethod::TwoFinger => "two_finger",
            ScrollMethod::Edge => "edge",
            ScrollMethod::Button => "on_button_down",
        }
    }

    /// Orden que espera la propiedad `libinput Scroll Method Enabled`:
    /// [two-finger, edge, button].
    pub fn libinput_flags(self) -> [f32; 3] {
        match self {
            ScrollMethod::Disabled => [0.0, 0.0, 0.0],
            ScrollMethod::TwoFinger => [1.0, 0.0, 0.0],
            ScrollMethod::Edge => [0.0, 1.0, 0.0],
            ScrollMethod::Button => [0.0, 0.0, 1.0],
        }
    }
}

/// Configuración de un dispositivo concreto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Rango libinput: -1.0 (lento) .. 1.0 (rápido).
    pub sensitivity: f32,
    pub accel_profile: AccelProfile,
    /// Frecuencia de reporte USB en Hz. `None` = no tocar.
    pub polling_rate: Option<u32>,
    pub natural_scroll: bool,
    pub disable_while_typing: bool,
    pub tap_to_click: bool,
    pub tap_and_drag: bool,
    pub drag_lock: bool,
    pub scroll_method: ScrollMethod,
    /// Botón usado para desplazarse cuando `scroll_method == Button`.
    pub scroll_button: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sensitivity: 0.0,
            accel_profile: AccelProfile::Adaptive,
            polling_rate: None,
            natural_scroll: false,
            disable_while_typing: true,
            tap_to_click: true,
            tap_and_drag: true,
            drag_lock: false,
            scroll_method: ScrollMethod::TwoFinger,
            scroll_button: 2,
        }
    }
}

impl Settings {
    /// Valores iniciales razonables según el tipo de dispositivo.
    pub fn defaults_for(kind: DeviceKind) -> Self {
        let mut settings = Self::default();
        match kind {
            DeviceKind::Mouse => {
                settings.tap_to_click = false;
                settings.tap_and_drag = false;
                settings.disable_while_typing = false;
                settings.scroll_method = ScrollMethod::Disabled;
                settings.accel_profile = AccelProfile::Flat;
            }
            DeviceKind::Touchpad => {
                settings.tap_to_click = true;
                settings.tap_and_drag = true;
                settings.disable_while_typing = true;
                settings.scroll_method = ScrollMethod::TwoFinger;
                settings.accel_profile = AccelProfile::Adaptive;
            }
        }
        settings
    }
}

/// Un dispositivo detectado, con los datos necesarios para aplicar ajustes.
#[derive(Clone, Debug)]
pub struct Device {
    /// Clave estable usada en config.toml (normalmente el nombre visible).
    pub key: String,
    pub name: String,
    pub kind: DeviceKind,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
    /// Nodo /dev/input/eventN, si se conoce.
    pub event: Option<String>,
    /// ID de xinput (solo backend X11).
    pub xinput_id: Option<u32>,
    /// Nombre tal y como lo conoce Hyprland (solo backend Hyprland).
    pub hypr_name: Option<String>,
    /// Nombre que acepta ratbagctl (libratbag), si el dispositivo es compatible.
    pub ratbag_name: Option<String>,
    pub polling_rates: Vec<u32>,
    pub polling_current: Option<u32>,
    /// Sensibilidad reportada por el compositor, cuando está disponible.
    pub sensitivity_hint: Option<f32>,
    /// Origen de la detección, para mostrarlo en la interfaz.
    pub source: &'static str,
}

impl Device {
    pub fn new(name: &str, kind: DeviceKind, source: &'static str) -> Self {
        Self {
            key: name.trim().to_string(),
            name: name.trim().to_string(),
            kind,
            vendor: None,
            product: None,
            event: None,
            xinput_id: None,
            hypr_name: None,
            ratbag_name: None,
            polling_rates: Vec::new(),
            polling_current: None,
            sensitivity_hint: None,
            source,
        }
    }

    pub fn detail(&self) -> String {
        let mut parts = vec![self.kind.label().to_string(), self.source.to_string()];
        if let (Some(vendor), Some(product)) = (self.vendor, self.product) {
            parts.push(format!("{vendor:04x}:{product:04x}"));
        }
        if let Some(event) = &self.event {
            parts.push(event.trim_start_matches("/dev/input/").to_string());
        }
        if self.ratbag_name.is_some() {
            parts.push("libratbag".to_string());
        }
        parts.join(" · ")
    }

    pub fn has_polling(&self) -> bool {
        self.ratbag_name.is_some()
    }

    /// El backend solo puede aplicar cambios si conoce el identificador del
    /// dispositivo (xinput o el nombre de Hyprland). La detección genérica de
    /// `/proc` sirve para listar, pero no para escribir ajustes.
    pub fn configurable(&self) -> bool {
        self.xinput_id.is_some() || self.hypr_name.is_some()
    }
}

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::Settings;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "config_version")]
    pub version: u32,
    /// Ajustes guardados por nombre de dispositivo.
    #[serde(default)]
    pub settings: BTreeMap<String, Settings>,
}

fn config_version() -> u32 {
    1
}

impl Config {
    pub fn load() -> (Self, Option<String>) {
        let path = config_file();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return (Self::fresh(), None);
        };

        match toml::from_str::<Config>(&text) {
            Ok(mut config) => {
                config.version = config_version();
                (config, None)
            }
            Err(error) => (
                Self::fresh(),
                Some(format!(
                    "No se pudo leer {}: {error}. Se usarán valores por defecto.",
                    path.display()
                )),
            ),
        }
    }

    fn fresh() -> Self {
        Self {
            version: config_version(),
            settings: BTreeMap::new(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_file();
        let dir = path
            .parent()
            .ok_or_else(|| "ruta de configuración no válida".to_string())?;
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("no se pudo crear {}: {error}", dir.display()))?;

        let text = toml::to_string_pretty(self)
            .map_err(|error| format!("no se pudo serializar la configuración: {error}"))?;

        // Escritura atómica: si algo falla, no se corrompe el config anterior.
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)
            .map_err(|error| format!("no se pudo escribir {}: {error}", tmp.display()))?;
        std::fs::rename(&tmp, &path)
            .map_err(|error| format!("no se pudo guardar {}: {error}", path.display()))?;
        Ok(())
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("hypermouse");
        }
    }

    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("hypermouse")
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.toml")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccelProfile, ScrollMethod};

    #[test]
    fn roundtrips_config() {
        let mut config = Config::fresh();
        config.settings.insert(
            "Logitech G305".to_string(),
            Settings {
                sensitivity: -0.35,
                accel_profile: AccelProfile::Flat,
                polling_rate: Some(1000),
                natural_scroll: true,
                scroll_method: ScrollMethod::TwoFinger,
                ..Settings::default()
            },
        );

        let text = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        let saved = parsed.settings.get("Logitech G305").unwrap();
        assert_eq!(saved.sensitivity, -0.35);
        assert_eq!(saved.accel_profile, AccelProfile::Flat);
        assert_eq!(saved.polling_rate, Some(1000));
        assert!(saved.natural_scroll);
    }

    #[test]
    fn saves_settings_without_optional_polling() {
        let mut config = Config::fresh();
        config
            .settings
            .insert("Touchpad".to_string(), Settings::default());

        let text = toml::to_string_pretty(&config).unwrap();
        assert!(!text.contains("polling_rate"));

        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.settings["Touchpad"].polling_rate, None);
    }

    #[test]
    fn old_config_with_missing_fields_uses_defaults() {
        let text = r#"
version = 1

[settings."Mouse viejo"]
sensitivity = 0.2
"#;
        let config: Config = toml::from_str(text).unwrap();
        let settings = config.settings.get("Mouse viejo").unwrap();
        assert_eq!(settings.sensitivity, 0.2);
        assert_eq!(settings.accel_profile, AccelProfile::Adaptive);
        assert!(settings.tap_to_click);
    }
}

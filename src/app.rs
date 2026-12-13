use std::collections::HashMap;

use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Stroke, Vec2};

use crate::config::Config;
use crate::devices::default_polling_rates;
use crate::model::{AccelProfile, Device, DeviceKind, ScrollMethod, Settings};
use crate::system::{self, BackendKind, SystemInfo};
use crate::theme;

#[derive(Clone, Debug, Default)]
enum Status {
    #[default]
    Idle,
    Ok(String),
    Warn(String),
    Err(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Action {
    #[default]
    None,
    Apply,
    Reset,
    Refresh,
    Close,
}

pub struct HyperMouseApp {
    system: SystemInfo,
    config: Config,
    tab: DeviceKind,
    selected: [Option<String>; 2],
    drafts: HashMap<String, Settings>,
    status: Status,
}

impl HyperMouseApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);

        let (config, config_warning) = Config::load();
        let system = system::detect();

        let mut app = Self {
            system,
            config,
            tab: DeviceKind::Mouse,
            selected: [None, None],
            drafts: HashMap::new(),
            status: Status::Idle,
        };
        app.sync_drafts();
        app.select_defaults();

        if let Some(warning) = config_warning {
            app.status = Status::Warn(warning);
        } else if !app.system.kind.supported() {
            if app.system.devices.iter().any(|device| device.has_polling()) {
                app.status = Status::Warn(
                    "Sesión no compatible: solo polling rate disponible (libratbag)".to_string(),
                );
            } else {
                app.status = Status::Warn(
                    app.system
                        .warnings
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "Sesión no compatible".to_string()),
                );
            }
        } else if let Some(warning) = app.system.warnings.first() {
            app.status = Status::Warn(warning.clone());
        } else if app.system.devices.is_empty() {
            app.status = Status::Warn("No se detectaron ratones ni touchpads".to_string());
        }

        app
    }

    fn sync_drafts(&mut self) {
        for device in &self.system.devices {
            if self.drafts.contains_key(&device.key) {
                continue;
            }
            let mut settings = self
                .config
                .settings
                .get(&device.key)
                .cloned()
                .unwrap_or_else(|| system::read_current(device, self.system.kind));
            // En modo solo polling, si el perfil guardado no tenía frecuencia,
            // mostramos la actual del ratón para poder aplicarla sin adivinar.
            if self.polling_only() && settings.polling_rate.is_none() {
                settings.polling_rate = device.polling_current;
            }
            self.drafts.insert(device.key.clone(), settings);
        }
    }

    fn select_defaults(&mut self) {
        for kind in DeviceKind::ALL {
            let index = kind.index();
            let still_there = self.selected[index].as_ref().is_some_and(|key| {
                self.system
                    .devices
                    .iter()
                    .any(|device| device.kind == kind && &device.key == key)
            });
            if !still_there {
                self.selected[index] = self
                    .system
                    .devices
                    .iter()
                    .find(|device| device.kind == kind)
                    .map(|device| device.key.clone());
            }
        }
    }

    fn selected_device(&self) -> Option<&Device> {
        let key = self.selected[self.tab.index()].as_ref()?;
        self.system
            .devices
            .iter()
            .find(|device| device.kind == self.tab && &device.key == key)
    }

    /// En sesiones no compatibles solo se puede tocar el polling rate.
    fn polling_only(&self) -> bool {
        !self.system.kind.supported()
    }

    fn can_apply_device(&self, device: &Device) -> bool {
        if self.system.kind.supported() {
            device.configurable()
        } else {
            device.has_polling()
                && self
                    .drafts
                    .get(&device.key)
                    .and_then(|settings| settings.polling_rate)
                    .is_some()
        }
    }

    fn refresh(&mut self) {
        self.system = system::detect();
        self.sync_drafts();
        self.select_defaults();

        if !self.system.kind.supported() {
            if self
                .system
                .devices
                .iter()
                .any(|device| device.has_polling())
            {
                self.status = Status::Warn(
                    "Sesión no compatible: solo polling rate disponible (libratbag)".to_string(),
                );
            } else {
                self.status = Status::Warn(
                    self.system
                        .warnings
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "Sesión no compatible".to_string()),
                );
            }
        } else if let Some(warning) = self.system.warnings.first() {
            self.status = Status::Warn(warning.clone());
        } else if self.system.devices.is_empty() {
            self.status = Status::Warn("No se detectaron dispositivos".to_string());
        } else {
            self.status = Status::Ok(format!(
                "{} dispositivo(s) detectado(s)",
                self.system.devices.len()
            ));
        }
    }

    fn reset_selected(&mut self) {
        let Some(device) = self.selected_device().cloned() else {
            self.status = Status::Err("No hay un dispositivo seleccionado".to_string());
            return;
        };
        let mut settings = Settings::defaults_for(device.kind);
        if self.polling_only() {
            settings.polling_rate = device.polling_current;
        }
        self.drafts.insert(device.key.clone(), settings);
        if self.polling_only() {
            self.status = Status::Warn(
                "Polling restablecido al valor actual del ratón. Pulsa Aplicar para confirmarlo."
                    .to_string(),
            );
        } else {
            self.status =
                Status::Warn("Valores restablecidos. Pulsa Aplicar para aplicarlos.".to_string());
        }
    }

    fn apply_selected(&mut self) {
        let Some(device) = self.selected_device().cloned() else {
            self.status = Status::Err("No hay un dispositivo seleccionado".to_string());
            return;
        };
        let supported = self.system.kind.supported();

        if supported {
            if !device.configurable() {
                self.status = Status::Err(
                    "Este dispositivo solo se detectó de forma genérica; no se puede configurar"
                        .to_string(),
                );
                return;
            }
        } else if !device.has_polling() {
            self.status = Status::Err(
                "En esta sesión solo se puede cambiar el polling rate de ratones compatibles \
                 con libratbag"
                    .to_string(),
            );
            return;
        }

        let Some(settings) = self.drafts.get(&device.key).cloned() else {
            self.status = Status::Err("No hay ajustes para este dispositivo".to_string());
            return;
        };

        if !supported && settings.polling_rate.is_none() {
            self.status = Status::Err(
                "Selecciona una frecuencia de polling para aplicar en esta sesión".to_string(),
            );
            return;
        }

        match system::apply(&device, &settings, self.system.kind) {
            Ok(warnings) => {
                // En modo solo polling se conserva el resto del perfil (si existía)
                // y únicamente se actualiza la frecuencia.
                let saved = if supported {
                    settings.clone()
                } else {
                    let mut current = self
                        .config
                        .settings
                        .get(&device.key)
                        .cloned()
                        .unwrap_or_else(|| Settings::defaults_for(device.kind));
                    current.polling_rate = settings.polling_rate;
                    current
                };
                self.config.settings.insert(device.key.clone(), saved);
                let save_error = self.config.save().err();

                if let Some(device) = self
                    .system
                    .devices
                    .iter_mut()
                    .find(|candidate| candidate.key == device.key)
                {
                    if let Some(rate) = settings.polling_rate {
                        device.polling_current = Some(rate);
                    }
                }

                let mut message = if supported {
                    format!("Aplicado a {}", device.name)
                } else {
                    format!(
                        "Polling aplicado a {} ({} Hz)",
                        device.name,
                        settings.polling_rate.unwrap_or_default()
                    )
                };
                let mut is_warning = false;

                if let Some(error) = save_error {
                    message.push_str(&format!(" · no se guardó el perfil: {error}"));
                    is_warning = true;
                }

                if !warnings.is_empty() {
                    message.push_str(" · ");
                    message.push_str(&warnings.join(" · "));
                    is_warning = true;
                }

                self.status = if is_warning {
                    Status::Warn(message)
                } else {
                    Status::Ok(message)
                };
            }
            Err(error) => {
                self.status = Status::Err(format!("No se pudo aplicar: {error}"));
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(10.0, 18.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 4.0, theme::ACCENT);
                    ui.label(
                        RichText::new("HyperMouse")
                            .size(25.0)
                            .strong()
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .color(theme::MUTED),
                    );
                });
                ui.label(theme::muted("Sensibilidad y polling rate · Linux"));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let polling_only = !self.system.kind.supported()
                    && self
                        .system
                        .devices
                        .iter()
                        .any(|device| device.has_polling());
                let (label, color) = if polling_only {
                    ("Solo polling", theme::OK)
                } else {
                    (self.system.kind.label(), self.system.kind.accent())
                };
                theme::badge(ui, label, color).on_hover_text(backend_tooltip(&self.system));
            });
        });

        ui.add_space(12.0);
        self.tabs(ui);
    }

    fn tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;

            for kind in DeviceKind::ALL {
                let selected = self.tab == kind;
                let count = self
                    .system
                    .devices
                    .iter()
                    .filter(|device| device.kind == kind)
                    .count();
                let label = if count == 0 {
                    kind.label().to_string()
                } else {
                    format!("{}  {}", kind.label(), count)
                };
                let rich = RichText::new(label).size(14.0).strong().color(if selected {
                    theme::ACCENT
                } else {
                    theme::MUTED
                });
                let response = ui.add(
                    egui::Button::new(rich)
                        .frame(false)
                        .min_size(Vec2::new(78.0, 28.0)),
                );
                if selected {
                    let y = response.rect.bottom() + 2.0;
                    ui.painter().line_segment(
                        [
                            egui::pos2(response.rect.left(), y),
                            egui::pos2(response.rect.right(), y),
                        ],
                        Stroke::new(2.0, theme::ACCENT),
                    );
                }
                if response.clicked() {
                    self.tab = kind;
                }
            }
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui, action: &mut Action) {
        let (text, color) = match &self.status {
            Status::Idle => (
                "Listo. Ajusta los valores y pulsa Aplicar.".to_string(),
                theme::MUTED,
            ),
            Status::Ok(message) => (message.clone(), theme::OK),
            Status::Warn(message) => (format!("Aviso: {message}"), theme::WARN),
            Status::Err(message) => (format!("Error: {message}"), theme::DANGER),
        };

        ui.horizontal(|ui| {
            let buttons_width = 350.0;
            let status_width = (ui.available_width() - buttons_width).max(120.0);

            ui.allocate_ui_with_layout(
                Vec2::new(status_width, 34.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&text).size(12.0).color(color)).truncate(),
                    )
                    .on_hover_text(&text);
                },
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let device = self.selected_device();
                let supported = device.is_some_and(|device| self.can_apply_device(device));
                let apply = ui.add_enabled(supported, theme::accent_button("Aplicar"));
                let apply = if supported {
                    apply.on_hover_text(if self.system.kind.supported() {
                        "Aplicar cambios (Ctrl+Enter)"
                    } else {
                        "Aplicar solo el polling rate (Ctrl+Enter)"
                    })
                } else if self.system.kind.supported() {
                    apply.on_disabled_hover_text(
                        "Este dispositivo solo se detectó de forma genérica; no hay un backend \
                         para aplicarle ajustes.",
                    )
                } else {
                    apply.on_disabled_hover_text(
                        "En esta sesión solo se puede aplicar el polling rate de ratones \
                         compatibles con libratbag. Elige una frecuencia.",
                    )
                };
                if apply.clicked() {
                    *action = Action::Apply;
                }
                if ui.add(theme::secondary_button("Cerrar")).clicked() {
                    *action = Action::Close;
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("Restablecer").color(theme::MUTED))
                            .frame(false),
                    )
                    .clicked()
                {
                    *action = Action::Reset;
                }
            });
        });
    }

    fn body(&mut self, ui: &mut egui::Ui, action: &mut Action) {
        if !self.system.kind.supported() {
            if self
                .system
                .devices
                .iter()
                .any(|device| device.has_polling())
            {
                theme::banner_frame(theme::OK).show(ui, |ui| {
                    ui.label(
                        RichText::new("Modo solo polling")
                            .strong()
                            .color(theme::OK),
                    );
                    ui.label(theme::muted(
                        "Esta sesión no permite cambiar sensibilidad, aceleración ni touchpad \
                         desde HyperMouse. El polling rate sí: elige la frecuencia y pulsa Aplicar.",
                    ));
                });
            } else {
                theme::banner_frame(theme::WARN).show(ui, |ui| {
                    ui.label(
                        RichText::new("Sesión no compatible")
                            .strong()
                            .color(theme::WARN),
                    );
                    if let Some(note) = self.system.kind.note() {
                        ui.label(theme::muted(note));
                    }
                    ui.label(theme::muted(
                        "Instala libratbag y activa ratbagd para cambiar el polling rate.",
                    ));
                });
            }
            ui.add_space(10.0);
        } else if self.system.kind == BackendKind::Hyprland {
            theme::banner_frame(theme::ACCENT).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Hyprland")
                            .size(11.5)
                            .strong()
                            .color(theme::ACCENT),
                    );
                    ui.label(theme::muted(
                        "aplica en caliente; usa `hypermouse --apply` al iniciar para conservarlo.",
                    ));
                });
            });
            ui.add_space(10.0);
        }

        let devices: Vec<Device> = self
            .system
            .devices
            .iter()
            .filter(|device| device.kind == self.tab)
            .cloned()
            .collect();

        if devices.is_empty() {
            self.empty_state(ui, action);
            return;
        }

        let index = self.tab.index();
        let selected_key = self.selected[index]
            .as_ref()
            .filter(|key| devices.iter().any(|device| &device.key == *key))
            .cloned()
            .unwrap_or_else(|| {
                let key = devices[0].key.clone();
                self.selected[index] = Some(key.clone());
                key
            });

        let device = devices
            .iter()
            .find(|device| device.key == selected_key)
            .cloned()
            .expect("el dispositivo seleccionado existe");

        let mut settings = self
            .drafts
            .get(&selected_key)
            .cloned()
            .unwrap_or_else(|| system::read_current(&device, self.system.kind));
        let original = settings.clone();
        let mut new_selection: Option<String> = None;
        let mut refresh = false;
        let pointer_enabled = self.system.kind.supported();

        theme::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());

            egui::Grid::new("device_form")
                .num_columns(2)
                .spacing([18.0, 13.0])
                .show(ui, |ui| {
                    ui.label("Dispositivo");
                    ui.horizontal(|ui| {
                        let combo = egui::ComboBox::from_id_salt(("device", self.tab.index()))
                            .width(390.0)
                            .selected_text(
                                RichText::new(shorten(&device.name, 42)).color(theme::TEXT),
                            )
                            .show_ui(ui, |ui| {
                                for candidate in &devices {
                                    let text = format!(
                                        "{}  ·  {}",
                                        candidate.name,
                                        candidate.kind.label()
                                    );
                                    let response =
                                        ui.selectable_label(candidate.key == selected_key, text);
                                    if response.clicked() {
                                        new_selection = Some(candidate.key.clone());
                                        ui.close();
                                    }
                                }
                            });
                        combo.response.on_hover_text(&device.name);

                        if ui
                            .add(theme::secondary_button("Actualizar"))
                            .on_hover_text("Volver a detectar (Ctrl+R)")
                            .clicked()
                        {
                            refresh = true;
                        }
                    });
                    ui.end_row();

                    if pointer_enabled {
                        ui.label("Sensibilidad");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().slider_width = 300.0;
                            ui.add(
                                egui::Slider::new(&mut settings.sensitivity, -1.0..=1.0)
                                    .step_by(0.01)
                                    .show_value(false),
                            );
                            ui.add(
                                egui::DragValue::new(&mut settings.sensitivity)
                                    .range(-1.0..=1.0)
                                    .speed(0.01)
                                    .fixed_decimals(2)
                                    .custom_formatter(|value, _| {
                                        format!("{value:.2}").replace('.', ",")
                                    })
                                    .custom_parser(|text| {
                                        text.trim().replace(',', ".").parse::<f64>().ok()
                                    }),
                            );
                        });
                        ui.end_row();

                        ui.label("Perfil");
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("accel_profile")
                                .width(190.0)
                                .selected_text(settings.accel_profile.label())
                                .show_ui(ui, |ui| {
                                    for profile in AccelProfile::ALL {
                                        ui.selectable_value(
                                            &mut settings.accel_profile,
                                            profile,
                                            profile.label(),
                                        );
                                    }
                                });
                            ui.label(theme::muted(match settings.accel_profile {
                                AccelProfile::Adaptive => "acelera según la velocidad",
                                AccelProfile::Flat => "sensibilidad constante",
                            }));
                        });
                        ui.end_row();
                    }

                    if self.tab == DeviceKind::Mouse {
                        ui.label("Polling rate");
                        ui.horizontal(|ui| {
                            polling_control(ui, &device, &mut settings);
                        });
                        ui.end_row();
                    }
                });

            ui.add_space(2.0);
            ui.label(theme::muted(device.detail()));
            if pointer_enabled {
                ui.label(theme::muted(
                    "-1,00 = más lento · 0,00 = neutro · +1,00 = más rápido",
                ));
            } else {
                ui.label(theme::muted(
                    "En esta sesión solo se aplica el polling rate. Para el resto, usa la \
                     configuración del escritorio.",
                ));
                if self.tab == DeviceKind::Mouse && device.has_polling() {
                    ui.label(theme::muted(
                        "El polling se aplica con libratbag; no depende del escritorio.",
                    ));
                }
            }

            if pointer_enabled {
                theme::divider(ui);
                theme::section_label(ui, "COMPORTAMIENTO");
                ui.add_space(5.0);

                if self.tab == DeviceKind::Mouse {
                    ui.checkbox(&mut settings.natural_scroll, "Desplazamiento natural")
                        .on_hover_text("Invierte la dirección de la rueda del ratón.");
                    if device.has_polling() {
                        ui.add_space(2.0);
                        ui.label(theme::muted(
                            "El polling se aplica al ratón con libratbag; no depende del escritorio.",
                        ));
                    }
                } else {
                    touchpad_options(ui, &mut settings);
                }
            }
        });

        if let Some(key) = new_selection {
            self.selected[index] = Some(key);
        }
        if refresh {
            *action = Action::Refresh;
            return;
        }
        if settings != original {
            self.drafts.insert(selected_key, settings);
        }
    }

    fn empty_state(&mut self, ui: &mut egui::Ui, action: &mut Action) {
        theme::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(format!(
                        "No se detectó ningún {}",
                        self.tab.label().to_lowercase()
                    ))
                    .size(16.0)
                    .strong(),
                );
                ui.add_space(4.0);
                ui.label(theme::muted(
                    "Conecta el dispositivo, revisa la sesión y vuelve a detectar.",
                ));
                ui.add_space(10.0);
                if ui
                    .add(theme::secondary_button("Volver a detectar"))
                    .clicked()
                {
                    *action = Action::Refresh;
                }
            });
            ui.add_space(18.0);
        });
    }
}

impl eframe::App for HyperMouseApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut action = Action::None;

        egui::Panel::top("hypermouse_header")
            .frame(theme::header_frame())
            .show_separator_line(false)
            .show(ui, |ui| self.header(ui));

        egui::Panel::bottom("hypermouse_footer")
            .frame(theme::footer_frame())
            .show_separator_line(false)
            .show(ui, |ui| self.footer(ui, &mut action));

        egui::CentralPanel::default_margins()
            .frame(
                Frame::new()
                    .fill(theme::BG)
                    .inner_margin(Margin::symmetric(20, 14)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.body(ui, &mut action);
                    });
            });

        if ctx.input(|input| {
            input.modifiers.command && !input.modifiers.shift && input.key_pressed(egui::Key::Enter)
        }) {
            action = Action::Apply;
        }
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::R)) {
            action = Action::Refresh;
        }

        match action {
            Action::None => {}
            Action::Apply => self.apply_selected(),
            Action::Reset => self.reset_selected(),
            Action::Refresh => self.refresh(),
            Action::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }
}

fn touchpad_options(ui: &mut egui::Ui, settings: &mut Settings) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        ui.checkbox(&mut settings.natural_scroll, "Desplazamiento natural");
        ui.checkbox(
            &mut settings.disable_while_typing,
            "Desactivar mientras se escribe",
        )
        .on_hover_text("Ignora toques accidentales mientras usas el teclado.");
    });

    ui.add_space(2.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        ui.checkbox(&mut settings.tap_to_click, "Toque para hacer clic");

        let tap_enabled = settings.tap_to_click;
        ui.add_enabled_ui(tap_enabled, |ui| {
            ui.checkbox(&mut settings.tap_and_drag, "Dar toque y arrastrar");
        });

        let drag_enabled = tap_enabled && settings.tap_and_drag;
        ui.add_enabled_ui(drag_enabled, |ui| {
            ui.checkbox(&mut settings.drag_lock, "Bloqueo de arrastre");
        });
    });

    ui.add_space(5.0);
    theme::section_label(ui, "DESPLAZAMIENTO");
    ui.add_space(2.0);

    ui.horizontal_wrapped(|ui| {
        for method in ScrollMethod::ALL {
            ui.radio_value(&mut settings.scroll_method, method, method.label());
        }
    });

    if settings.scroll_method == ScrollMethod::Button {
        ui.horizontal(|ui| {
            ui.label(theme::muted("Botón de desplazamiento:"));
            egui::ComboBox::from_id_salt("scroll_button")
                .width(150.0)
                .selected_text(scroll_button_label(settings.scroll_button))
                .show_ui(ui, |ui| {
                    for button in [2_u8, 3, 8, 9] {
                        ui.selectable_value(
                            &mut settings.scroll_button,
                            button,
                            scroll_button_label(button),
                        );
                    }
                });
        });
    }
}

fn scroll_button_label(button: u8) -> &'static str {
    match button {
        2 => "Central",
        3 => "Secundario",
        8 => "Lateral",
        9 => "Extra",
        _ => "Central",
    }
}

fn polling_control(ui: &mut egui::Ui, device: &Device, settings: &mut Settings) {
    if !device.has_polling() {
        let response = ui.add_enabled(
            false,
            egui::Button::new(RichText::new("No disponible").color(theme::MUTED))
                .min_size(Vec2::new(170.0, 30.0)),
        );
        response.on_disabled_hover_text(
            "Instala libratbag y activa ratbagd para cambiar la frecuencia de reporte.\n\n\
             Arch:   sudo pacman -S libratbag\n\
             Debian: sudo apt install libratbag-tools\n\
             Fedora: sudo dnf install libratbag-ratbagd\n\
             Luego:  sudo systemctl enable --now ratbagd",
        );
        ui.label(theme::muted("requiere libratbag"))
            .on_hover_text("El polling rate se cambia en el propio ratón a través de ratbagd.");
        return;
    }

    let mut rates = device.polling_rates.clone();
    if rates.is_empty() {
        rates = default_polling_rates();
    }
    if let Some(current) = settings.polling_rate {
        if !rates.contains(&current) {
            rates.push(current);
        }
    }
    rates.sort_unstable();
    rates.dedup();

    let selected_text = match settings.polling_rate {
        Some(rate) => format!("{rate} Hz"),
        None => "No cambiar".to_string(),
    };

    egui::ComboBox::from_id_salt("polling_rate")
        .width(170.0)
        .selected_text(selected_text)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut settings.polling_rate, None, "No cambiar");
            for rate in rates {
                ui.selectable_value(&mut settings.polling_rate, Some(rate), format!("{rate} Hz"));
            }
        });

    if let Some(current) = device.polling_current {
        ui.label(theme::muted(format!("actual: {current} Hz")));
    }
    ui.label(theme::muted("más Hz = menos latencia"))
        .on_hover_text(
            "Una frecuencia más alta reduce la latencia del cursor, pero aumenta el \
         consumo de CPU y USB. 1000 Hz es el valor típico para gaming.",
        );
}

fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut shortened: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}

fn backend_tooltip(system: &SystemInfo) -> String {
    let mut text = format!("Backend: {}", system.kind.label());
    if !system.kind.supported() && system.devices.iter().any(|device| device.has_polling()) {
        text.push_str(
            "\nModo solo polling: se aplica únicamente la frecuencia con libratbag; \
             sensibilidad y touchpad usan la configuración del escritorio.",
        );
    }
    if !system.warnings.is_empty() {
        text.push('\n');
        text.push_str(&system.warnings.join("\n"));
    }
    text
}

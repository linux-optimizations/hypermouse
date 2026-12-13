mod app;
mod config;
mod devices;
mod hyprland;
mod model;
mod system;
mod theme;
mod util;
mod x11;

use app::HyperMouseApp;
use config::Config;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return Ok(());
    }

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("hypermouse {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    if args.iter().any(|arg| arg == "--list") {
        std::process::exit(list_devices());
    }

    if args.iter().any(|arg| arg == "--apply") {
        std::process::exit(apply_saved());
    }

    if let Some(unknown) = args.iter().find(|arg| arg.starts_with('-')) {
        eprintln!("hypermouse: opción desconocida `{unknown}`\n");
        print_help();
        std::process::exit(2);
    }

    run_gui()
}

fn run_gui() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([820.0, 680.0])
            .with_min_inner_size([700.0, 580.0])
            .with_title("HyperMouse")
            .with_app_id("hypermouse")
            .with_icon(theme::app_icon()),
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };

    let result = eframe::run_native(
        "HyperMouse",
        options,
        Box::new(|cc| Ok(Box::new(HyperMouseApp::new(cc)))),
    );

    if let Err(error) = result {
        eprintln!("HyperMouse no pudo abrir la ventana: {error}");
        eprintln!(
            "Si no hay una sesión gráfica activa, puedes aplicar tus perfiles con \
             `hypermouse --apply`."
        );
        std::process::exit(1);
    }

    Ok(())
}

fn print_help() {
    println!(
        "HyperMouse {} — gestor ligero de sensibilidad y polling rate\n\
         \n\
         USO:\n\
         \x20 hypermouse             Abre la interfaz gráfica\n\
         \x20 hypermouse --apply     Aplica los perfiles guardados (autostart)\n\
         \x20 hypermouse --list      Lista los dispositivos detectados\n\
         \x20 hypermouse --version   Muestra la versión\n\
         \x20 hypermouse --help      Muestra esta ayuda\n\
         \n\
         Backends: X11 (xinput), Hyprland (hyprctl).\n\
         En otras sesiones Wayland (KDE, GNOME…): solo polling con libratbag.\n\
         Polling rate: libratbag (ratbagctl/ratbagd).\n\
         Configuración: ~/.config/hypermouse/config.toml",
        env!("CARGO_PKG_VERSION")
    );
}

fn list_devices() -> i32 {
    let system = system::detect();
    let (config, config_warning) = Config::load();

    if let Some(warning) = config_warning {
        eprintln!("hypermouse: {warning}");
    }

    println!("Backend: {}", system.kind.label());
    if !system.kind.supported() && system.devices.iter().any(|device| device.has_polling()) {
        println!("  modo: solo polling rate (libratbag)");
    }
    for warning in &system.warnings {
        println!("  aviso: {warning}");
    }

    if system.devices.is_empty() {
        println!("No se detectaron ratones ni touchpads.");
        return 0;
    }

    for device in &system.devices {
        let saved = if config.settings.contains_key(&device.key) {
            " · perfil guardado"
        } else {
            ""
        };
        let polling = match (device.polling_current, device.polling_rates.len()) {
            (Some(current), _) => format!(" · polling {current} Hz"),
            (None, 0) => String::new(),
            (None, _) => " · polling disponible".to_string(),
        };
        println!("- {}: {}{}{}", device.name, device.detail(), polling, saved);
    }

    0
}

fn apply_saved() -> i32 {
    let system = system::detect();
    let (config, config_warning) = Config::load();

    if let Some(warning) = config_warning {
        eprintln!("hypermouse: {warning}");
    }

    let polling_only = !system.kind.supported();
    if polling_only {
        if !system.devices.iter().any(|device| device.has_polling()) {
            for warning in &system.warnings {
                eprintln!("hypermouse: {warning}");
            }
            eprintln!(
                "hypermouse: esta sesión no permite ajustes de puntero y no hay ratones \
                 compatibles con libratbag."
            );
            eprintln!(
                "hypermouse: instala libratbag y activa ratbagd para cambiar el polling rate."
            );
            return 1;
        }
        eprintln!(
            "hypermouse: sesión no compatible; se aplicará solo el polling rate con libratbag."
        );
    }

    if config.settings.is_empty() {
        eprintln!("hypermouse: no hay perfiles guardados; abre la interfaz y pulsa Aplicar.");
        return 0;
    }

    let mut applied = 0usize;
    let mut failed = 0usize;

    for device in &system.devices {
        let Some(settings) = config.settings.get(&device.key) else {
            continue;
        };

        if polling_only {
            if !device.has_polling() {
                continue;
            }
            if settings.polling_rate.is_none() {
                eprintln!("{}: sin polling guardado; se omite", device.name);
                continue;
            }
        }

        match system::apply(device, settings, system.kind) {
            Ok(warnings) => {
                applied += 1;
                if polling_only {
                    println!(
                        "{}: polling {} Hz aplicado",
                        device.name,
                        settings.polling_rate.unwrap_or_default()
                    );
                } else {
                    println!("{}: aplicado", device.name);
                }
                for warning in warnings {
                    eprintln!("  aviso: {warning}");
                }
            }
            Err(error) => {
                failed += 1;
                eprintln!("{}: {error}", device.name);
            }
        }
    }

    if applied == 0 {
        if polling_only {
            eprintln!(
                "hypermouse: no se encontró ningún ratón conectado con polling guardado y \
                 soporte de libratbag."
            );
        } else {
            eprintln!(
                "hypermouse: no se encontró ningún dispositivo conectado con perfil guardado."
            );
        }
    }

    if failed > 0 { 1 } else { 0 }
}

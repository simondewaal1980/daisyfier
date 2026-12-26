mod backend;
mod config;
mod worker;

use std::process::ExitCode;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use daisyfier_core::check_tools;

fn print_help() {
    println!(
        "Daisyfier {} — audioboeken omzetten naar DAISY 2.02 (audioNcc)\n\n\
         Gebruik: daisyfier [--version] [--help] [--check]\n\n\
         Zonder opties opent de grafische interface. De CLI-versie heet daisyfier-cli.\n\
         \n\
         Opties:\n\
           -h, --help      Toon deze hulp\n\
           -V, --version   Toon de versie\n\
           --check         Controleer ffmpeg, ffprobe en libmp3lame en sluit af\n",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(first) = args.first() {
        match first.as_str() {
            "-h" | "--help" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("Daisyfier {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--check" => {
                let status = check_tools(&daisyfier_core::Tools::default());
                println!("{}", status.details);
                return if status.is_ok() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(2)
                };
            }
            other => {
                eprintln!("Onbekende optie: {other}\n");
                print_help();
                return ExitCode::from(2);
            }
        }
    }

    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("Daisyfier"));
        app.as_mut()
            .set_application_display_name(&QString::from("Daisyfier"));
        app.as_mut()
            .set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
        app.as_mut()
            .set_organization_name(&QString::from("Daisyfier"));
        // Zorg dat de desktop-entry (en het Wayland-app-id) overeenkomt met de
        // bestandsnaam die de .deb, AppImage en Flatpak installeren.
        QGuiApplication::set_desktop_file_name(&QString::from("org.daisyfier.Daisyfier"));
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/org/daisyfier/qml/Main.qml"));
    }
    let code = match app.as_mut() {
        Some(app) => app.exec(),
        None => 1,
    };
    if code == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from((code & 0xff) as u8)
    }
}

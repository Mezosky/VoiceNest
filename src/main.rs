#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod audio;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([920.0, 600.0]).with_min_inner_size([640.0, 460.0])
            .with_icon(ui::icon())
            // La barra de título la dibuja la propia aplicación.
            .with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("VoiceNest", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}

#[cfg(not(windows))]
fn main() { eprintln!("VoiceNest requiere Windows 10/11 x64. Puedes probar el transporte con cargo test."); }

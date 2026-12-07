//! Busca una versión nueva al abrir y, si la persona lo pide, la descarga e instala.
//! Usa el `curl.exe` que trae Windows, para no sumar una biblioteca de red a la app.
use eframe::egui::Context;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use voicenest::update;

#[derive(Clone, PartialEq)]
pub enum State { None, Ready(String), Downloading(String), Failed(String) }

#[derive(Clone)]
pub struct Updater { state: Arc<Mutex<State>>, ctx: Context }

fn curl() -> Command {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let mut command = Command::new(root.join("System32").join("curl.exe"));
    command.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // sin ventana de consola
    command
}

impl Updater {
    /// Pregunta a GitHub en segundo plano. Sin internet no pasa nada: la app sigue igual.
    pub fn start(ctx: &Context) -> Self {
        let me = Self { state: Arc::new(Mutex::new(State::None)), ctx: ctx.clone() };
        let this = me.clone();
        std::thread::spawn(move || {
            let Ok(out) = curl().args(["-s", "-m", "10", "-o", "NUL", "-w", "%{redirect_url}", update::LATEST]).output() else { return };
            if let Some(tag) = update::newer(update::version(), &String::from_utf8_lossy(&out.stdout)) { this.set(State::Ready(tag)); }
        });
        me
    }

    pub fn state(&self) -> State { self.state.lock().map(|state| state.clone()).unwrap_or(State::None) }

    fn set(&self, state: State) {
        if let Ok(mut current) = self.state.lock() { *current = state; }
        self.ctx.request_repaint();
    }

    /// Descarga el instalador de `tag`, lo lanza en silencio y cierra la app para que pueda reemplazarla.
    /// El instalador vuelve a abrir VoiceNest al terminar.
    pub fn install(&self, tag: String) {
        self.set(State::Downloading(tag.clone()));
        let this = self.clone();
        std::thread::spawn(move || {
            let file = std::env::temp_dir().join(format!("VoiceNest-Setup-{tag}.exe"));
            let fetched = curl().args(["-fsSL", "-m", "600", "-o"]).arg(&file).arg(update::installer(&tag)).status();
            let launched = matches!(fetched, Ok(status) if status.success())
                && Command::new(&file).args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/relanzar=1"]).spawn().is_ok();
            if launched { std::process::exit(0); }
            let _ = std::fs::remove_file(&file);
            this.set(State::Failed(tag));
        });
    }
}

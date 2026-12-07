//! Bandeja del sistema: al minimizar, la ventana se retira a los iconos de la bandeja y la voz sigue.
//! Todo va por Win32 y no depende del repintado, que Windows detiene para una ventana oculta.
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FlashWindowEx, GetForegroundWindow, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow,
    ShowWindowAsync, FLASHWINFO, FLASHW_TIMERNOFG, FLASHW_TRAY, SW_HIDE, SW_RESTORE, SW_SHOWMINNOACTIVE, WM_CLOSE,
};

static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub struct Tray { _icon: TrayIcon }

fn show(command: i32) -> Option<isize> {
    let hwnd = WINDOW.load(Relaxed);
    if hwnd == 0 { return None; }
    unsafe { ShowWindowAsync(hwnd as _, command); }
    Some(hwnd)
}

fn restore(ctx: &egui::Context) {
    if let Some(hwnd) = show(SW_RESTORE) { unsafe { SetForegroundWindow(hwnd as _); } }
    ctx.request_repaint();
}

/// Avisa de un mensaje nuevo desde cualquier hilo: si VoiceNest no está delante, vuelve a la
/// barra de tareas (minimizado, sin robar el foco) y su botón parpadea hasta que se abre.
pub fn alert() {
    let hwnd = WINDOW.load(Relaxed);
    if hwnd == 0 || unsafe { GetForegroundWindow() } as isize == hwnd { return; }
    if unsafe { IsWindowVisible(hwnd as _) } == 0 { show(SW_SHOWMINNOACTIVE); }
    let info = FLASHWINFO {
        cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd: hwnd as _,
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0,
    };
    unsafe { FlashWindowEx(&info); }
}

impl Tray {
    /// Devuelve `None` si Windows no deja crear el icono; la aplicación funciona igual sin él.
    pub fn new(cc: &eframe::CreationContext<'_>, rgba: Vec<u8>) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = cc.window_handle().ok()?.as_raw() else { return None };
        let (open, quit) = (MenuItem::new("Abrir VoiceNest", true, None), MenuItem::new("Salir", true, None));
        let menu = Menu::new();
        menu.append_items(&[&open, &quit]).ok()?;
        let icon = TrayIconBuilder::new().with_tooltip("VoiceNest").with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_icon(tray_icon::Icon::from_rgba(rgba, 64, 64).ok()?).build().ok()?;
        WINDOW.store(handle.hwnd.get(), Relaxed);

        let ctx = cc.egui_ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event { restore(&ctx); }
        }));
        let (ctx, quit) = (cc.egui_ctx.clone(), quit.id().clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            restore(&ctx);
            if event.id == quit { unsafe { PostMessageW(WINDOW.load(Relaxed) as _, WM_CLOSE, 0, 0); } }
        })));
        // Al pasar a minimizada, la ventana deja la barra de tareas. Un aviso la devuelve
        // minimizada, y ese estado ya no cuenta como un nuevo paso a minimizada.
        std::thread::Builder::new().name("voicenest-tray".into()).spawn(|| {
            let mut minimized = false;
            loop {
                std::thread::sleep(Duration::from_millis(250));
                let now = unsafe { IsIconic(WINDOW.load(Relaxed) as _) } != 0;
                if now && !minimized { show(SW_HIDE); }
                minimized = now;
            }
        }).ok()?;
        Some(Self { _icon: icon })
    }
}

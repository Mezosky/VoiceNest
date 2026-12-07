//! Aviso emergente: una tarjeta pequeña en la esquina de la pantalla, por encima de las demás
//! ventanas, cuando llega un mensaje y VoiceNest no está delante. Tiene su propia ventana Win32
//! y su propio hilo, así que aparece aunque la ventana principal esté minimizada o en la bandeja.
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, CLEARTYPE_QUALITY, DEFAULT_CHARSET,
    DT_EDITCONTROL, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, KillTimer, LoadCursorW,
    PostMessageW, RegisterClassW, SetTimer, SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage,
    HWND_TOPMOST, IDC_HAND, MA_NOACTIVATE, MSG, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_APP,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

/// Milisegundos que la tarjeta permanece en pantalla.
const STAY: u32 = 5000;
static CARD: AtomicIsize = AtomicIsize::new(0);
static MESSAGE: Mutex<(Vec<u16>, Vec<u16>)> = Mutex::new((Vec::new(), Vec::new()));

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain(Some(0)).collect() }
const fn rgb(r: u32, g: u32, b: u32) -> u32 { r | g << 8 | b << 16 }

/// Crea la ventana del aviso, oculta, en un hilo propio. Se llama una vez al abrir la aplicación.
pub fn start() {
    let _ = std::thread::Builder::new().name("voicenest-aviso".into()).spawn(|| unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide("VoiceNestAviso");
        let definition = WNDCLASSW {
            style: 0, lpfnWndProc: Some(handle), cbClsExtra: 0, cbWndExtra: 0, hInstance: instance,
            hIcon: null_mut(), hCursor: LoadCursorW(null_mut(), IDC_HAND), hbrBackground: null_mut(),
            lpszMenuName: null(), lpszClassName: class.as_ptr(),
        };
        if RegisterClassW(&definition) == 0 { return; }
        // Sin botón en la barra de tareas y sin robar el foco a lo que esté en primer plano.
        let window = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), class.as_ptr(),
            WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), instance, null());
        if window.is_null() { return; }
        CARD.store(window as isize, Relaxed);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    });
}

/// Muestra el aviso con quién escribe y qué dice. Se puede llamar desde cualquier hilo.
pub fn show(author: &str, text: &str) {
    *MESSAGE.lock().unwrap() = (wide(author), wide(text));
    let window = CARD.load(Relaxed);
    if window != 0 { unsafe { PostMessageW(window as HWND, WM_APP, 0, 0); } }
}

unsafe extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let dpi = match GetDpiForWindow(window) { 0 => 96, dpi => dpi as i32 };
    let px = |points: i32| points * dpi / 96;
    match message {
        WM_APP => {
            // Esquina inferior derecha del área de trabajo, encima de la barra de tareas.
            let (width, height) = (px(340), px(84));
            let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
            SetWindowRgn(window, CreateRoundRectRgn(0, 0, width + 1, height + 1, px(14), px(14)), 1);
            InvalidateRect(window, null(), 1);
            SetWindowPos(window, HWND_TOPMOST, area.right - width - px(18), area.bottom - height - px(18), width, height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW);
            SetTimer(window, 1, STAY, None);
            0
        }
        WM_TIMER => { KillTimer(window, 1); ShowWindow(window, SW_HIDE); 0 }
        // Un clic en la tarjeta abre VoiceNest.
        WM_LBUTTONUP => { KillTimer(window, 1); ShowWindow(window, SW_HIDE); super::tray::restore(); 0 }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_PAINT => {
            let mut paint: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(window, &mut paint);
            let mut all = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(window, &mut all);
            for (rect, color) in [(all, rgb(31, 42, 39)), (RECT { right: px(5), ..all }, rgb(228, 180, 94))] {
                let brush = CreateSolidBrush(color);
                FillRect(dc, &rect, brush);
                DeleteObject(brush);
            }
            SetBkMode(dc, TRANSPARENT as _);
            let face = wide("Segoe UI");
            let font = |size: i32, weight: i32| CreateFontW(-px(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0,
                CLEARTYPE_QUALITY as _, 0, face.as_ptr());
            let (bold, plain) = (font(14, 600), font(14, 400));
            let (author, text) = &*MESSAGE.lock().unwrap();
            let mut line = RECT { left: px(20), top: px(13), right: all.right - px(16), bottom: px(34) };
            let before = SelectObject(dc, bold);
            SetTextColor(dc, rgb(128, 214, 205));
            DrawTextW(dc, author.as_ptr(), -1, &mut line, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
            let mut body = RECT { top: px(36), bottom: all.bottom - px(11), ..line };
            SelectObject(dc, plain);
            SetTextColor(dc, rgb(237, 233, 221));
            DrawTextW(dc, text.as_ptr(), -1, &mut body, DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS | DT_NOPREFIX);
            SelectObject(dc, before);
            DeleteObject(bold);
            DeleteObject(plain);
            EndPaint(window, &paint);
            0
        }
        _ => DefWindowProcW(window, message, wparam, lparam),
    }
}

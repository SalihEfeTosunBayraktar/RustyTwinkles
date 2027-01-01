// Menünün kendi katmanlı penceresi. Kendi mesaj döngüsü, fare yakalaması veya kancası yoktur:
// odağı kaybedince kapanır, uygulamanın döngüsü çalışmaya devam eder
// The menu's own layered window. No message loop, mouse capture or hook of its own:
// it closes when it loses activation, and the app's loop keeps running
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::backend::com_apartment::ComApartment;
use crate::model::AppError;
use crate::ui::tray_menu::access::Tree;
use crate::ui::tray_menu::draw::Painter;
use crate::ui::tray_menu::geometry::Frame;
use crate::ui::tray_menu::machine::{Machine, Step};
use crate::ui::tray_menu::window_proc::proc;
use crate::ui::window_win32::to_wide_null;

pub const MENU_CLASS: &str = "RustyTwinklesTrayMenu";
const SUBMENU_TIMER_ID: usize = 1;

pub struct State {
    pub painter: Painter,
    pub machine: Machine,
    pub frame: Frame,
}

// Pencerenin sahip olduğu veri; WM_NCDESTROY'da serbest kalır / Data the window owns; freed on WM_NCDESTROY
pub struct Menu {
    pub state: RefCell<State>,
    pub tree: Rc<Tree>,
    pub owner: HWND,
    pub closing: Cell<bool>,
    // Ekran okuyucu sağlayıcısı COM ister / The screen reader provider needs COM
    pub _com: ComApartment,
}

impl State {
    // Yeniden çizip pencere yöneticisine verir / Repaints and hands the picture to the window manager
    pub fn present(&self, hwnd: HWND) -> Result<(), AppError> {
        let frame = self.frame;
        let bitmap = self.painter.render(&self.machine, frame.size, frame.scale * 96.0)?;
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let at = POINT { x: frame.origin.0, y: frame.origin.1 };
        let size = SIZE { cx: frame.size.0, cy: frame.size.1 };
        // SAFETY: Our layered window and a memory DC holding a premultiplied 32bpp DIB of that size.
        unsafe {
            UpdateLayeredWindow(hwnd, HDC::default(), Some(&at), Some(&size), bitmap.hdc(), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA)
        }
        .map_err(|err| AppError::Ui(format!("UpdateLayeredWindow failed: {err}")))
    }
}

// Gizli pencereyi kurar ve çizer; göstermek çağırana kalır / Creates and paints the hidden window; showing is up to the caller
pub fn create(menu: Box<Menu>) -> Result<HWND, AppError> {
    let class = to_wide_null(MENU_CLASS);
    let fail = |err: windows::core::Error| AppError::Ui(format!("tray menu window failed: {err}"));
    let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED;
    let owner = menu.owner;
    // SAFETY: Class registration (a repeat harmlessly fails) and creation with live strings; the
    // window takes ownership of the box until WM_NCDESTROY.
    let hwnd = unsafe {
        let module = HINSTANCE(GetModuleHandleW(None).map_err(fail)?.0);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR::null(), WS_POPUP, 0, 0, 1, 1, owner, None, module, None).map_err(fail)?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(menu) as isize);
        hwnd
    };
    match with_menu(hwnd, |menu| menu.state.borrow().present(hwnd)) {
        Some(Ok(())) => Ok(hwnd),
        other => {
            destroy(hwnd);
            Err(other.and_then(Result::err).unwrap_or_else(|| AppError::Ui("tray menu window lost".into())))
        }
    }
}

pub fn with_menu<T>(hwnd: HWND, f: impl FnOnce(&Menu) -> T) -> Option<T> {
    // SAFETY: The pointer is set by `create` and cleared before the box is freed.
    unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Menu).as_ref().map(f) }
}

pub fn destroy(hwnd: HWND) {
    with_menu(hwnd, |menu| menu.closing.set(true));
    // SAFETY: Our own window; destroying twice merely fails.
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

// Mantığın kararını uygular; Pick/Close pencereyi yok eder / Applies what the logic decided; Pick/Close destroy the window
pub fn apply(hwnd: HWND, decide: impl FnOnce(&mut Machine) -> Step) {
    let done = with_menu(hwnd, |menu| {
        let Ok(mut state) = menu.state.try_borrow_mut() else { return None };
        if menu.closing.get() {
            return None;
        }
        let pending = state.machine.pending;
        let step = decide(&mut state.machine);
        arm_timer(hwnd, pending, &state);
        if step == Step::Redraw {
            if let Err(err) = state.present(hwnd) {
                tracing::warn!(error = %err, "tray menu paint failed");
            }
            menu.tree.update(&state.machine, state.frame);
        }
        Some((step, menu.owner))
    });
    match done.flatten() {
        Some((Step::Pick(command), owner)) => finish(hwnd, owner, Some(command)),
        Some((Step::Close, owner)) => finish(hwnd, owner, None),
        _ => {}
    }
}

fn arm_timer(hwnd: HWND, before: Option<usize>, state: &State) {
    let now = state.machine.pending;
    // SAFETY: A timer on our own window; it dies with the window.
    unsafe {
        if now.is_none() {
            let _ = KillTimer(hwnd, SUBMENU_TIMER_ID);
        } else if now != before {
            SetTimer(hwnd, SUBMENU_TIMER_ID, state.painter.view.submenu_delay_ms, None);
        }
    }
}

// Odağı sahibine verir, menüyü kapatır, komutu yerel menü gibi WM_COMMAND ile yollar
// Hands focus to the owner, closes the menu and posts the command as WM_COMMAND, as the native menu does
fn finish(hwnd: HWND, owner: HWND, command: Option<usize>) {
    with_menu(hwnd, |menu| menu.closing.set(true));
    // SAFETY: Our own windows.
    unsafe {
        let _ = SetForegroundWindow(owner);
    }
    destroy(hwnd);
    if let Some(command) = command {
        // SAFETY: Posting to our own window.
        unsafe {
            let _ = PostMessageW(owner, WM_COMMAND, WPARAM(command), LPARAM(0));
        }
    }
}

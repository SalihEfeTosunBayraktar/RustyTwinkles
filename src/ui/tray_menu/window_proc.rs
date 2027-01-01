// Menü penceresinin iletileri / Messages of the menu window
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Accessibility::{UiaReturnRawElementProvider, UiaRootObjectId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_APPS, VK_DOWN, VK_END, VK_ESCAPE, VK_F10, VK_F4, VK_HOME, VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT,
    VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::ui::tray_menu::access::{self, WM_MENU_PICK};
use crate::ui::tray_menu::machine::{Key, Step};
use crate::ui::tray_menu::window::{apply, destroy, with_menu};
use crate::ui::window_win32::track_mouse_leave;

const WM_MOUSELEAVE: u32 = 0x02A3;
const WHEEL_NOTCH: f32 = 120.0;

fn key_of(code: usize) -> Option<Key> {
    Some(match VIRTUAL_KEY(code as u16) {
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_RETURN | VK_SPACE => Key::Enter,
        VK_ESCAPE => Key::Escape,
        _ => return None,
    })
}

fn key_down(hwnd: HWND, code: usize) {
    // Menü tuşları açık menüyü kapatır (Windows gibi) / Menu keys close an open menu, as in Windows
    if [VK_MENU, VK_F10, VK_APPS, VK_F4].contains(&VIRTUAL_KEY(code as u16)) {
        apply(hwnd, |_| Step::Close);
    } else if let Some(key) = key_of(code) {
        apply(hwnd, |m| m.key(key));
    }
}

fn pointer(hwnd: HWND, msg: u32, lparam: LPARAM) {
    let mut at = POINT { x: i32::from(lparam.0 as u16 as i16), y: i32::from((lparam.0 >> 16) as u16 as i16) };
    // SAFETY: Plain coordinate conversion on our window.
    unsafe {
        let _ = ClientToScreen(hwnd, &mut at);
    }
    let Some(frame) = with_menu(hwnd, |menu| menu.state.try_borrow().ok().map(|s| s.frame)).flatten() else { return };
    let (x, y) = frame.to_window((at.x, at.y));
    match msg {
        WM_MOUSEMOVE => {
            track_mouse_leave(hwnd);
            apply(hwnd, |m| m.pointer_move(x, y));
        }
        WM_LBUTTONUP | WM_RBUTTONUP => apply(hwnd, |m| m.pointer_up(x, y)),
        _ => apply(hwnd, |m| m.pointer_down(x, y)),
    }
}

// Başka pencere etkinleşti: kapanış ertelenir, etkinleştirme iletisinin içinde yok edilmez
// Another window was activated: closing is posted, never done inside the activation message
fn deactivated(hwnd: HWND) {
    if with_menu(hwnd, |menu| menu.closing.replace(true)) == Some(false) {
        // SAFETY: Posting to our own window.
        unsafe {
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        crate::ui::tray_menu::note_closed();
    }
}

fn released(hwnd: HWND) {
    // SAFETY: Takes back the box `create` gave the window; this is the window's last message.
    unsafe {
        let menu = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut crate::ui::tray_menu::window::Menu;
        if !menu.is_null() {
            UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None);
            drop(Box::from_raw(menu));
        }
    }
}

pub(super) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => pointer(hwnd, msg, lparam),
        WM_MOUSELEAVE => apply(hwnd, |m| m.pointer_leave()),
        WM_MOUSEWHEEL => {
            let notches = f32::from((wparam.0 >> 16) as u16 as i16) / WHEEL_NOTCH;
            apply(hwnd, |m| m.wheel(notches));
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => key_down(hwnd, wparam.0),
        WM_CHAR => {
            if let Some(c) = char::from_u32(wparam.0 as u32).filter(|c| !c.is_control() && *c != ' ') {
                apply(hwnd, |m| m.key(Key::Char(c)));
            }
        }
        WM_TIMER => {
            let _ = KillTimer(hwnd, wparam.0);
            apply(hwnd, |m| m.timer());
        }
        WM_MENU_PICK => apply(hwnd, |m| m.invoke(wparam.0)),
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => deactivated(hwnd),
        WM_CLOSE => destroy(hwnd),
        WM_NCDESTROY => released(hwnd),
        WM_GETOBJECT if lparam.0 as i32 == UiaRootObjectId => {
            if let Some(tree) = with_menu(hwnd, |menu| menu.tree.clone()) {
                return UiaReturnRawElementProvider(hwnd, wparam, lparam, &access::root(tree));
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

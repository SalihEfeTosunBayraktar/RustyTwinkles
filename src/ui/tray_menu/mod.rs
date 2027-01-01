// Temaya uyan, SVG simgeli tepsi sağ tık menüsü / The themed tray right-click menu with SVG icons
mod access;
mod access_rows;
mod draw;
mod draw_rows;
pub mod geometry;
pub mod layout;
pub mod machine;
mod machine_keys;
mod machine_pointer;
pub mod model;
mod window;
mod window_proc;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VIRTUAL_KEY, VK_APPS, VK_F10};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, IsWindow, SetForegroundWindow, ShowWindow, SW_SHOW};

use crate::backend::com_apartment::ComApartment;
use crate::config::ConfigBundle;
use crate::model::AppError;
use crate::ui::flyout_guard::within_toggle_guard;
use crate::ui::osd::monitor_work_and_dpi;
use crate::ui::theme_resolver::high_contrast_background;
use geometry::Spot;
use model::MenuModel;

thread_local! {
    // Açık menü penceresi, odak kaybıyla kapanma anı ve yutulacak sağ tık / The open menu, when it lost focus, and a right click to swallow
    static CURRENT: Cell<isize> = const { Cell::new(0) };
    static CLOSED: Cell<Option<Instant>> = const { Cell::new(None) };
    static SWALLOW: Cell<bool> = const { Cell::new(false) };
}

fn current() -> Option<HWND> {
    let hwnd = HWND(CURRENT.with(Cell::get) as *mut _);
    // SAFETY: A handle check.
    (!hwnd.is_invalid() && unsafe { IsWindow(hwnd) }.as_bool() && window::with_menu(hwnd, |_| ()).is_some()).then_some(hwnd)
}

pub(crate) fn note_closed() {
    CLOSED.with(|c| c.set(Some(Instant::now())));
}

// Tepside sağ düğme basıldı: menü açıksa ya da bu basışla kapandıysa bırakış yeniden açmasın
// Right button went down on the tray icon: if the menu is open, or this press closed it, the release must not reopen it
pub fn tray_pressed(guard_ms: u64) {
    let closed = CLOSED.with(Cell::take);
    SWALLOW.with(|s| s.set(current().is_some() || within_toggle_guard(closed, Instant::now(), guard_ms)));
}

pub fn release_only_closes() -> bool {
    let only = SWALLOW.with(Cell::take);
    if only {
        dismiss();
    }
    only
}

pub fn dismiss() {
    if let Some(hwnd) = current() {
        window::destroy(hwnd);
    }
}

// Menüyü verilen yerde kurar (gizli) / Builds the menu (still hidden) at the given spot
fn open_at(owner: HWND, config: &ConfigBundle, dark: bool, model: MenuModel, spot: Spot) -> Result<HWND, AppError> {
    let com = ComApartment::enter();
    let painter = draw::Painter::new(config, dark)?;
    if !painter.has_icons(&model) {
        return Err(AppError::Config("missing [tray_menu.icons] entry".into()));
    }
    let widest = (painter.widest(&model.rows), painter.widest(&model.sub));
    let (machine, frame) = geometry::arrange(model, widest, spot, &painter.view);
    let tree = Rc::new(access::Tree::new(&config.app.app.app_name));
    let state = RefCell::new(window::State { painter, machine, frame });
    let menu = Box::new(window::Menu { state, tree: tree.clone(), owner, closing: Cell::new(false), _com: com });
    let hwnd = window::create(menu)?;
    tree.attach(hwnd);
    window::with_menu(hwnd, |m| tree.update(&m.state.borrow().machine, frame));
    Ok(hwnd)
}

fn cursor_spot() -> Spot {
    let mut at = POINT::default();
    // SAFETY: Plain cursor query.
    unsafe {
        let _ = GetCursorPos(&mut at);
    }
    let (work, dpi) = monitor_work_and_dpi(RECT { left: at.x, top: at.y, right: at.x + 1, bottom: at.y + 1 });
    Spot { cursor: (at.x, at.y), work, dpi }
}

// Klavyeyle açıldıysa ilk satır seçili gelir (Windows gibi) / Opened by key, the first row comes selected, as in Windows
fn opened_by_key() -> bool {
    // SAFETY: Plain key state query.
    [VK_APPS, VK_F10].into_iter().any(|k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(k.0)) } < 0)
}

// İmlecin yanında menüyü gösterir. false: yerel menü kullanılmalı (yüksek karşıtlık ya da açılamadı)
// Shows the menu beside the pointer. false: use the native one (high contrast, or it could not open)
pub fn show(owner: HWND, config: &ConfigBundle, dark: bool, model: MenuModel) -> bool {
    if high_contrast_background().is_some() {
        return false;
    }
    dismiss();
    let hwnd = match open_at(owner, config, dark, model, cursor_spot()) {
        Ok(hwnd) => hwnd,
        Err(err) => {
            tracing::warn!(error = %err, "themed tray menu unavailable; using the native one");
            return false;
        }
    };
    CURRENT.with(|c| c.set(hwnd.0 as isize));
    if opened_by_key() {
        window::apply(hwnd, |m| m.key(machine::Key::Down));
    }
    // SAFETY: Shows and activates our own window.
    let active = unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        GetForegroundWindow() == hwnd
    };
    // Etkinleşemeyen menü dış tıklamayla kapanamaz / A menu that cannot be activated could not close on an outside click
    if !active {
        window::destroy(hwnd);
    }
    active
}

#[cfg(test)]
mod behaviour_tests;
#[cfg(test)]
mod evidence_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod window_tests;

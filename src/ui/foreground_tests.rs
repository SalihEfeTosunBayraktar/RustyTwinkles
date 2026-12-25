use std::time::{Duration, Instant};

use windows::Win32::Foundation::LRESULT;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics, PeekMessageW, SetWindowPos, MSG, PM_REMOVE,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOZORDER,
};

use super::*;
use crate::ui::window_win32::create_flyout_hwnd;

fn r(l: i32, t: i32, rt: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: rt, bottom: b }
}

#[test]
fn only_a_window_covering_the_whole_monitor_is_fullscreen() {
    let monitor = r(0, 0, 1920, 1080);
    assert!(covers(r(0, 0, 1920, 1080), monitor));
    assert!(covers(r(-8, -8, 1928, 1088), monitor), "borderless slightly oversized");
    assert!(!covers(r(0, 0, 1920, 1040), monitor), "maximized above the taskbar is not fullscreen");
    assert!(!covers(r(100, 100, 900, 700), monitor));
}

// Gerçek kancalar, gizli pencerede (hiçbir şey görünmez) / The real hooks on a hidden window (nothing is shown)
// Tek test: kancalar süreç geneli durum kullanır / One test: the hooks use process-wide state
#[test]
fn hooks_report_the_app_in_front_at_install_and_later_full_screen_toggles() {
    let hwnd = create_flyout_hwnd("RustyTwinklesHookTest", "hook test", Some(def_proc), 200, 200).unwrap();
    // SAFETY: Plain query.
    let front = unsafe { GetForegroundWindow() };
    let mut hook = ForegroundHook::install(hwnd).unwrap();
    if !front.0.is_null() {
        assert!(reported(hwnd, front), "the app already in front must be reported");
    }

    hook.follow_fullscreen(Some(hwnd), false);
    cover_primary_monitor(hwnd);
    assert!(reported(hwnd, hwnd), "going full screen must be reported");
    place(hwnd, r(10, 10, 210, 210));
    assert!(reported(hwnd, hwnd), "leaving full screen must be reported");

    hook.follow_fullscreen(None, false);
    cover_primary_monitor(hwnd);
    assert!(!reported(hwnd, hwnd), "nothing is followed any more");
    drop(hook);
    // SAFETY: Our own test window.
    unsafe { let _ = DestroyWindow(hwnd); }
}

unsafe extern "system" fn def_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

fn place(hwnd: HWND, rect: RECT) {
    // SAFETY: Moves our own hidden window without showing or activating it.
    unsafe { SetWindowPos(hwnd, None, rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top, SWP_NOACTIVATE | SWP_NOZORDER) }.unwrap();
}

fn cover_primary_monitor(hwnd: HWND) {
    // SAFETY: Plain metric queries.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    place(hwnd, r(0, 0, w, h));
}

// Kuyruğu kısa süre pompalar (kanca geri çağırımları burada çalışır) / Pumps briefly; hook callbacks run here
fn reported(target: HWND, window: HWND) -> bool {
    let until = Instant::now() + Duration::from_millis(700);
    let mut msg = MSG::default();
    while Instant::now() < until {
        // SAFETY: Standard message pump for this thread.
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if msg.hwnd == target && msg.message == WM_APP_FOREGROUND && msg.wParam.0 == window.0 as usize {
                return true;
            }
            unsafe { DispatchMessageW(&msg) };
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

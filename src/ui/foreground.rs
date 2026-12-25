use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, PostMessageW, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_FOREGROUND, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
};

use crate::model::AppError;

// Ön plan penceresi değişince kancadan UI iş parçacığına gönderilen mesaj (wparam = HWND)
// Message the hook posts to the UI thread when the foreground window changes (wparam = HWND)
pub const WM_APP_FOREGROUND: u32 = WM_APP + 4;

const MAX_PATH_CHARS: usize = 1024;
static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
// Tam ekran geçişi izlenen pencere ve son bilinen durumu / The window followed for full screen toggles and its last state
static FOLLOWED_HWND: AtomicIsize = AtomicIsize::new(0);
static FOLLOWED_FULL: AtomicBool = AtomicBool::new(false);

// Ön plan değişimini yoklamadan, olay tabanlı izleyen RAII kancası (kendi işlemimiz atlanır)
// RAII hook watching foreground changes by event instead of polling (our own process is skipped)
pub struct ForegroundHook {
    hook: HWINEVENTHOOK,
    // Yalnız "tam ekranda" kuralı olan uygulama öndeyken kurulur / Installed only while an app with a "fullscreen only" rule is in front
    follow: Option<HWINEVENTHOOK>,
}

impl ForegroundHook {
    pub fn install(hwnd: HWND) -> Result<Self, AppError> {
        TARGET_HWND.store(hwnd.0 as isize, Ordering::Release);
        // SAFETY: Out-of-context hook with a plain callback; unhooked in Drop.
        let hook = unsafe {
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)
        };
        if hook.0.is_null() {
            return Err(AppError::Ui("SetWinEventHook(EVENT_SYSTEM_FOREGROUND) failed".to_string()));
        }
        announce_current(hwnd);
        Ok(Self { hook, follow: None })
    }

    // Ön plandaki pencerenin tam ekrana girip çıkmasını izler (olay, yoklama yok); None izlemeyi bırakır
    // Follows the foreground window in and out of full screen (by event, no polling); None stops following
    pub fn follow_fullscreen(&mut self, window: Option<HWND>, fullscreen: bool) {
        let raw = window.map_or(0, |h| h.0 as isize);
        FOLLOWED_FULL.store(fullscreen, Ordering::Release);
        if FOLLOWED_HWND.swap(raw, Ordering::AcqRel) == raw && self.follow.is_some() == window.is_some() {
            return;
        }
        unhook(self.follow.take());
        self.follow = window.and_then(watch_location);
    }
}

// Açılışta zaten önde olan uygulama için olay gelmez; bir kez kendimiz bildiririz
// No event arrives for the app already in front at startup, so report it once ourselves
fn announce_current(target: HWND) {
    // SAFETY: Plain query; posting to our own window.
    unsafe {
        let current = GetForegroundWindow();
        if !current.0.is_null() {
            let _ = PostMessageW(target, WM_APP_FOREGROUND, WPARAM(current.0 as usize), LPARAM(0));
        }
    }
}

// Yalnız o sürecin konum olaylarını dinler / Listens to location events of that one process only
fn watch_location(window: HWND) -> Option<HWINEVENTHOOK> {
    let mut pid = 0u32;
    // SAFETY: Out-of-context hook with a plain callback; unhooked through `unhook`.
    let hook = unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
        SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_location), pid, 0, WINEVENT_OUTOFCONTEXT)
    };
    (pid != 0 && !hook.0.is_null()).then_some(hook)
}

fn unhook(hook: Option<HWINEVENTHOOK>) {
    if let Some(hook) = hook {
        // SAFETY: The handle came from SetWinEventHook and is released once.
        unsafe { let _ = UnhookWinEvent(hook); }
    }
}

impl Drop for ForegroundHook {
    fn drop(&mut self) {
        self.follow_fullscreen(None, false);
        unhook(Some(self.hook));
        TARGET_HWND.store(0, Ordering::Release);
    }
}

unsafe extern "system" fn on_event(_hook: HWINEVENTHOOK, event: u32, hwnd: HWND, _object: i32, _child: i32, _thread: u32, _time: u32) {
    let target = TARGET_HWND.load(Ordering::Acquire);
    if event == EVENT_SYSTEM_FOREGROUND && target != 0 && !hwnd.0.is_null() {
        let _ = PostMessageW(HWND(target as *mut _), WM_APP_FOREGROUND, WPARAM(hwnd.0 as usize), LPARAM(0));
    }
}

unsafe extern "system" fn on_location(_hook: HWINEVENTHOOK, _event: u32, hwnd: HWND, object: i32, child: i32, _thread: u32, _time: u32) {
    let followed = FOLLOWED_HWND.load(Ordering::Acquire);
    if object != OBJID_WINDOW.0 || child != 0 || followed == 0 || hwnd.0 as isize != followed {
        return;
    }
    let full = is_fullscreen(hwnd);
    let target = TARGET_HWND.load(Ordering::Acquire);
    if FOLLOWED_FULL.swap(full, Ordering::AcqRel) != full && target != 0 {
        let _ = PostMessageW(HWND(target as *mut _), WM_APP_FOREGROUND, WPARAM(hwnd.0 as usize), LPARAM(0));
    }
}

// Pencere monitörü tamamen kaplıyorsa tam ekran sayılır / A window that fully covers its monitor counts as fullscreen
pub fn covers(window: RECT, monitor: RECT) -> bool {
    window.left <= monitor.left && window.top <= monitor.top && window.right >= monitor.right && window.bottom >= monitor.bottom
}

// Pencerenin işleminin küçük harfli dosya adı ve tam ekran olup olmadığı / The window's process file name (lowercase) and whether it is fullscreen
pub fn describe(hwnd: HWND) -> Option<(String, bool)> {
    let exe = exe_name(hwnd)?;
    Some((exe, is_fullscreen(hwnd)))
}

pub(crate) fn exe_name(hwnd: HWND) -> Option<String> {
    let path = exe_path(hwnd)?;
    Some(path.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase()).filter(|n| !n.is_empty())
}

// Pencerenin işleminin tam exe yolu / Full exe path of the window's process
pub(crate) fn exe_path(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: Plain Win32 queries on a window handle; the process handle is closed below.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH_CHARS];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize])).filter(|p| !p.is_empty())
    }
}

fn is_fullscreen(hwnd: HWND) -> bool {
    let mut window = RECT::default();
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: Out-pointers refer to live stack values.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        GetWindowRect(hwnd, &mut window).is_ok() && GetMonitorInfoW(monitor, &mut info).as_bool() && covers(window, info.rcMonitor)
    }
}

#[cfg(test)]
#[path = "foreground_tests.rs"]
mod tests;

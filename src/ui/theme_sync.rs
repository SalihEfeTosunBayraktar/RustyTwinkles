use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    KillTimer, SetTimer, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_THEMECHANGED, WM_WTSSESSION_CHANGE,
};

use crate::ui::theme_resolver::{read_taskbar_light, read_windows_apps_light_theme};
use crate::ui::window::{DeferredWinAction, FlyoutApp};

// Tema yeniden bakış zamanlayıcısı / Theme re-check timer
pub(crate) const THEME_RECHECK_TIMER_ID: usize = 0x7D15;

// Ardından görev çubuğu renginin değişmiş olabileceği iletiler: ayar/tema, uyanma, oturum kilidi açma
// Messages after which the taskbar color may differ: settings/theme, wake, session unlock
pub(crate) fn may_change_theme(msg: u32) -> bool {
    matches!(msg, WM_SETTINGCHANGE | WM_THEMECHANGED | WM_POWERBROADCAST | WM_WTSSESSION_CHANGE)
}

// Uygulama ödünçteyken gelen (işlenemeyen) ileti de kaybolmasın diye ödünç almadan kurulur
// Armed without borrowing the app, so a message that arrives while it is busy is not lost
pub(crate) fn arm_theme_recheck(hwnd: HWND, delay_ms: u32) {
    // SAFETY: SetTimer on our own window; the same id replaces a pending timer.
    unsafe { SetTimer(hwnd, THEME_RECHECK_TIMER_ID, delay_ms, None) };
}

// Kabuk reddederse zamanlayıcı kurulu kalır, en çok theme_recheck_max kez / The timer stays armed while the shell refuses, up to theme_recheck_max times
pub(crate) fn handle_theme_recheck_timer(app: &mut FlyoutApp) -> DeferredWinAction {
    let changed = sync_theme(app);
    let done = app.tray.as_ref().is_none_or(|t| t.is_light() == read_taskbar_light());
    app.theme_rechecks = if done { 0 } else { app.theme_rechecks + 1 };
    if done || app.theme_rechecks >= app.config.app.shell.theme_recheck_max {
        app.theme_rechecks = 0;
        // SAFETY: Stops the timer on our own window.
        unsafe { let _ = KillTimer(app.hwnd, THEME_RECHECK_TIMER_ID); }
    }
    if changed { app.handle_state_updated() } else { DeferredWinAction::None }
}

// Simge yalnız ekrandaki tonu görev çubuğuna uymuyorsa yenilenir / Rebuilds the icon only when the tone on screen does not fit the taskbar
pub(crate) fn sync_tray_tone(app: &mut FlyoutApp) {
    if let Some(tray) = &mut app.tray {
        let light = read_taskbar_light();
        if tray.is_light() != light {
            tray.rebuild_icon(light);
        }
    }
}

// Temayı yeniden okur; panel teması değiştiyse true / Re-reads the theme; true when the panel theme changed
pub(crate) fn sync_theme(app: &mut FlyoutApp) -> bool {
    sync_tray_tone(app);
    let apps_light = read_windows_apps_light_theme();
    std::mem::replace(&mut app.apps_light, apps_light) != apps_light
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{WM_PAINT, WM_TIMER};

    #[test]
    fn wake_unlock_and_setting_messages_trigger_a_second_look() {
        for msg in [WM_SETTINGCHANGE, WM_THEMECHANGED, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE] {
            assert!(may_change_theme(msg));
        }
        assert!(!may_change_theme(WM_TIMER) && !may_change_theme(WM_PAINT));
    }
}

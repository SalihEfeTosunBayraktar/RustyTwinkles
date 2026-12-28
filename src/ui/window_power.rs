use std::time::{Duration, Instant};

use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::UI::WindowsAndMessaging::{
    KillTimer, SetTimer, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::model::MonitorInfo;
use crate::ui::window::{DeferredWinAction, FlyoutApp};

// Güç simgesi dönüşüm zamanlayıcısı; yalnız dönüşüm sürerken kuruludur / Morph timer; armed only while a morph runs
pub(crate) const POWER_MORPH_TIMER_ID: usize = 0x7D14;

// Windows "animasyon efektleri" ayarı; okunamazsa açık sayılır / The Windows "animation effects" setting; on when unreadable
fn animations_enabled() -> bool {
    let mut enabled = BOOL(1);
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the given pointer.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    enabled.as_bool()
}

// Gizli panelde veya animasyon kapalıyken süre sıfırdır / Zero while the flyout is hidden or animations are off
fn morph_duration(app: &FlyoutApp) -> Duration {
    let visible = app.interaction.visible && animations_enabled();
    Duration::from_millis(if visible {
        app.config.app.power.morph_ms
    } else {
        0
    })
}

pub(crate) fn sync_power_morphs(app: &mut FlyoutApp, monitors: &[MonitorInfo]) {
    let duration = morph_duration(app);
    if app
        .interaction
        .power_morphs
        .sync(monitors, Instant::now(), duration)
    {
        // SAFETY: Timer on our own flyout window; re-arming the same id only resets it.
        unsafe {
            SetTimer(
                app.hwnd,
                POWER_MORPH_TIMER_ID,
                app.config.app.power.morph_tick_ms,
                None,
            )
        };
    }
}

pub(crate) fn handle_power_morph_timer(app: &mut FlyoutApp) -> DeferredWinAction {
    let duration = morph_duration(app);
    if !app
        .interaction
        .power_morphs
        .advance(Instant::now(), duration)
    {
        stop_timer(app.hwnd);
    }
    DeferredWinAction::Invalidate
}

pub(crate) fn stop_timer(hwnd: HWND) {
    // SAFETY: Killing a timer that is not armed is a harmless error.
    let _ = unsafe { KillTimer(hwnd, POWER_MORPH_TIMER_ID) };
}

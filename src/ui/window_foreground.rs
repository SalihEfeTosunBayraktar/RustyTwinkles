use windows::Win32::Foundation::{HWND, WPARAM};

use crate::model::app_profile::needs_fullscreen_watch;
use crate::ui::state::UiCommand;
use crate::ui::window::FlyoutApp;

impl FlyoutApp {
    // Ön plana geçen pencerenin uygulamasını işçiye bildirir; çözülemezse yok sayılır
    // Reports the new foreground window's app to the worker; ignored when it cannot be resolved
    pub fn forward_foreground(&mut self, wparam: WPARAM) {
        let hwnd = HWND(wparam.0 as *mut _);
        if let Some((exe, fullscreen)) = crate::ui::foreground::describe(hwnd) {
            let follow = needs_fullscreen_watch(&self.worker.snapshot().settings.app_profiles, &exe);
            if let Some(hook) = &mut self.foreground_hook {
                hook.follow_fullscreen(follow.then_some(hwnd), fullscreen);
            }
            self.worker.send(UiCommand::Foreground { exe, fullscreen });
        }
    }
}

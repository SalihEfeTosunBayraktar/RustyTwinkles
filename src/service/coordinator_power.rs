use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use tracing::{info, warn};

use crate::model::{
    AppError, BrightnessLevel, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, PowerView,
};
use crate::service::brightness_coordinator::BrightnessCoordinator;

#[derive(Debug, Clone, Copy)]
enum Phase {
    Off,
    // Açma komutu gitti; monitör yanıt verince parlaklık geri yüklenir / "On" sent; brightness is restored once it answers
    Waking { due: Instant, attempts: u32 },
}

// Uygulamanın kapattığı ekran: satırı ve değerleri Windows onu göstermese de korunur
// A display this app switched off: its row and values are kept even when Windows stops listing it
#[derive(Debug)]
struct Held {
    info: MonitorInfo,
    row: usize,
    phase: Phase,
}

#[derive(Debug, Default)]
pub struct PowerState {
    held: BTreeMap<MonitorId, Held>,
    unsupported: BTreeSet<MonitorId>,
    // Windows'un son bildirdiği etkin ekranlar / Active displays as last reported by Windows
    active: Vec<MonitorId>,
}

impl PowerState {
    fn is_off(&self, id: &MonitorId) -> bool {
        matches!(
            self.held.get(id),
            Some(Held {
                phase: Phase::Off,
                ..
            })
        )
    }
}

impl BrightnessCoordinator {
    // DDC/CI güç modu ile harici ekranı kapatır veya açar / Switches an external display off or on over DDC/CI
    pub fn set_display_power(
        &mut self,
        id: &MonitorId,
        on: bool,
        now: Instant,
    ) -> Result<(), AppError> {
        if on {
            self.switch_on(id, now)
        } else {
            self.switch_off(id)
        }
    }

    fn switch_off(&mut self, id: &MonitorId) -> Result<(), AppError> {
        if self.power.is_off(id) {
            return Ok(());
        }
        let idx = self.find_monitor_idx(id)?;
        if self.monitors[idx].is_internal || self.monitors[idx].backend != MonitorBackend::DdcCi {
            return Err(AppError::PowerUnsupported {
                monitor: id.to_string(),
            });
        }
        // Topoloji tıklama anında yeniden okunur (kapak bu arada kapanmış olabilir)
        // The topology is re-read at click time (the lid may have closed since the last scan)
        self.power.active = self.backend.active_displays().unwrap_or_default();
        if !self.another_display_on(id, |other| self.backend.reads_powered_off(other)) {
            return Err(AppError::LastDisplay {
                monitor: id.to_string(),
            });
        }
        self.begin_manual_change();
        if let Err(err) = self.backend.set_power(id, false) {
            warn!(monitor = %id, error = %err, "could not switch the display off");
            if matches!(err, AppError::PowerUnsupported { .. }) {
                self.power.unsupported.insert(id.clone());
            }
            return Err(err);
        }
        info!(monitor = %id, "display switched off");
        // Uyanma sürerken yeniden kapatıldıysa geri yüklenecek değer korunur / Switched off while waking: keep the value still to restore
        let info = self
            .power
            .held
            .get(id)
            .map_or_else(|| self.monitors[idx].clone(), |h| h.info.clone());
        self.monitors[idx].status = MonitorStatus::PoweredOff;
        self.power.held.insert(
            id.clone(),
            Held {
                info,
                row: idx,
                phase: Phase::Off,
            },
        );
        Ok(())
    }

    fn switch_on(&mut self, id: &MonitorId, now: Instant) -> Result<(), AppError> {
        if !self.power.is_off(id) {
            return Ok(());
        }
        if let Err(err) = self.backend.set_power(id, true) {
            warn!(monitor = %id, error = %err, "could not switch the display on");
            return Err(err);
        }
        info!(monitor = %id, "display switched on");
        let cfg = &self.config.power;
        let phase = Phase::Waking {
            due: now + Duration::from_millis(cfg.wake_delay_ms),
            attempts: cfg.wake_attempts.max(1),
        };
        if let Some(held) = self.power.held.get_mut(id) {
            held.phase = phase;
        }
        if let Ok(idx) = self.find_monitor_idx(id) {
            self.monitors[idx].status = MonitorStatus::Recovering;
        }
        Ok(())
    }

    // `id` dışında gerçekten açık bir ekran var mı; `id` etkin listede değilse güvenli tarafta kalınır
    // Whether a display other than `id` is really on; refuses when `id` itself is not in the active list
    fn another_display_on(&self, id: &MonitorId, reads_off: impl Fn(&MonitorId) -> bool) -> bool {
        let offline = |other: &MonitorId| {
            self.monitors
                .iter()
                .any(|m| &m.id == other && m.status == MonitorStatus::Offline)
        };
        self.power.active.contains(id)
            && self.power.active.iter().any(|a| {
                a != id && !self.power.held.contains_key(a) && !offline(a) && !reads_off(a)
            })
    }

    pub fn power_view(&self) -> PowerView {
        let blocked = self
            .monitors
            .iter()
            .filter(|m| {
                !m.is_internal
                    && m.backend == MonitorBackend::DdcCi
                    && m.status != MonitorStatus::PoweredOff
            })
            .filter(|m| !self.another_display_on(&m.id, |_| false))
            .map(|m| m.id.clone())
            .collect();
        PowerView {
            unsupported: self.power.unsupported.clone(),
            blocked,
        }
    }

    // Keşiften sonra kapalı/uyanan satırları korur ve görünür ekran kalmadıysa hepsini açar
    // After discovery: keeps off/waking rows, and switches them on when no visible display is left
    pub(super) fn after_discovery(&mut self) {
        let topology = self.backend.active_displays();
        self.power.active = topology.as_ref().cloned().unwrap_or_default();
        let mut held: Vec<&Held> = self.power.held.values().collect();
        held.sort_by_key(|h| h.row);
        for entry in held {
            let idx = self
                .monitors
                .iter()
                .position(|m| m.id == entry.info.id)
                .unwrap_or_else(|| {
                    let at = entry.row.min(self.monitors.len());
                    self.monitors.insert(at, entry.info.clone());
                    at
                });
            let row = &mut self.monitors[idx];
            row.brightness = entry.info.brightness;
            row.contrast = entry.info.contrast;
            row.status = match entry.phase {
                Phase::Off => MonitorStatus::PoweredOff,
                Phase::Waking { .. } => MonitorStatus::Recovering,
            };
        }
        if topology.is_ok_and(|active| active.iter().all(|a| self.power.is_off(a))) {
            let off: Vec<MonitorId> = self
                .power
                .held
                .keys()
                .filter(|id| self.power.is_off(id))
                .cloned()
                .collect();
            for id in off {
                if let Err(err) = self.switch_on(&id, Instant::now()) {
                    warn!(monitor = %id, error = %err, "no display left on, and switching back on failed");
                }
            }
        }
    }

    // Uyanma süresi dolan ekranlarda yeniden keşif yapıp parlaklığı geri yazar; yapacak iş yoksa None
    // Re-discovers and restores brightness on displays whose wake delay elapsed; None when there was nothing to do
    pub fn tick_power(&mut self, now: Instant) -> Option<Result<(), AppError>> {
        let due: Vec<MonitorId> = self
            .power
            .held
            .iter()
            .filter(|(_, h)| matches!(h.phase, Phase::Waking { due, .. } if due <= now))
            .map(|(id, _)| id.clone())
            .collect();
        if due.is_empty() {
            return None;
        }
        if let Err(err) = self.refresh_monitors() {
            warn!(error = %err, "re-discovery while waking a display failed");
        }
        let mut result = Ok(());
        for id in due {
            if let Err(err) = self.restore_after_wake(&id, now) {
                result = Err(err);
            }
        }
        Some(result)
    }

    // Err yalnız denemeler bitince döner; ekran yeniden "kapalı" sayılır / Err only once attempts run out; the display counts as off again
    fn restore_after_wake(&mut self, id: &MonitorId, now: Instant) -> Result<(), AppError> {
        let Some(Held {
            info,
            phase: Phase::Waking { attempts, .. },
            ..
        }) = self.power.held.get(id)
        else {
            return Ok(());
        };
        let (level, attempts): (BrightnessLevel, u32) = (info.brightness, *attempts);
        let idx = self.find_monitor_idx(id)?;
        // Saklı 0 yanlış okunmuş olabilir: yazılmaz, ekranın kendi değeri okunur / A held 0 may be a misread: read the display's own value instead of writing it
        let restored = if level.value() == 0 {
            self.backend.get_brightness(id)
        } else {
            self.backend.set_brightness(id, level).map(|()| level)
        };
        let err = match restored {
            Ok(level) => {
                self.power.held.remove(id);
                self.monitors[idx].brightness = level;
                self.monitors[idx].status = MonitorStatus::Online;
                return Ok(());
            }
            Err(err) => err,
        };
        warn!(monitor = %id, error = %err, "display not ready after switching on");
        let tried = self.config.power.wake_attempts.saturating_sub(attempts) + 1;
        let delay = Duration::from_millis(
            self.config
                .power
                .wake_delay_ms
                .saturating_mul(u64::from(tried)),
        );
        let Some(held) = self.power.held.get_mut(id) else {
            return Ok(());
        };
        if attempts > 1 {
            held.phase = Phase::Waking {
                due: now + delay,
                attempts: attempts - 1,
            };
            self.monitors[idx].status = MonitorStatus::Recovering;
            return Ok(());
        }
        held.phase = Phase::Off;
        self.monitors[idx].status = MonitorStatus::PoweredOff;
        Err(AppError::PowerSwitch {
            monitor: id.to_string(),
            reason: err.to_string(),
        })
    }

    // Kapalıyken yazım yapılmaz; uyanırken başarılı bir yazım bekleyen geri yüklemenin yerini alır
    // Nothing is written while off; a successful write while waking replaces the pending restore
    pub(super) fn is_powered_off(&self, id: &MonitorId) -> bool {
        self.power.is_off(id)
    }

    pub(super) fn note_written(&mut self, id: &MonitorId) {
        self.power.held.remove(id);
    }

    // Katmandan çıkışın hedefi kapalı ekran içinse, açılınca geri yüklenecek değer olur
    // A layer exit aimed at an off display becomes the value restored when it is switched on
    pub(super) fn remember_for_wake(&mut self, targets: &[(MonitorId, BrightnessLevel)]) {
        for (id, level) in targets {
            if let Some(held) = self.power.held.get_mut(id) {
                held.info.brightness = *level;
            }
        }
    }
}

// Normal çıkışta ve işçi paniğinde, uygulamanın kapattığı ekranlar geri açılır
// On normal exit (and a worker panic) whatever this app switched off is switched back on
impl Drop for BrightnessCoordinator {
    fn drop(&mut self) {
        for id in self.power.held.keys().filter(|id| self.power.is_off(id)) {
            if let Err(err) = self.backend.set_power(id, true) {
                warn!(monitor = %id, error = %err, "could not switch the display back on at exit");
            }
        }
    }
}

use std::time::{Duration, Instant};

use tracing::warn;

use crate::model::{AppError, BrightnessLevel, MonitorId};
use crate::service::brightness_coordinator::BrightnessCoordinator;
use crate::service::override_stack::{Levels, OverrideOwner};

// Geçici geçersiz kılmalar (boşta karartma, uygulama profili): girişte önceki değerler saklanır, çıkışta geri yüklenir
// Temporary overrides (idle dimming, app profiles): values are saved on entry and restored on exit
impl BrightnessCoordinator {
    pub fn override_active(&self, owner: OverrideOwner) -> bool {
        self.overrides.is_active(owner)
    }

    pub fn has_overrides(&self) -> bool {
        !self.overrides.is_empty()
    }

    // Katmana girer: ekrandaki (ya da süren geçişin vardığı) değerleri saklar, hedeflere `ramp` sürede geçer
    // Enters a layer: saves what is on screen (or where a running ramp is heading), then moves to the targets over `ramp`
    pub fn enter_override(
        &mut self,
        owner: OverrideOwner,
        targets: Vec<(MonitorId, BrightnessLevel)>,
        ramp: Duration,
        now: Instant,
    ) -> Result<(), AppError> {
        if self.overrides.is_active(owner) {
            return Ok(());
        }
        let mut saved: Levels = self
            .monitors
            .iter()
            .filter(|m| m.status.accepts_writes())
            .map(|m| (m.id.clone(), m.brightness.value()))
            .collect();
        if let Some(ramp) = &self.ramp {
            saved.extend(ramp.targets());
        }
        // Katman öncesi değer geçici değildir: beklemeden kaydedilir / The value under the layer is not temporary: save it now
        self.commit_memory();
        self.overrides.push(owner, saved);
        self.start_ramp_to(targets, ramp, now)
    }

    // Katmandan çıkar; en üstteyse saklı değerlere `ramp` sürede (0 = anında) döner. Katman yoksa false
    // Leaves a layer; on top it returns to the saved values over `ramp` (0 = instant). False when not active
    pub fn leave_override(&mut self, owner: OverrideOwner, ramp: Duration, now: Instant) -> Result<bool, AppError> {
        if !self.overrides.is_active(owner) {
            return Ok(false);
        }
        let Some(saved) = self.overrides.pop(owner) else { return Ok(true) };
        let (min, max) = (self.config.brightness.min_brightness, self.config.brightness.max_brightness);
        // Yanlış okunduğu bilinen 0 geri yazılırsa ekran kararır / Writing back a 0 known to be misread would black out the screen
        let real = saved.into_iter().filter(|(id, v)| {
            *v != 0 || !self.backend.reads_false_zero(id) || self.remembers_zero(id)
        });
        let targets: Vec<_> = real.map(|(id, v)| (id, BrightnessLevel::clamped(v, min, max))).collect();
        self.remember_for_wake(&targets);
        self.start_ramp_to(targets, ramp, now).map(|()| true)
    }

    // Elle değişiklik süren geçişi iptal eder ve karartmayı anında geri alır; profil katmanına dokunmaz
    // A manual change cancels a running ramp and undoes idle dimming instantly; app-profile layers are left alone
    pub fn begin_manual_change(&mut self) {
        self.cancel_ramp();
        if let Err(err) = self.leave_override(OverrideOwner::IdleDim, Duration::ZERO, Instant::now()) {
            warn!(error = %err, "could not undo idle dimming before a manual change");
        }
    }
}

use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::warn;

use crate::model::{MonitorId, MonitorStatus, RememberedLevels};
use crate::ports::LevelMemoryRepository;
use crate::service::brightness_coordinator::BrightnessCoordinator;

// Yanlış 0 bildiren ekranların kaydedilen ve kaydedilmeyi bekleyen parlaklığı
// Saved and not-yet-saved brightness of displays that report a false 0
#[derive(Default)]
pub struct MemoryState {
    repo: Option<Arc<dyn LevelMemoryRepository>>,
    saved: RememberedLevels,
    pending: Option<(RememberedLevels, Instant)>,
}

impl BrightnessCoordinator {
    // İlk keşiften önce çağrılır: hatırlananlar arka uca verilir, ekrana yazılmaz
    // Called before the first discovery: hands the remembered values to the backend, writing nothing to a display
    pub fn with_level_memory(mut self, repo: Arc<dyn LevelMemoryRepository>) -> Self {
        self.memory.saved = repo.load();
        self.memory.repo = Some(repo);
        self.backend.recall(&self.memory.saved);
        self
    }

    // Değer ayarlanan süre boyunca değişmezse kaydeder / Saves once a value has stayed unchanged for the settle time
    pub fn tick_memory(&mut self, now: Instant) {
        let Some(next) = self.unsaved_levels() else {
            self.memory.pending = None;
            return;
        };
        let settle = Duration::from_millis(self.config.timing.remember_settle_ms);
        match &self.memory.pending {
            Some((pending, since)) if *pending == next => {
                if now.saturating_duration_since(*since) >= settle {
                    self.save_levels(next, now);
                }
            }
            _ => self.memory.pending = Some((next, now)),
        }
    }

    // Bekletmeden kaydeder: geçici bir değişiklikten hemen önce ve çıkışta
    // Saves without waiting: right before a temporary change, and on exit
    pub fn commit_memory(&mut self) {
        if let Some(next) = self.unsaved_levels() {
            self.save_levels(next, Instant::now());
        }
    }

    pub(super) fn remembers_zero(&self, id: &MonitorId) -> bool {
        self.memory.saved.get(id).is_some_and(|level| level.value() == 0)
    }

    // Geçici katman veya süren geçiş varken ekrandaki değerler kalıcı sayılmaz
    // Values on screen do not count while a temporary layer or a ramp is in progress
    fn unsaved_levels(&self) -> Option<RememberedLevels> {
        if self.memory.repo.is_none() || self.has_overrides() || self.ramp_active() {
            return None;
        }
        let proven = self
            .monitors
            .iter()
            .filter(|m| m.status == MonitorStatus::Online && self.backend.reads_false_zero(&m.id));
        let mut next: RememberedLevels = self.memory.saved.clone();
        next.extend(proven.map(|m| (m.id.clone(), m.brightness)));
        (next != self.memory.saved).then_some(next)
    }

    // Kayıt başarısızsa bir oturma süresi sonra yeniden denenir / A failed save is retried after another settle time
    fn save_levels(&mut self, next: RememberedLevels, now: Instant) {
        let Some(repo) = self.memory.repo.clone() else { return };
        if let Err(err) = repo.save(&next) {
            warn!(error = %err, "could not save the remembered brightness");
            self.memory.pending = Some((next, now));
            return;
        }
        self.backend.recall(&next);
        self.memory.saved = next;
        self.memory.pending = None;
    }
}

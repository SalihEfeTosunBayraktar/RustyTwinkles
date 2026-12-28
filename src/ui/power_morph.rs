use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::model::{MonitorId, MonitorInfo, MonitorStatus};

#[derive(Debug)]
struct Track {
    off: bool,
    from: f32,
    value: f32,
    start: Instant,
}

impl Track {
    fn target(&self) -> f32 {
        f32::from(u8::from(self.off))
    }
}

// Güç simgesinin dönüşüm ilerlemesi (0 = açık, 1 = kapalı); hedefi işçinin bildirdiği gerçek durum belirler
// Morph progress of the power icons (0 = on, 1 = off); the target is always the real state reported by the worker
#[derive(Debug, Default)]
pub struct PowerMorphs {
    tracks: HashMap<MonitorId, Track>,
}

impl PowerMorphs {
    // Yeni durumları alır; süre sıfırsa (animasyon kapalı/panel gizli) doğrudan son hale geçer. Sürüyorsa true
    // Takes the new states; a zero duration (animations off or panel hidden) jumps to the end. True while running
    pub fn sync(&mut self, monitors: &[MonitorInfo], now: Instant, duration: Duration) -> bool {
        self.tracks
            .retain(|id, _| monitors.iter().any(|m| &m.id == id));
        for monitor in monitors {
            let off = monitor.status == MonitorStatus::PoweredOff;
            let value = f32::from(u8::from(off));
            let track = self.tracks.entry(monitor.id.clone()).or_insert(Track {
                off,
                from: value,
                value,
                start: now,
            });
            if track.off != off {
                (track.off, track.from, track.start) = (off, track.value, now);
            }
        }
        self.advance(now, duration)
    }

    // Yumuşatılmış (smoothstep) ilerletme; hâlâ süren varsa true / Eased (smoothstep) step; true while any is still running
    pub fn advance(&mut self, now: Instant, duration: Duration) -> bool {
        let mut running = false;
        for track in self.tracks.values_mut() {
            let t = if duration.is_zero() {
                1.0
            } else {
                (now.saturating_duration_since(track.start).as_secs_f32() / duration.as_secs_f32())
                    .min(1.0)
            };
            let eased = t * t * (3.0 - 2.0 * t);
            track.value = if t >= 1.0 {
                track.target()
            } else {
                track.from + (track.target() - track.from) * eased
            };
            running |= t < 1.0 && track.value != track.target();
        }
        running
    }

    pub fn settle(&mut self) {
        for track in self.tracks.values_mut() {
            track.value = track.target();
        }
    }

    pub fn progress(&self, id: &MonitorId) -> Option<f32> {
        self.tracks.get(id).map(|t| t.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::test_mocks::monitor;

    const D: Duration = Duration::from_millis(170);

    fn list(off: bool) -> [MonitorInfo; 1] {
        [monitor(
            "A",
            50,
            if off {
                MonitorStatus::PoweredOff
            } else {
                MonitorStatus::Online
            },
        )]
    }

    fn id() -> MonitorId {
        MonitorId::new("A").unwrap()
    }

    #[test]
    fn a_first_sight_does_not_animate() {
        let mut m = PowerMorphs::default();
        assert!(!m.sync(&list(true), Instant::now(), D));
        assert_eq!(m.progress(&id()), Some(1.0));
    }

    #[test]
    fn a_change_eases_to_the_new_state_and_then_stops() {
        let (mut m, t) = (PowerMorphs::default(), Instant::now());
        m.sync(&list(false), t, D);
        assert!(m.sync(&list(true), t, D));
        assert!(m.advance(t + D / 4, D));
        let quarter = m.progress(&id()).unwrap();
        assert!(quarter > 0.0 && quarter < 0.25, "eased in: {quarter}");
        assert!(!m.advance(t + D, D));
        assert_eq!(m.progress(&id()), Some(1.0));
    }

    #[test]
    fn a_reversal_continues_from_where_it_is() {
        let (mut m, t) = (PowerMorphs::default(), Instant::now());
        m.sync(&list(false), t, D);
        m.sync(&list(true), t, D);
        m.advance(t + D / 2, D);
        m.sync(&list(false), t + D / 2, D);
        assert!((m.progress(&id()).unwrap() - 0.5).abs() < 0.01);
    }

    #[test]
    fn without_animation_it_switches_at_once() {
        let (mut m, t) = (PowerMorphs::default(), Instant::now());
        m.sync(&list(false), t, D);
        assert!(!m.sync(&list(true), t, Duration::ZERO));
        assert_eq!(m.progress(&id()), Some(1.0));
    }
}

use std::thread;
use std::time::Duration;

use windows::Win32::Devices::Display::{
    GetMonitorBrightness, GetMonitorContrast, GetVCPFeatureAndVCPFeatureReply,
    SetMonitorBrightness, SetMonitorContrast, SetVCPFeature,
};
use windows::Win32::Foundation::{GetLastError, HANDLE};

use crate::backend::ddc_helpers::{scale_percent_to_range, scale_range_to_percent};
use crate::model::AppError;

// Standart MCCS VCP kodları: parlaklık (0x10) ve kontrast (0x12)
// Standard MCCS VCP feature codes: Luminance (0x10) and Contrast (0x12)
const VCP_CODE_LUMINANCE: u8 = 0x10;
const VCP_CODE_CONTRAST: u8 = 0x12;
const DEFAULT_VCP_MAX: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum DdcFeature {
    Brightness,
    Contrast,
}

impl DdcFeature {
    pub(crate) fn vcp_code(self) -> u8 {
        match self {
            Self::Brightness => VCP_CODE_LUMINANCE,
            Self::Contrast => VCP_CODE_CONTRAST,
        }
    }

    pub(crate) fn read_high_level(self, handle: HANDLE) -> Option<u8> {
        self.read_high_level_raw(handle).map(|(min, cur, max)| scale_range_to_percent(cur, min, max))
    }

    // Ham (min, güncel, max) yanıtı / The raw (min, current, max) reply
    pub(crate) fn read_high_level_raw(self, handle: HANDLE) -> Option<(u32, u32, u32)> {
        let (mut min_v, mut cur_v, mut max_v) = (0u32, 0u32, 0u32);
        // SAFETY: High-level DXVA2 call on a live physical monitor handle from PhysicalMonitorsGuard.
        let ok = unsafe {
            match self {
                Self::Brightness => GetMonitorBrightness(handle, &mut min_v, &mut cur_v, &mut max_v),
                Self::Contrast => GetMonitorContrast(handle, &mut min_v, &mut cur_v, &mut max_v),
            }
        };
        (ok != 0).then_some((min_v, cur_v, max_v))
    }

    fn write_high_level(self, handle: HANDLE, target: u32) -> bool {
        // SAFETY: High-level DXVA2 write on a live physical monitor handle from PhysicalMonitorsGuard.
        unsafe {
            match self {
                Self::Brightness => SetMonitorBrightness(handle, target) != 0,
                Self::Contrast => SetMonitorContrast(handle, target) != 0,
            }
        }
    }
}

// Yüksek seviye yazım hedefi; okunan aralık bozuksa (max <= min) 'min' (çoğu zaman 0) yazmak yerine yazım yapılmaz
// High-level write target; a degenerate range read (max <= min) skips the write instead of writing min (often 0)
fn high_level_target(range: Option<(u32, u32)>, percent: u8) -> Option<u32> {
    let Some((min, max)) = range else {
        return Some(u32::from(percent));
    };
    (max > min).then(|| scale_percent_to_range(percent, min, max))
}

// Ham VCP yanıtı (güncel, max) / The raw VCP reply (current, max)
pub(crate) fn read_vcp_raw(handle: HANDLE, feature: DdcFeature) -> Option<(u32, u32)> {
    let (mut current, mut max) = (0u32, 0u32);
    // SAFETY: Handle is owned by PhysicalMonitorsGuard for the duration of this call.
    let ok = unsafe {
        GetVCPFeatureAndVCPFeatureReply(handle, feature.vcp_code(), None, &mut current, Some(&mut max))
    };
    (ok != 0).then_some((current, max))
}

// Önce VCP kodu ile okur; başarısız olursa yüksek seviye DXVA2 çağrısına düşer
// Reads via VCP feature code first, falling back to high-level DXVA2 on failure
pub(crate) fn read_handle_feature(
    handle: HANDLE,
    feature: DdcFeature,
    label: &str,
) -> Result<u8, AppError> {
    if let Some((current, max)) = read_vcp_raw(handle, feature).filter(|(_, max)| *max > 0) {
        return Ok(scale_range_to_percent(current, 0, max));
    }
    if let Some(hl) = feature.read_high_level(handle) {
        return Ok(hl);
    }
    Err(AppError::BrightnessRead {
        monitor: label.to_string(),
        reason: format!("both VCP 0x{:02X} and high-level read failed", feature.vcp_code()),
    })
}

// Yazımın monitöre giden adımları; sıra testte monitörsüz denenir
// The steps of a write that reach the monitor; their order is tested without one
trait WriteSteps {
    fn vcp_max(&mut self) -> Option<u32>;
    fn set_vcp(&mut self, target: u32) -> bool;
    fn high_level_range(&mut self) -> Option<(u32, u32)>;
    fn set_high_level(&mut self, target: u32) -> bool;
    fn pause(&mut self);
}

struct HandleSteps {
    handle: HANDLE,
    feature: DdcFeature,
    gap: Duration,
}

impl WriteSteps for HandleSteps {
    fn vcp_max(&mut self) -> Option<u32> {
        read_vcp_raw(self.handle, self.feature).map(|(_, max)| max)
    }

    fn set_vcp(&mut self, target: u32) -> bool {
        // SAFETY: Live physical monitor handle from PhysicalMonitorsGuard.
        unsafe { SetVCPFeature(self.handle, self.feature.vcp_code(), target) != 0 }
    }

    fn high_level_range(&mut self) -> Option<(u32, u32)> {
        self.feature.read_high_level_raw(self.handle).map(|(min, _, max)| (min, max))
    }

    fn set_high_level(&mut self, target: u32) -> bool {
        self.feature.write_high_level(self.handle, target)
    }

    fn pause(&mut self) {
        thread::sleep(self.gap);
    }
}

// Önce VCP kodu ile yazar; başarısız olursa yüksek seviye DXVA2 çağrısına düşer. DDC/CI komutlar arasında bekleme
// ister: yanıtın hemen ardından gelen yazımı bazı monitörler reddeder
// Writes via VCP feature code first, falling back to high-level DXVA2 on failure. DDC/CI wants a pause between
// commands: some monitors refuse a write that comes straight after a reply
fn write_in_steps(steps: &mut impl WriteSteps, percent: u8) -> bool {
    let max = steps.vcp_max().filter(|max| *max > 0).unwrap_or(DEFAULT_VCP_MAX);
    steps.pause();
    if steps.set_vcp(scale_percent_to_range(percent, 0, max)) {
        return true;
    }
    steps.pause();
    let Some(target) = high_level_target(steps.high_level_range(), percent) else {
        return false;
    };
    steps.pause();
    steps.set_high_level(target)
}

pub(crate) fn write_handle_feature(
    handle: HANDLE,
    feature: DdcFeature,
    percent: u8,
    gap: Duration,
    label: &str,
) -> Result<(), AppError> {
    if write_in_steps(&mut HandleSteps { handle, feature, gap }, percent) {
        return Ok(());
    }
    // SAFETY: Reads the calling thread's last error right after the failed call.
    let code = unsafe { GetLastError() }.0;
    Err(AppError::BrightnessWrite {
        monitor: label.to_string(),
        reason: format!("both VCP 0x{:02X} and high-level write failed, error 0x{code:08X}", feature.vcp_code()),
    })
}

#[cfg(test)]
mod tests {
    use super::{high_level_target, write_in_steps, WriteSteps};

    #[test]
    fn degenerate_range_never_writes_the_minimum() {
        assert_eq!(high_level_target(Some((0, 0)), 30), None, "a 0..0 range must not turn 30% into 0");
        assert_eq!(high_level_target(Some((5, 5)), 30), None);
        assert_eq!(high_level_target(Some((0, 100)), 30), Some(30));
        assert_eq!(high_level_target(None, 30), Some(30));
    }

    // Yanıttan hemen sonra gelen komutu reddeden monitör / A monitor that refuses a command straight after another one
    #[derive(Default)]
    struct NeedsGap {
        busy: bool,
        vcp_write_broken: bool,
        level: Option<u32>,
    }

    impl NeedsGap {
        fn accepts(&mut self) -> bool {
            !std::mem::replace(&mut self.busy, true)
        }
    }

    impl WriteSteps for NeedsGap {
        fn vcp_max(&mut self) -> Option<u32> {
            self.accepts().then_some(200)
        }

        fn set_vcp(&mut self, target: u32) -> bool {
            let ok = self.accepts() && !self.vcp_write_broken;
            if ok {
                self.level = Some(target);
            }
            ok
        }

        fn high_level_range(&mut self) -> Option<(u32, u32)> {
            self.accepts().then_some((0, 50))
        }

        fn set_high_level(&mut self, target: u32) -> bool {
            let ok = self.accepts();
            if ok {
                self.level = Some(target);
            }
            ok
        }

        fn pause(&mut self) {
            self.busy = false;
        }
    }

    #[test]
    fn a_monitor_that_needs_a_gap_after_a_reply_takes_the_write() {
        let mut monitor = NeedsGap::default();
        assert!(write_in_steps(&mut monitor, 85));
        assert_eq!(monitor.level, Some(170));
    }

    #[test]
    fn the_high_level_fallback_keeps_the_gap_too() {
        let mut monitor = NeedsGap { vcp_write_broken: true, ..NeedsGap::default() };
        assert!(write_in_steps(&mut monitor, 80));
        assert_eq!(monitor.level, Some(40));
    }
}

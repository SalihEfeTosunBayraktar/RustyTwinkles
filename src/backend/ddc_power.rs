use windows::Win32::Devices::Display::{GetVCPFeatureAndVCPFeatureReply, SetVCPFeature};
use windows::Win32::Foundation::{GetLastError, ERROR_GRAPHICS_DDCCI_VCP_NOT_SUPPORTED, HANDLE};

use crate::model::AppError;

// MCCS güç modu: 01 açık, 02 bekleme, 03 askı, 04 kapalı, 05 "güç düğmesiyle kapat" (yalnız yazılır)
// MCCS power mode: 01 on, 02 standby, 03 suspend, 04 off, 05 "power button off" (write only)
// 05 kullanılmaz: çoğu monitör ardından DDC/CI dinlemez / 05 is never used: many monitors stop listening after it
const VCP_CODE_POWER_MODE: u8 = 0xD6;
const POWER_MODE_ON: u32 = 0x01;
const POWER_MODE_OFF: u32 = 0x04;
const POWER_MODE_LOWEST_STATE: u32 = 0x05;

// Güç modu bir yüzde değildir; ham değer ölçeklenmeden yazılır / Not a percentage: the raw value is written unscaled
pub(crate) fn write_power_mode(on: bool, write: impl FnOnce(u8, u32) -> bool) -> bool {
    write(
        VCP_CODE_POWER_MODE,
        if on { POWER_MODE_ON } else { POWER_MODE_OFF },
    )
}

// 02..05 ekranın açık olmadığını söyler; bilinmeyen değerler "açık" sayılır / 02..05 say the display is not on; unknown values count as on
fn is_off_value(value: u32) -> bool {
    (POWER_MODE_ON + 1..=POWER_MODE_LOWEST_STATE).contains(&value)
}

fn read_power_mode(handle: HANDLE) -> Option<u32> {
    let mut current = 0u32;
    // SAFETY: Handle is owned by PhysicalMonitorsGuard for the duration of this call.
    let ok = unsafe {
        GetVCPFeatureAndVCPFeatureReply(handle, VCP_CODE_POWER_MODE, None, &mut current, None)
    };
    (ok != 0).then_some(current & 0xFF)
}

pub(crate) fn reads_off(handle: HANDLE) -> bool {
    read_power_mode(handle).is_some_and(is_off_value)
}

// Yalnız monitör açıkça "bu VCP kodu yok" derse true; okuma hatası kanıt sayılmaz
// True only when the monitor explicitly answers that it has no such VCP code; a failed read proves nothing
pub(crate) fn lacks_power_mode(handle: HANDLE) -> bool {
    // SAFETY: Reads the calling thread's last error right after the failed call.
    read_power_mode(handle).is_none()
        && unsafe { GetLastError() }.0 == ERROR_GRAPHICS_DDCCI_VCP_NOT_SUPPORTED.0 as u32
}

// Yüksek seviye DXVA2 yedeği yoktur / There is no high-level DXVA2 fallback for power
pub(crate) fn write_handle_power(handle: HANDLE, on: bool, label: &str) -> Result<(), AppError> {
    // SAFETY: Live physical monitor handle from PhysicalMonitorsGuard.
    if write_power_mode(on, |code, value| unsafe {
        SetVCPFeature(handle, code, value) != 0
    }) {
        return Ok(());
    }
    Err(AppError::PowerSwitch {
        monitor: label.to_string(),
        reason: "VCP 0xD6 write failed".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(on: bool) -> (u8, u32) {
        let mut seen = None;
        assert!(write_power_mode(on, |code, value| {
            seen = Some((code, value));
            true
        }));
        seen.unwrap()
    }

    #[test]
    fn power_is_written_as_raw_mccs_values() {
        assert_eq!(written(true), (0xD6, 0x01));
        assert_eq!(written(false), (0xD6, 0x04));
    }

    #[test]
    fn a_failed_write_is_reported() {
        assert!(!write_power_mode(false, |_, _| false));
    }

    #[test]
    fn only_the_defined_low_power_values_count_as_off() {
        for off in [2, 3, 4, 5] {
            assert!(is_off_value(off));
        }
        for on in [0, 1, 6, 0xFF] {
            assert!(!is_off_value(on));
        }
    }
}

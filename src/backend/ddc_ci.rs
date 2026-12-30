use std::collections::HashSet;
use std::thread;
use std::time::Duration;

use windows::Win32::Devices::Display::PHYSICAL_MONITOR;
use windows::Win32::Foundation::HANDLE;

use crate::backend::ddc_handles::{
    enumerate_hmonitors, find_hmonitor_by_gdi, PhysicalMonitorsGuard,
};
use crate::backend::ddc_helpers::{compute_backoff_delay_ms, retry_with_backoff, MonitorRateLimiter};
use crate::backend::ddc_power::{lacks_power_mode, reads_off, write_handle_power};
use crate::backend::ddc_reading::{ReadingMemory, Reread};
use crate::backend::ddc_vcp::{read_handle_feature, write_handle_feature, DdcFeature};
use crate::backend::display_config::utf16_slice_to_string;
use crate::config::TimingConfig;
use crate::model::{AppError, PERCENT_MAX};

// Keşfedilen bir DDC/CI harici monitör örneği / Discovered external DDC/CI monitor sample
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdcMonitorSample {
    pub gdi_device_name: String,
    pub description: String,
    pub brightness: u8,
    pub contrast: Option<u8>,
}

// Dahili panelleri atlayarak tüm DDC/CI destekli harici monitörleri yoklar
// Probes all DDC/CI-capable external monitors while skipping known internal GDI devices
pub(crate) fn probe_ddc_monitors(
    skip_gdi_names: &HashSet<String>,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Vec<DdcMonitorSample> {
    let mut results = Vec::new();
    for entry in enumerate_hmonitors() {
        let gdi_upper = entry.gdi_device_name.to_ascii_uppercase();
        if skip_gdi_names.contains(&gdi_upper) {
            continue;
        }
        if let Ok((description, brightness, contrast)) =
            probe_hmonitor_with_retry(&entry.gdi_device_name, timing, limiter, memory)
        {
            results.push(DdcMonitorSample {
                gdi_device_name: entry.gdi_device_name,
                description,
                brightness,
                contrast,
            });
        }
    }
    results
}

pub(crate) fn read_ddc_brightness(
    gdi_device_name: &str,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<u8, AppError> {
    read_ddc_feature(gdi_device_name, DdcFeature::Brightness, timing, limiter, memory)
}

pub(crate) fn write_ddc_brightness(
    gdi_device_name: &str,
    percent: u8,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<(), AppError> {
    write_ddc_feature(gdi_device_name, DdcFeature::Brightness, percent, timing, limiter, memory)
}

pub(crate) fn read_ddc_contrast(
    gdi_device_name: &str,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<Option<u8>, AppError> {
    Ok(read_ddc_feature(gdi_device_name, DdcFeature::Contrast, timing, limiter, memory).ok())
}

pub(crate) fn write_ddc_contrast(
    gdi_device_name: &str,
    percent: u8,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<(), AppError> {
    write_ddc_feature(gdi_device_name, DdcFeature::Contrast, percent, timing, limiter, memory)
}

pub(crate) fn write_ddc_power(
    gdi_device_name: &str,
    on: bool,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
) -> Result<(), AppError> {
    // Kapatmadan önce monitör güç modunu reddediyor mu bakılır; açarken okuma yapılmaz (yanıt vermeyebilir)
    // Before switching off, check the monitor does not reject power mode; switching on reads nothing (it may not answer)
    if !on {
        let lacks = with_physical_handle(gdi_device_name, limiter, false, |phys| Ok(lacks_power_mode(phys.hPhysicalMonitor)))?;
        limiter.finished(gdi_device_name);
        if lacks {
            return Err(AppError::PowerUnsupported { monitor: gdi_device_name.to_string() });
        }
    }
    retry_with_backoff(timing.ddc_retry_count, timing.ddc_retry_base_ms, |_| {
        with_physical_handle(gdi_device_name, limiter, true, |phys| {
            write_handle_power(phys.hPhysicalMonitor, on, gdi_device_name)
        })
    })
}

pub(crate) fn ddc_reads_off(gdi_device_name: &str, limiter: &MonitorRateLimiter) -> bool {
    with_physical_handle(gdi_device_name, limiter, false, |phys| Ok(reads_off(phys.hPhysicalMonitor))).unwrap_or(false)
}

fn probe_hmonitor_with_retry(
    gdi_device_name: &str,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<(String, u8, Option<u8>), AppError> {
    retry_with_backoff(timing.ddc_retry_count, timing.ddc_retry_base_ms, |_| {
        with_physical_handle(gdi_device_name, limiter, false, |phys| {
            let desc_buf = phys.szPhysicalMonitorDescription;
            let desc = utf16_slice_to_string(&desc_buf);
            let read = |feature| read_settled(phys.hPhysicalMonitor, feature, gdi_device_name, timing, limiter, memory);
            let brightness = read(DdcFeature::Brightness)?;
            // Kontrast desteği opsiyoneldir; başarısız olursa keşfi asla bozmaz
            // Contrast support is optional and must never fail monitor discovery
            limiter.wait_turn(gdi_device_name);
            let contrast = read(DdcFeature::Contrast).ok();
            Ok((desc, brightness, contrast))
        })
    })
}

fn read_ddc_feature(
    gdi_device_name: &str,
    feature: DdcFeature,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<u8, AppError> {
    retry_with_backoff(timing.ddc_retry_count, timing.ddc_retry_base_ms, |_| {
        with_physical_handle(gdi_device_name, limiter, false, |phys| {
            read_settled(phys.hPhysicalMonitor, feature, gdi_device_name, timing, limiter, memory)
        })
    })
}

fn write_ddc_feature(
    gdi_device_name: &str,
    feature: DdcFeature,
    percent: u8,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<(), AppError> {
    let clamped = percent.min(PERCENT_MAX);
    retry_with_backoff(timing.ddc_retry_count, timing.ddc_retry_base_ms, |attempt| {
        // Her denemede komutlar arası bekleme uzar / Each retry leaves a longer gap between commands
        let gap = Duration::from_millis(compute_backoff_delay_ms(timing.ddc_min_interval_ms, attempt));
        with_physical_handle(gdi_device_name, limiter, true, |phys| {
            write_handle_feature(phys.hPhysicalMonitor, feature, clamped, gap, gdi_device_name)?;
            let mut reader = HandleReader { handle: phys.hPhysicalMonitor, feature, gdi: gdi_device_name, timing, limiter };
            memory.wrote(gdi_device_name, feature, clamped, &mut reader);
            Ok(())
        })
    })
}

// Açık tanıtıcı üzerinden okur ve yanıtı bilinen değerle uzlaştırır / Reads over the open handle and settles the reply against the known value
fn read_settled(
    handle: HANDLE,
    feature: DdcFeature,
    gdi: &str,
    timing: &TimingConfig,
    limiter: &MonitorRateLimiter,
    memory: &ReadingMemory,
) -> Result<u8, AppError> {
    let first = read_handle_feature(handle, feature, gdi);
    limiter.finished(gdi);
    Ok(memory.settle(gdi, feature, first?, &mut HandleReader { handle, feature, gdi, timing, limiter }))
}

struct HandleReader<'a> {
    handle: HANDLE,
    feature: DdcFeature,
    gdi: &'a str,
    timing: &'a TimingConfig,
    limiter: &'a MonitorRateLimiter,
}

impl Reread for HandleReader<'_> {
    // Monitöre toparlanma süresi tanıyıp yeniden okur / Gives the monitor time to recover, then reads again
    fn again(&mut self) -> Option<u8> {
        thread::sleep(Duration::from_millis(self.timing.ddc_retry_base_ms));
        let value = read_handle_feature(self.handle, self.feature, self.gdi).ok();
        self.limiter.finished(self.gdi);
        value
    }

    fn high_level(&mut self) -> Option<u8> {
        self.limiter.wait_turn(self.gdi);
        let value = self.feature.read_high_level(self.handle);
        self.limiter.finished(self.gdi);
        value
    }
}

pub(crate) fn with_physical_handle<T>(
    gdi_device_name: &str,
    limiter: &MonitorRateLimiter,
    is_write: bool,
    f: impl FnOnce(&PHYSICAL_MONITOR) -> Result<T, AppError>,
) -> Result<T, AppError> {
    limiter.wait_turn(gdi_device_name);
    let make_err = |reason: &str| {
        if is_write {
            AppError::BrightnessWrite { monitor: gdi_device_name.to_string(), reason: reason.to_string() }
        } else {
            AppError::BrightnessRead { monitor: gdi_device_name.to_string(), reason: reason.to_string() }
        }
    };
    let hmonitor = find_hmonitor_by_gdi(gdi_device_name).ok_or_else(|| make_err("matching HMONITOR not found"))?;
    let guard = PhysicalMonitorsGuard::open(hmonitor)?;
    let phys = guard.first().ok_or_else(|| make_err("no physical monitor handle available"))?;
    f(phys)
}

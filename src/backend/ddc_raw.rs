use std::collections::HashSet;
use std::fmt::Write as _;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{GetLastError, HANDLE};

use crate::backend::ddc_ci::with_physical_handle;
use crate::backend::ddc_handles::enumerate_hmonitors;
use crate::backend::ddc_helpers::MonitorRateLimiter;
use crate::backend::ddc_vcp::{read_vcp_raw, DdcFeature};
use crate::config::TimingConfig;

// Parlaklık okuma sayısı; ardından kontrast ve hemen arkasından yine parlaklık okunur
// Brightness reads in a row; then contrast, and brightness again straight after it
const READS_IN_A_ROW: usize = 5;

// --probe için ham DDC/CI yanıtları: yalnız okur; ad, seri no veya kimlik yazmaz
// Raw DDC/CI replies for --probe: reads only; prints no names, serials or ids
pub(crate) fn raw_report(skip_gdi_names: &HashSet<String>, timing: &TimingConfig, limiter: &MonitorRateLimiter) -> String {
    let mut out = String::from("raw DDC/CI replies (read only)\n");
    for entry in enumerate_hmonitors() {
        let gdi = &entry.gdi_device_name;
        if skip_gdi_names.contains(&gdi.to_ascii_uppercase()) {
            continue;
        }
        let _ = writeln!(out, "{gdi}");
        let read = with_physical_handle(gdi, limiter, false, |phys| {
            let pause = Duration::from_millis(timing.ddc_retry_base_ms);
            let handle = phys.hPhysicalMonitor;
            for _ in 0..READS_IN_A_ROW {
                out.push_str(&vcp_line(handle, DdcFeature::Brightness));
                thread::sleep(pause);
            }
            out.push_str(&vcp_line(handle, DdcFeature::Contrast));
            out.push_str(&vcp_line(handle, DdcFeature::Brightness));
            thread::sleep(pause);
            out.push_str(&high_level_line(handle));
            Ok(())
        });
        if read.is_err() {
            out.push_str("  no physical monitor handle\n");
        }
    }
    out
}

fn vcp_line(handle: HANDLE, feature: DdcFeature) -> String {
    let start = Instant::now();
    let reply = read_vcp_raw(handle, feature);
    format!("  VCP 0x{:02X}: {}\n", feature.vcp_code(), outcome(reply.map(|(cur, max)| format!("current={cur} max={max}")), start))
}

fn high_level_line(handle: HANDLE) -> String {
    let start = Instant::now();
    let reply = DdcFeature::Brightness.read_high_level_raw(handle);
    format!("  high-level: {}\n", outcome(reply.map(|(min, cur, max)| format!("min={min} current={cur} max={max}")), start))
}

fn outcome(reply: Option<String>, start: Instant) -> String {
    // SAFETY: Reads the calling thread's last error right after the failed call.
    let text = reply.unwrap_or_else(|| format!("failed, error 0x{:08X}", unsafe { GetLastError() }.0));
    format!("{text} ({} ms)", start.elapsed().as_millis())
}

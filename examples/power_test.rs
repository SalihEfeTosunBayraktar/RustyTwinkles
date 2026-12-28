//! Stand-alone check for GitHub issue 2: does a monitor obey "off" and, once off, still obey "on" (VCP 0xD6)?
//! Works with a single display: it switches the screen back on by itself. `--read` only reads and never writes.
use std::fmt::Write as _;
use std::io::{stdin, stdout, Write as _};
use std::time::{Duration, Instant};

use windows::Win32::Devices::Display::{
    CapabilitiesRequestAndCapabilitiesReply, DestroyPhysicalMonitor, GetCapabilitiesStringLength,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
    GetVCPFeatureAndVCPFeatureReply, SetVCPFeature, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

const POWER: u8 = 0xD6;
const BRIGHTNESS: u8 = 0x10;
const ON: u32 = 0x01;
const OFF: u32 = 0x04;
const OFF_TIME: Duration = Duration::from_secs(5);
const WAKE_LIMIT: Duration = Duration::from_secs(20);

unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the Vec passed by `with_monitors`, alive for the whole enumeration.
    unsafe { (*(list.0 as *mut Vec<HMONITOR>)).push(monitor) };
    true.into()
}

/// Opens fresh handles for every call: a monitor that was off can come back under a new one.
fn with_monitors<T>(mut each: impl FnMut(HANDLE) -> T) -> Vec<T> {
    let mut screens: Vec<HMONITOR> = Vec::new();
    let mut results = Vec::new();
    // SAFETY: the handles are used and destroyed inside this function only.
    unsafe {
        let list = LPARAM(&mut screens as *mut Vec<HMONITOR> as isize);
        let _ = EnumDisplayMonitors(None, None, Some(collect), list);
        for screen in screens {
            let mut count = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(screen, &mut count).is_err() {
                continue;
            }
            let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(screen, &mut physical).is_err() {
                continue;
            }
            for monitor in physical {
                results.push(each(monitor.hPhysicalMonitor));
                let _ = DestroyPhysicalMonitor(monitor.hPhysicalMonitor);
            }
        }
    }
    results
}

fn read(handle: HANDLE, code: u8) -> Option<u32> {
    let (mut current, mut max) = (0, 0);
    // SAFETY: live handle from `with_monitors`.
    let ok = unsafe { GetVCPFeatureAndVCPFeatureReply(handle, code, None, &mut current, Some(&mut max)) };
    // Only the low byte counts; some monitors leave garbage in the high one.
    (ok != 0).then_some(current & 0xFF)
}

fn write(handle: HANDLE, value: u32) -> bool {
    // SAFETY: live handle from `with_monitors`.
    unsafe { SetVCPFeature(handle, POWER, value) != 0 }
}

/// The capability string names the model and lists the supported power values.
fn capabilities(handle: HANDLE) -> String {
    let mut length = 0;
    // SAFETY: the buffer has the length the monitor reported.
    unsafe {
        if GetCapabilitiesStringLength(handle, &mut length) == 0 || length == 0 {
            return "okunamadı".into();
        }
        let mut text = vec![0u8; length as usize];
        if CapabilitiesRequestAndCapabilitiesReply(handle, &mut text) == 0 {
            return "okunamadı".into();
        }
        String::from_utf8_lossy(&text).trim_end_matches('\0').to_string()
    }
}

fn ask(question: &str) -> String {
    print!("{question}");
    let _ = stdout().flush();
    let mut answer = String::new();
    let _ = stdin().read_line(&mut answer);
    answer.trim().to_string()
}

fn main() {
    let read_only = std::env::args().any(|a| a == "--read");
    let mut report = String::from("RustyTwinkles ekran aç/kapa denemesi\n");

    println!("Monitör okunuyor, birkaç saniye sürebilir...\n");
    let found = with_monitors(|h| (read(h, BRIGHTNESS), read(h, POWER), capabilities(h)));
    for (i, (brightness, power, caps)) in found.iter().enumerate() {
        let _ = writeln!(report, "Ekran {}: parlaklık {brightness:?}, güç {power:?}\n  {caps}", i + 1);
    }
    let answers = found.iter().any(|(b, p, _)| b.is_some() || p.is_some());

    if !answers {
        let _ = writeln!(report, "SONUÇ: monitör DDC/CI komutlarına cevap vermiyor, ekran kapatılmadı.");
        println!("Bu monitör bilgisayardan gelen komutlara cevap vermiyor.");
        println!("Monitörün kendi menüsünde \"DDC/CI\" ayarı varsa aç ve tekrar dene.\n");
    } else if !read_only {
        println!("Şimdi ekran KAPANACAK ve 5 saniye sonra kendiliğinden AÇILMALI.");
        println!("30 saniye içinde açılmazsa monitörün kendi güç düğmesine bas.\n");
        ask("Başlatmak için Enter'a bas (vazgeçmek için pencereyi kapat): ");
        run(&mut report);
        let _ = writeln!(report, "Ekran karardı mı: {}", ask("\nEkran karardı mı? (evet/hayır): "));
        let _ = writeln!(report, "Kendiliğinden açıldı mı: {}", ask("Düğmeye basmadan geri açıldı mı? (evet/hayır): "));
        let _ = writeln!(report, "Monitör modeli: {}", ask("Monitörün markası ve modeli (biliyorsan): "));
    }

    println!("\n----------------------------------------\n{report}----------------------------------------");
    let saved = std::env::current_exe().ok().and_then(|exe| {
        let path = exe.with_file_name("ekran-testi-sonuc.txt");
        std::fs::write(&path, &report).ok().map(|()| path)
    });
    match saved {
        Some(path) => println!("Sonuç kaydedildi: {}", path.display()),
        None => println!("Sonuç dosyaya yazılamadı, bu pencerenin ekran görüntüsünü al."),
    }
    if !read_only {
        ask("Kapatmak için Enter'a bas: ");
    }
}

fn run(report: &mut String) {
    let off = with_monitors(|h| write(h, OFF));
    let _ = writeln!(report, "Kapat komutu kabul edildi mi: {off:?}");
    std::thread::sleep(OFF_TIME);
    let _ = writeln!(report, "Kapalıyken güç değeri: {:?}", with_monitors(|h| read(h, POWER)));

    let start = Instant::now();
    let mut tries = 0;
    let mut woke = false;
    while start.elapsed() < WAKE_LIMIT && !woke {
        tries += 1;
        // Some monitors accept the write and stay off, so the value is read back as well.
        let accepted = with_monitors(|h| write(h, ON));
        std::thread::sleep(Duration::from_secs(1));
        let state = with_monitors(|h| read(h, POWER));
        let _ = writeln!(report, "Aç komutu {tries}: kabul {accepted:?}, güç değeri {state:?}");
        woke = accepted.contains(&true) && state.contains(&Some(ON));
    }
    let _ = writeln!(report, "SONUÇ: {}", if woke { "monitör açık olduğunu bildiriyor" } else { "monitör açıldığını bildirmedi" });
}

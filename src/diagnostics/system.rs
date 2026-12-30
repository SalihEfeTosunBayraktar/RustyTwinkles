use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::core::{w, PCWSTR};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

use crate::backend::display_config::utf16_slice_to_string;

const WINDOWS_VERSION_KEY: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
const UNKNOWN: &str = "?";

// Örn. "25H2, build 26300.1234" / E.g. "25H2, build 26300.1234"
pub(super) fn windows_version() -> String {
    let text = |name| read_text(name).unwrap_or_else(|| UNKNOWN.to_string());
    let revision = read_number(w!("UBR")).map_or_else(|| UNKNOWN.to_string(), |n| n.to_string());
    format!("{}, build {}.{revision}", text(w!("DisplayVersion")), text(w!("CurrentBuildNumber")))
}

fn read_text(name: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 64];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    // SAFETY: Static NUL-terminated names; the buffer and its byte size belong together.
    let status = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, WINDOWS_VERSION_KEY, name, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size))
    };
    status.is_ok().then(|| utf16_slice_to_string(&buffer))
}

fn read_number(name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: Static NUL-terminated names; the output is exactly one DWORD.
    let status = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, WINDOWS_VERSION_KEY, name, RRF_RT_REG_DWORD, None, Some(std::ptr::from_mut(&mut value).cast()), Some(&mut size))
    };
    status.is_ok().then_some(value)
}

// Kullanıcının İndirilenler klasörü; dosyayı oradan kolayca bulup ekler
// The user's Downloads folder, where the file is easy to find and attach
pub fn default_report_dir() -> Option<PathBuf> {
    // SAFETY: The returned string is copied, then freed as the API requires.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0.cast()));
        path
    }
}

// Klasörü dosya seçili olarak açar / Opens the folder with the file selected
pub fn reveal_in_explorer(path: &Path) {
    if let Err(err) = Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn() {
        tracing::warn!(error = %err, "could not show the report in Explorer");
    }
}

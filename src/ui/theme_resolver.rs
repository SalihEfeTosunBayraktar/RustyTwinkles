use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    REG_DWORD, REG_VALUE_TYPE,
};
use windows::Win32::Graphics::Gdi::{GetSysColor, COLOR_WINDOW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::config::{ThemeConfig, ThemePalette};
use crate::model::ThemeMode;

// Windows kişiselleştirme kayıt defteri yol ve değer adları
// Windows Personalize registry path and value names
const PERSONALIZE_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const APPS_LIGHT_VALUE: &str = "AppsUseLightTheme";
const SYSTEM_LIGHT_VALUE: &str = "SystemUsesLightTheme";

// Çözümlenmiş somut tema / Resolved concrete theme
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl ResolvedTheme {
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

// Kullanıcı tercihini ve sistem ayarını tek bir somut temaya indirger
// Resolves user theme preference and OS setting into a single concrete theme
pub fn resolve_theme(mode: ThemeMode, system_apps_light: bool) -> ResolvedTheme {
    match mode {
        ThemeMode::Light => ResolvedTheme::Light,
        ThemeMode::Dark => ResolvedTheme::Dark,
        ThemeMode::System => {
            if system_apps_light {
                ResolvedTheme::Light
            } else {
                ResolvedTheme::Dark
            }
        }
    }
}

pub fn select_palette(theme: &ThemeConfig, resolved: ResolvedTheme) -> &ThemePalette {
    match resolved {
        ResolvedTheme::Light => &theme.light,
        ResolvedTheme::Dark => &theme.dark,
    }
}

// Windows uygulama temasının açık olup olmadığını okur (okunamazsa koyu varsayar)
// Reads whether Windows apps use light theme (defaults to dark if unavailable)
pub fn read_windows_apps_light_theme() -> bool {
    read_personalize_dword(APPS_LIGHT_VALUE).is_some_and(|val| val != 0)
}

// Görev çubuğunun zemini açık mı (tepsi simgesinin rengi bundan seçilir)
// Whether the taskbar background is light (the tray icon color follows it)
pub fn read_taskbar_light() -> bool {
    let system_light = read_personalize_dword(SYSTEM_LIGHT_VALUE).is_some_and(|val| val != 0);
    taskbar_light(system_light, high_contrast_background())
}

// Karşıt temalar SystemUsesLightTheme değerini değiştirmez; zemin rengi pencere renginden bilinir
// Contrast themes leave SystemUsesLightTheme as it was; their background is the window color
fn taskbar_light(system_light: bool, contrast_background: Option<u32>) -> bool {
    contrast_background.map_or(system_light, |bgr| {
        let sum: u32 = [bgr & 0xFF, (bgr >> 8) & 0xFF, (bgr >> 16) & 0xFF].iter().sum();
        sum > 3 * 0x7F
    })
}

// Yüksek karşıtlık açıksa pencere zemini (0x00BBGGRR) / The window background (0x00BBGGRR) while high contrast is on
pub(crate) fn high_contrast_background() -> Option<u32> {
    let size = std::mem::size_of::<HIGHCONTRASTW>() as u32;
    let mut info = HIGHCONTRASTW { cbSize: size, ..Default::default() };
    // SAFETY: SPI_GETHIGHCONTRAST fills the given HIGHCONTRASTW; GetSysColor is a plain query.
    unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, Some(std::ptr::from_mut(&mut info).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
        info.dwFlags.contains(HCF_HIGHCONTRASTON).then(|| GetSysColor(COLOR_WINDOW))
    }
}

fn read_personalize_dword(value_name: &str) -> Option<u32> {
    let subkey = to_wide_null(PERSONALIZE_SUBKEY);
    let mut handle = HKEY::default();
    // SAFETY: subkey is NUL-terminated UTF-16 and handle is a valid out-pointer.
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_QUERY_VALUE,
            &mut handle,
        )
    };
    if open_status != ERROR_SUCCESS {
        return None;
    }

    let result = query_dword_value(handle, value_name);
    // SAFETY: handle was successfully opened by RegOpenKeyExW above.
    unsafe {
        let _ = RegCloseKey(handle);
    }
    result
}

fn query_dword_value(handle: HKEY, value_name: &str) -> Option<u32> {
    let wide_name = to_wide_null(value_name);
    let mut data: u32 = 0;
    let mut data_size = std::mem::size_of::<u32>() as u32;
    let mut reg_type = REG_VALUE_TYPE::default();
    // SAFETY: Buffers are valid for data_size bytes and wide_name is NUL-terminated UTF-16.
    let status = unsafe {
        RegQueryValueExW(
            handle,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut reg_type),
            Some((&mut data as *mut u32).cast::<u8>()),
            Some(&mut data_size),
        )
    };
    if status == ERROR_SUCCESS && reg_type == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMBEDDED_THEME_TOML: &str = include_str!("../../config/theme.toml");

    #[test]
    fn resolve_theme_respects_explicit_and_system_modes() {
        assert_eq!(resolve_theme(ThemeMode::Light, false), ResolvedTheme::Light);
        assert_eq!(resolve_theme(ThemeMode::Dark, true), ResolvedTheme::Dark);
        assert_eq!(resolve_theme(ThemeMode::System, true), ResolvedTheme::Light);
        assert_eq!(resolve_theme(ThemeMode::System, false), ResolvedTheme::Dark);
    }

    #[test]
    fn a_dark_contrast_theme_is_dark_even_when_the_light_theme_value_is_left_over() {
        assert!(taskbar_light(true, None) && !taskbar_light(false, None));
        assert!(!taskbar_light(true, Some(0x0000_0000)));
        assert!(!taskbar_light(true, Some(0x0020_2020)));
        assert!(taskbar_light(false, Some(0x00FF_FFFF)));
    }

    #[test]
    fn select_palette_picks_matching_theme_palette() {
        let theme = ThemeConfig::from_toml_str(EMBEDDED_THEME_TOML).unwrap();
        assert_eq!(
            select_palette(&theme, ResolvedTheme::Light).surface,
            theme.light.surface
        );
        assert_eq!(
            select_palette(&theme, ResolvedTheme::Dark).surface,
            theme.dark.surface
        );
    }
}

use std::path::Path;
use std::time::Instant;

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::Graphics::Gdi::{BitBlt, GetDC, ReleaseDC, SRCCOPY};
use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, DestroyWindow, ShowWindow, SW_SHOWNOACTIVATE};

use crate::config::{ConfigBundle, SettingsPalette, ThemePalette};
use crate::model::Language;
use crate::ui::osd_render::OsdBitmap;
use crate::ui::settings_window::evidence_tests::write_png;
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::renderer::{SwRenderer, SwTheme};
use crate::ui::settings_window::rule_icons::RuleIcons;
use crate::ui::settings_window::state::{Env, SwState};
use crate::ui::settings_window::window_create::apply_mica;
use crate::ui::window_win32::create_flyout_hwnd;

// Pencere ekrana sığmalı: taşan kısım kendi yüzeyi yerine ekranı okur
// The window must fit the screen: a part beyond it reads the screen instead of its own surface
const DPI: f32 = 96.0;
const FRAMES: u32 = 30;
// Kenar yumuşatma farkı için kanal başına pay / Per-channel allowance for antialiasing differences
const MAX_CHANNEL_DIFF: u32 = 24;
const MAX_DIFFERENT_SHARE: f64 = 0.001;

unsafe extern "system" fn def_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

struct Shown {
    pixels: Vec<u32>,
    size: (u32, u32),
    frame_ms: f64,
}

// Gizlenmiş (cloaked) Mica pencereye gerçek sayfayı çizer ve yüzeyi alfa ile geri okur
// Draws a real page into a cloaked Mica window and reads the surface back with its alpha
fn present(b: &ConfigBundle, page: usize, (pal, surfaces): (&ThemePalette, &SettingsPalette), dark: bool, gpu: bool) -> Shown {
    let cfg = &b.app.settings_window;
    let size = ((cfg.default_width * DPI / 96.0) as u32, (cfg.default_height * DPI / 96.0) as u32);
    let hwnd = create_flyout_hwnd("RustyTwinklesQ51Probe", "q51", Some(def_proc), size.0 as i32, size.1 as i32).unwrap();
    // SAFETY: Our own window, cloaked before it is shown (never on screen) and never activated.
    unsafe {
        let cloak = BOOL::from(true);
        DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, std::ptr::from_ref(&cloak).cast(), std::mem::size_of::<BOOL>() as u32).unwrap();
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    assert!(apply_mica(hwnd));
    let snap = snapshot(3);
    let locale = b.locales.for_language(Language::Tr);
    let state = SwState { page, ..Default::default() };
    let frame = state.build_frame(&Env { snapshot: &snap, app: &b.app, locale, size: (cfg.default_width, cfg.default_height) });
    let icons = RuleIcons::default();
    let theme = SwTheme {
        palette: pal, surfaces, locale, cfg, presets: &b.theme.presets, dark, icons: &icons, app_icon_size: b.app.app_profiles.icon_size,
    };
    let mut r = SwRenderer::new(&b.theme, true, gpu).unwrap();
    r.resize(size, DPI);
    r.render(hwnd, &frame, &state, &theme).unwrap();
    let start = Instant::now();
    for _ in 0..FRAMES {
        r.render(hwnd, &frame, &state, &theme).unwrap();
    }
    let frame_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES);
    let copy = OsdBitmap::create(size.0 as i32, size.1 as i32).unwrap();
    // SAFETY: Copies our own window surface into our DIB, then destroys the window.
    unsafe {
        let _ = DwmFlush();
        let dc = GetDC(hwnd);
        BitBlt(copy.hdc(), 0, 0, size.0 as i32, size.1 as i32, dc, 0, 0, SRCCOPY).unwrap();
        ReleaseDC(hwnd, dc);
        let _ = DestroyWindow(hwnd);
    }
    Shown { pixels: copy.pixels().to_vec(), size, frame_ms }
}

fn channel_diff(a: u32, b: u32) -> u32 {
    a.to_le_bytes().iter().zip(b.to_le_bytes()).map(|(x, y)| u32::from(x.abs_diff(y))).max().unwrap_or(0)
}

// Q51: yazılım hedefi Mica saydamlığını ve görünümü GPU hedefi gibi korur
// Q51: a software target keeps the Mica transparency and the look of a GPU target
#[test]
#[ignore = "creates a cloaked window"]
fn software_settings_window_looks_like_the_gpu_one() {
    let b = ConfigBundle::load_embedded().unwrap();
    let t = &b.theme;
    let modes = [("dark", (&t.dark, &t.settings_window.dark), true), ("light", (&t.light, &t.settings_window.light), false)];
    for (name, pal, dark) in modes {
        for page in 0..crate::ui::settings_window::pages::registry().len() {
            let (gpu, sw) = (present(&b, page, pal, dark, true), present(&b, page, pal, dark, false));
            let diffs: Vec<u32> = gpu.pixels.iter().zip(&sw.pixels).map(|(a, b)| channel_diff(*a, *b)).collect();
            let share = diffs.iter().filter(|d| **d > MAX_CHANNEL_DIFF).count() as f64 / diffs.len() as f64;
            let clear = |s: &Shown| s.pixels.iter().filter(|p| **p >> 24 == 0).count();
            println!(
                "{name} page {page}: frame gpu {:.2} ms, software {:.2} ms; max diff {}, over limit {:.4}%; transparent px gpu {} software {}",
                gpu.frame_ms, sw.frame_ms, diffs.iter().max().unwrap(), share * 100.0, clear(&gpu), clear(&sw)
            );
            if let Ok(dir) = std::env::var("Q51_DIR") {
                for (kind, s) in [("gpu", &gpu), ("software", &sw)] {
                    write_png(&Path::new(&dir).join(format!("q51-{name}-{page}-{kind}.png")), &(s.size.0, s.size.1, s.pixels.clone()));
                }
            }
            let clear_diff = clear(&sw).abs_diff(clear(&gpu)) as f64 / diffs.len() as f64;
            assert!(clear(&sw) > 0 && clear_diff <= MAX_DIFFERENT_SHARE, "{name} page {page}: transparency differs");
            assert!(share <= MAX_DIFFERENT_SHARE, "{name} page {page}: {share}");
        }
    }
}

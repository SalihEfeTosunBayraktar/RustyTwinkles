use std::collections::HashSet;
use std::path::Path;

use windows::Foundation::Numerics::Matrix3x2;

use crate::config::ConfigBundle;
use crate::model::{
    BrightnessLevel, Language, MonitorBackend, MonitorId, MonitorInfo, MonitorStatus, ThemeMode,
    UserSettings,
};
use crate::ui::d2d_helpers::{create_brush, fill_rounded_rect, TextFormats};
use crate::ui::layout::{compute_layout, hit_test, FlyoutLayout, RectF};
use crate::ui::power_icon::{draw_power_icon, PowerIconBrushes};
use crate::ui::renderer::{draw_frame, PaletteBrushes, RenderCtx};
use crate::ui::state::{HitTarget, UiCommand, UiInteraction, UiSnapshot};
use crate::ui::test_render::{render_offscreen_at, write_png, Pixels, EVIDENCE_DPI};
use crate::ui::tray_wheel_logic::resolve_tray_wheel_command;

fn monitor(
    name: &str,
    backend: MonitorBackend,
    is_internal: bool,
    status: MonitorStatus,
) -> MonitorInfo {
    MonitorInfo {
        id: MonitorId::new(name).unwrap(),
        name: name.to_string(),
        backend,
        status,
        brightness: BrightnessLevel::clamped(55, 0, 100),
        contrast: None,
        is_internal,
    }
}

fn snapshot(external: MonitorStatus, language: Language) -> UiSnapshot {
    let mut settings = UserSettings::with_defaults(ThemeMode::System, language);
    settings.linked = false;
    UiSnapshot {
        monitors: vec![
            monitor(
                "Laptop panel",
                MonitorBackend::Wmi,
                true,
                MonitorStatus::Online,
            ),
            monitor("H25T7", MonitorBackend::DdcCi, false, external),
        ],
        settings,
        loading: false,
        error: None,
        power: Default::default(),
    }
}

fn layout_of(snap: &UiSnapshot) -> FlyoutLayout {
    compute_layout(
        &ConfigBundle::load_embedded().unwrap().app.ui,
        snap,
        &HashSet::new(),
    )
}

#[test]
fn only_a_ddc_external_icon_is_a_switch() {
    let mut snap = snapshot(MonitorStatus::Online, Language::En);
    let layout = layout_of(&snap);
    assert!(
        layout.monitor_rows[0].power_btn.is_none(),
        "the laptop panel is not switchable"
    );
    assert!(layout.monitor_rows[1].power_btn.is_some());
    snap.power.unsupported.insert(snap.monitors[1].id.clone());
    assert!(layout_of(&snap).monitor_rows[1].power_btn.is_none());
}

#[test]
fn the_switch_is_header_button_sized_and_overlaps_neither_name_nor_slider() {
    let layout = layout_of(&snapshot(MonitorStatus::Online, Language::En));
    let row = &layout.monitor_rows[1];
    let area = row.power_btn.unwrap();
    let header = layout.header.refresh_btn.unwrap();
    assert!(area.width() >= header.width() && area.height() >= header.height());
    assert!(
        area.right <= row.name_rect.left,
        "{area:?} {:?}",
        row.name_rect
    );
    assert!(
        area.bottom <= row.slider_hit.top,
        "{area:?} {:?}",
        row.slider_hit
    );
    assert_eq!(
        hit_test(&layout, area.center_x(), area.center_y()),
        Some(HitTarget::MonitorPower(1))
    );
    assert_ne!(
        hit_test(&layout, row.name_rect.left + 1.0, row.name_rect.center_y()),
        Some(HitTarget::MonitorPower(1))
    );
}

#[test]
fn the_wheel_does_nothing_on_a_switched_off_target() {
    let snap = snapshot(MonitorStatus::PoweredOff, Language::En);
    let mut target = Some(1);
    assert!(resolve_tray_wheel_command(&snap.monitors, &mut target, None, 5).is_none());
    assert!(resolve_tray_wheel_command(&snap.monitors, &mut None, Some(1), 5).is_none());
    assert!(matches!(
        resolve_tray_wheel_command(&snap.monitors, &mut None, None, 5),
        Some(UiCommand::StepAll(5))
    ));
}

const DPI_100: f32 = 96.0;

fn render(dpi: f32, snap: &UiSnapshot, dark: bool, interaction: &UiInteraction) -> Pixels {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let palette = if dark {
        &bundle.theme.dark
    } else {
        &bundle.theme.light
    };
    let layout = layout_of(snap);
    render_offscreen_at(dpi, (layout.width, layout.height), |rt, dwrite| {
        let brushes = PaletteBrushes::new(rt, palette).unwrap();
        let formats = TextFormats::new(dwrite, &bundle.theme).unwrap();
        // SAFETY: Inside BeginDraw/EndDraw of the offscreen target.
        unsafe { rt.Clear(Some(&crate::ui::d2d_helpers::to_d2d_color(palette.surface))) };
        let ctx = RenderCtx {
            rt,
            dwrite,
            layout: &layout,
            snapshot: snap,
            interaction,
            app: &bundle.app,
            theme: &bundle.theme,
            locale: bundle.locales.for_language(snap.settings.language),
            formats: &formats,
            brushes: &brushes,
            dark,
        };
        draw_frame(&ctx);
    })
}

fn icon_pixels(px: &Pixels, area: RectF) -> Vec<u32> {
    let s = |v: f32| v as u32;
    (s(area.top)..s(area.bottom))
        .flat_map(|y| (s(area.left)..s(area.right)).map(move |x| (x, y)))
        .map(|(x, y)| px.data[(y * px.width + x) as usize])
        .collect()
}

// Parlaklık farkı: renk bilgisi olmadan da ayırt edilmeli / Luminance only: the states must differ without colour
fn luma_changes(a: &[u32], b: &[u32]) -> usize {
    let luma =
        |p: u32| (299 * ((p >> 16) & 0xFF) + 587 * ((p >> 8) & 0xFF) + 114 * (p & 0xFF)) / 1000;
    a.iter()
        .zip(b)
        .filter(|(a, b)| luma(**a).abs_diff(luma(**b)) > 40)
        .count()
}

#[test]
fn on_and_off_icons_differ_in_luminance_in_both_themes() {
    for dark in [true, false] {
        let (on, off) = (
            snapshot(MonitorStatus::Online, Language::En),
            snapshot(MonitorStatus::PoweredOff, Language::En),
        );
        let area = layout_of(&on).monitor_rows[1].power_btn.unwrap();
        let a = icon_pixels(&render(DPI_100, &on, dark, &UiInteraction::default()), area);
        let b = icon_pixels(
            &render(DPI_100, &off, dark, &UiInteraction::default()),
            area,
        );
        let changed = luma_changes(&a, &b);
        assert!(
            changed > a.len() / 20,
            "dark={dark}: {changed} of {}",
            a.len()
        );
    }
}

// 5 adım, iki yön (üst: açık→kapalı, alt: kapalı→açık); her yön büyütülmüş ve %100 gerçek boyutta
// 5 steps each way (top: on to off, bottom: off to on); each enlarged and at real 100 % size
fn morph_strip(dark: bool) -> Pixels {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let palette = if dark {
        &bundle.theme.dark
    } else {
        &bundle.theme.light
    };
    let steps = [0.0_f32, 0.25, 0.5, 0.75, 1.0];
    const ZOOM: f32 = 6.0;
    const CELL: f32 = 128.0;
    render_offscreen_at(DPI_100, (CELL * 5.0, 340.0), |rt, _| {
        let brushes = PaletteBrushes::new(rt, palette).unwrap();
        let surface = create_brush(rt, palette.surface).unwrap();
        // Yarı saydam yüzey tekrar boyanınca opaklaşır / Repainting the translucent surface makes it opaque
        for _ in 0..6 {
            fill_rounded_rect(
                rt,
                RectF::from_xywh(0.0, 0.0, CELL * 5.0, 340.0),
                0.0,
                &surface,
            );
        }
        let icon = PowerIconBrushes {
            on: &brushes.text_pri,
            off: &brushes.text_sec,
            background: &surface,
        };
        for (row, reverse) in [false, true].into_iter().enumerate() {
            for (i, step) in steps.iter().enumerate() {
                let p = if reverse { 1.0 - step } else { *step };
                let (x, top) = (CELL * (i as f32 + 0.5), 170.0 * row as f32);
                let zoom = Matrix3x2 {
                    M11: ZOOM,
                    M12: 0.0,
                    M21: 0.0,
                    M22: ZOOM,
                    M31: x,
                    M32: top + 65.0,
                };
                // SAFETY: Transform is restored to identity right after the enlarged icon.
                unsafe { rt.SetTransform(&zoom) };
                draw_power_icon(rt, (0.0, 0.0), p, &icon);
                unsafe { rt.SetTransform(&Matrix3x2::identity()) };
                draw_power_icon(rt, (x, top + 145.0), p, &icon);
            }
        }
    })
}

// POWER_EVIDENCE_DIR ayarlıysa ekran dışı resimler yazılır / Writes offscreen pictures when POWER_EVIDENCE_DIR is set
#[test]
fn write_power_evidence_when_requested() {
    let Ok(dir) = std::env::var("POWER_EVIDENCE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    for (theme, dark) in [("dark", true), ("light", false)] {
        for (state, status) in [
            ("on", MonitorStatus::Online),
            ("off", MonitorStatus::PoweredOff),
        ] {
            let snap = snapshot(status, Language::En);
            write_png(
                &dir.join(format!("power-{state}-{theme}.png")),
                &render(EVIDENCE_DPI, &snap, dark, &UiInteraction::default()),
            );
            write_png(
                &dir.join(format!("power-{state}-{theme}-100.png")),
                &render(DPI_100, &snap, dark, &UiInteraction::default()),
            );
        }
        let hover = UiInteraction {
            hovered: Some(HitTarget::MonitorPower(1)),
            ..Default::default()
        };
        let snap = snapshot(MonitorStatus::Online, Language::En);
        write_png(
            &dir.join(format!("power-hover-{theme}.png")),
            &render(EVIDENCE_DPI, &snap, dark, &hover),
        );
        let mut blocked = snapshot(MonitorStatus::Online, Language::En);
        blocked.power.blocked.insert(blocked.monitors[1].id.clone());
        write_png(
            &dir.join(format!("power-blocked-{theme}.png")),
            &render(EVIDENCE_DPI, &blocked, dark, &hover),
        );
        write_png(
            &dir.join(format!("power-morph-{theme}.png")),
            &morph_strip(dark),
        );
    }
}

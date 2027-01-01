// Menünün çizimi: yumuşak gölge, yuvarlak panel, SVG simgeli satırlar
// Menu drawing: soft shadow, rounded panel, rows with SVG icons
use std::collections::HashMap;

use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
};

use crate::config::{ConfigBundle, PresetsTheme, RgbaColor, SettingsPalette, ThemePalette, TrayMenuConfig};
use crate::model::AppError;
use crate::ui::d2d_helpers::{create_brush, create_text_format, fill_rounded_rect, measure_text_width};
use crate::ui::geometry::RectF;
use crate::ui::svg_path::{parse, Seg};
use crate::ui::tray_menu::model::MenuModel;

// Bir menü açıkken değişmeyen her şey / Everything that stays while one menu is open
pub struct Painter {
    pub view: TrayMenuConfig,
    pub radius: f32,
    pub(super) dwrite: IDWriteFactory,
    pub(super) format: IDWriteTextFormat,
    pub(super) icons: HashMap<String, Vec<Seg>>,
    pub(super) palette: ThemePalette,
    pub(super) surfaces: SettingsPalette,
    pub(super) presets: PresetsTheme,
    pub(super) dark: bool,
}

// Kare başına fırçalar / Brushes of one frame
pub(super) struct Brushes {
    pub surface: ID2D1SolidColorBrush,
    pub border: ID2D1SolidColorBrush,
    pub hover: ID2D1SolidColorBrush,
    pub text: ID2D1SolidColorBrush,
    pub quiet: ID2D1SolidColorBrush,
    pub accent: ID2D1SolidColorBrush,
    pub scrollbar: ID2D1SolidColorBrush,
}

impl Painter {
    pub fn new(config: &ConfigBundle, dark: bool) -> Result<Self, AppError> {
        let theme = &config.theme;
        // SAFETY: Creates a shared DirectWrite factory.
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .map_err(|err| AppError::Ui(format!("DWriteCreateFactory failed: {err}")))?;
        let format = create_text_format(&dwrite, &theme.font_family, theme.font_sizes.body, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
        trim_with_ellipsis(&dwrite, &format);
        let view = config.app.tray_menu.clone();
        let icons = view.icons.iter().map(|(key, d)| (key.clone(), parse(d))).collect();
        let (palette, surfaces) = if dark { (&theme.dark, &theme.settings_window.dark) } else { (&theme.light, &theme.settings_window.light) };
        let (palette, surfaces) = (palette.clone(), surfaces.clone());
        Ok(Self { view, radius: config.app.ui.corner_radius as f32, dwrite, format, icons, palette, surfaces, presets: theme.presets.clone(), dark })
    }

    pub fn widest(&self, model_rows: &[crate::ui::tray_menu::model::Row]) -> f32 {
        model_rows.iter().map(|r| measure_text_width(&self.dwrite, &r.label, &self.format)).fold(0.0, f32::max)
    }

    pub(super) fn brushes(&self, rt: &ID2D1RenderTarget) -> Result<Brushes, AppError> {
        let p = &self.palette;
        Ok(Brushes {
            surface: create_brush(rt, p.surface_elevated)?,
            border: create_brush(rt, p.border)?,
            hover: create_brush(rt, self.surfaces.nav_selected)?,
            text: create_brush(rt, p.text_primary)?,
            quiet: create_brush(rt, p.text_secondary)?,
            accent: create_brush(rt, p.accent)?,
            scrollbar: create_brush(rt, self.surfaces.scrollbar)?,
        })
    }

    // Üst üste binen, giderek genişleyen soluk şekiller yumuşak bir kenar verir / Stacked, ever wider faint shapes add up to a soft edge
    pub(super) fn shadow(&self, rt: &ID2D1RenderTarget, panel: RectF) -> Result<(), AppError> {
        let v = &self.view;
        let brush = create_brush(rt, RgbaColor { r: 0.0, g: 0.0, b: 0.0, a: v.shadow_alpha })?;
        let layers = v.shadow as u32;
        for i in 1..=layers {
            let spread = i as f32 * (v.shadow - v.shadow_drop) / layers as f32;
            let size = (panel.width() + 2.0 * spread, panel.height() + 2.0 * spread);
            let rect = RectF::from_xywh(panel.left - spread, panel.top - spread + v.shadow_drop, size.0, size.1);
            fill_rounded_rect(rt, rect, self.radius + spread, &brush);
        }
        Ok(())
    }

    pub fn has_icons(&self, model: &MenuModel) -> bool {
        use crate::ui::tray_menu::model::Icon;
        let known = |icon: &Option<Icon>| !matches!(icon, Some(Icon::Menu(key)) if !self.icons.contains_key(*key));
        model.rows.iter().all(|r| known(&r.icon))
    }
}

fn trim_with_ellipsis(dwrite: &IDWriteFactory, format: &IDWriteTextFormat) {
    let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
    // SAFETY: Valid factory and format; the sign object is consumed by SetTrimming.
    unsafe {
        if let Ok(sign) = dwrite.CreateEllipsisTrimmingSign(format) {
            let _ = format.SetTrimming(&trimming, &sign);
        }
    }
}

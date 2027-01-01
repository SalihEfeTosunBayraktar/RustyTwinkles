// Paneller ve satırlar; katmanlı pencere için önceden çarpılmış bir bit eşleme çizilir
// Panels and rows, drawn into a premultiplied bitmap for the layered window
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::model::AppError;
use crate::ui::d2d_helpers::{create_brush, draw_rounded_rect, draw_text, fill_rounded_rect, to_d2d_rect};
use crate::ui::geometry::RectF;
use crate::ui::osd_render::OsdBitmap;
use crate::ui::path_geometry::{fill_icon, fill_segments};
use crate::ui::tray_menu::draw::{Brushes, Painter};
use crate::ui::tray_menu::layout::Panel;
use crate::ui::tray_menu::machine::Machine;
use crate::ui::tray_menu::model::{Icon, Row, RowKind};

impl Painter {
    // Pencerenin o anki görüntüsü; `size` piksel, `dpi` monitörünki / The window picture now; `size` in pixels at the monitor's `dpi`
    pub fn render(&self, machine: &Machine, size: (i32, i32), dpi: f32) -> Result<OsdBitmap, AppError> {
        let fail = |err: windows::core::Error| AppError::Ui(format!("tray menu drawing failed: {err}"));
        let bitmap = OsdBitmap::create(size.0, size.1)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            ..Default::default()
        };
        // SAFETY: The DC and its DIB outlive the target; BeginDraw/EndDraw bracket all drawing.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).map_err(fail)?;
            let dc = factory.CreateDCRenderTarget(&props).map_err(fail)?;
            dc.BindDC(bitmap.hdc(), &RECT { left: 0, top: 0, right: size.0, bottom: size.1 }).map_err(fail)?;
            dc.SetDpi(dpi, dpi);
            let brushes = self.brushes(&dc)?;
            dc.BeginDraw();
            dc.Clear(None);
            let drawn = self.panel(&dc, &brushes, &machine.root, (&machine.model.rows, machine.selected, 0.0));
            let drawn = drawn.and_then(|()| match machine.sub_open {
                true => self.panel(&dc, &brushes, &machine.sub, (&machine.model.sub, machine.sub_selected, machine.scroll)),
                false => Ok(()),
            });
            dc.EndDraw(None, None).map_err(fail)?;
            drawn?;
        }
        Ok(bitmap)
    }

    fn panel(&self, rt: &ID2D1RenderTarget, b: &Brushes, panel: &Panel, (rows, selected, scroll): (&[Row], Option<usize>, f32)) -> Result<(), AppError> {
        self.shadow(rt, panel.rect)?;
        fill_rounded_rect(rt, panel.rect, self.radius, &b.surface);
        let r = panel.rect;
        let edge = RectF::from_xywh(r.left + 0.5, r.top + 0.5, r.width() - 1.0, r.height() - 1.0);
        draw_rounded_rect(rt, edge, self.radius, 1.0, &b.border);
        let pad = self.view.pad;
        let inner = RectF::from_xywh(r.left, r.top + pad, r.width(), r.height() - 2.0 * pad);
        // SAFETY: Paired with PopAxisAlignedClip below.
        unsafe { rt.PushAxisAlignedClip(&to_d2d_rect(inner), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        for (i, row) in rows.iter().enumerate() {
            self.row(rt, b, row, panel.row_rect(i, scroll), selected == Some(i));
        }
        // SAFETY: Ends the clip pushed above.
        unsafe { rt.PopAxisAlignedClip() };
        self.scrollbar(rt, b, panel, scroll);
        Ok(())
    }

    fn row(&self, rt: &ID2D1RenderTarget, b: &Brushes, row: &Row, rect: RectF, on: bool) {
        let v = &self.view;
        let tone = row.color.as_deref().and_then(|key| self.presets.tone(key, self.dark)).and_then(|c| create_brush(rt, c).ok());
        let accent = tone.as_ref().unwrap_or(&b.accent);
        if row.kind == RowKind::Separator {
            let line = RectF::from_xywh(rect.left + v.row_pad, rect.center_y().floor(), rect.width() - 2.0 * v.row_pad, 1.0);
            fill_rounded_rect(rt, line, 0.0, &b.border);
            return;
        }
        if on {
            fill_rounded_rect(rt, rect, v.row_radius, &b.hover);
            let pill = RectF::from_xywh(rect.left, rect.center_y() - v.pill_height * 0.5, v.pill_width, v.pill_height);
            fill_rounded_rect(rt, pill, v.pill_width * 0.5, accent);
        }
        let square = |left: f32| RectF::from_xywh(left, rect.center_y() - v.icon_size * 0.5, v.icon_size, v.icon_size);
        let left = square(rect.left + v.row_pad);
        let right = square(rect.right - v.row_pad - v.icon_size);
        let tint = if on || row.lit || tone.is_some() { accent } else { &b.quiet };
        match &row.icon {
            Some(Icon::Menu(key)) => self.icon(rt, key, left, tint),
            Some(Icon::Preset(key)) => fill_icon(rt, key, left, tint),
            None => {}
        }
        let words = RectF::from_xywh(left.right + v.icon_gap, rect.top, right.left - left.right - 2.0 * v.icon_gap, rect.height());
        draw_text(rt, &row.label, &self.format, words, if row.enabled { &b.text } else { &b.quiet });
        if row.kind == RowKind::Submenu {
            self.icon(rt, "chevron", right, &b.quiet);
        } else if row.checked {
            self.icon(rt, "check", right, accent);
        }
    }

    fn icon(&self, rt: &ID2D1RenderTarget, key: &str, rect: RectF, brush: &windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush) {
        if let Some(segs) = self.icons.get(key) {
            fill_segments(rt, segs, self.view.icon_view_box, rect, brush);
        }
    }

    fn scrollbar(&self, rt: &ID2D1RenderTarget, b: &Brushes, panel: &Panel, scroll: f32) {
        if panel.max_scroll() <= 0.0 {
            return;
        }
        let (w, r) = (self.view.scrollbar_width, panel.rect);
        let track = r.height() - 2.0 * self.radius;
        let length = track * r.height() / panel.content_height;
        let top = r.top + self.radius + (track - length) * scroll / panel.max_scroll();
        let bar = RectF::from_xywh(r.right - w - 2.0, top, w, length);
        fill_rounded_rect(rt, bar, w * 0.5, &b.scrollbar);
    }
}

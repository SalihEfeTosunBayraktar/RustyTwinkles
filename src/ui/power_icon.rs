use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{ID2D1RenderTarget, ID2D1SolidColorBrush};

use crate::ui::d2d_helpers::{draw_line, draw_rounded_rect, fill_circle, fill_rounded_rect};
use crate::ui::layout::RectF;

// Simge kutusunun kenarı (DIP) ve 16 birimlik çizim ızgarası (iconmcp "monitor" ana hattı)
// Side of the icon box in DIPs and its 16-unit drawing grid (outline of the iconmcp "monitor" icon)
pub const POWER_ICON_SIZE: f32 = 18.0;
const GRID: f32 = 16.0;
const STROKE: f32 = 1.25;
const SCREEN: (f32, f32, f32, f32) = (1.75, 2.5, 12.5, 8.5);
const SCREEN_RADIUS: f32 = 2.0;
const LIT: (f32, f32, f32, f32) = (3.75, 4.5, 8.5, 4.5);
const LIT_OPACITY: f32 = 0.55;
const SLASH: ((f32, f32), (f32, f32)) = ((2.0, 1.5), (14.0, 14.5));
const SLASH_STROKE: f32 = 1.5;
const SLASH_GAP_STROKE: f32 = 3.6;
// Ekran sönmesi ilk %60'ta, çizgi %25'ten sonra ilerler / The screen empties in the first 60%, the slash draws after 25%
const LIT_END: f32 = 0.6;
const SLASH_BEGIN: f32 = 0.25;

pub struct PowerIconBrushes<'a> {
    pub on: &'a ID2D1SolidColorBrush,
    pub off: &'a ID2D1SolidColorBrush,
    // Çizginin çevresindeki boşluk, simgenin arkasındaki zemin rengiyle / Gap around the slash, in the colour behind the icon
    pub background: &'a ID2D1SolidColorBrush,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// Açık (p = 0): dolu ekranlı monitör. Kapalı (p = 1): soluk, boş ekranlı, üstü çizili monitör
// On (p = 0): a monitor with a lit screen. Off (p = 1): a dimmed, empty, struck-through monitor
pub fn draw_power_icon(
    rt: &ID2D1RenderTarget,
    center: (f32, f32),
    p: f32,
    brushes: &PowerIconBrushes<'_>,
) {
    let p = p.clamp(0.0, 1.0);
    let s = POWER_ICON_SIZE / GRID;
    let origin = (
        center.0 - POWER_ICON_SIZE * 0.5,
        center.1 - POWER_ICON_SIZE * 0.5,
    );
    let at = |x: f32, y: f32| (origin.0 + x * s, origin.1 + y * s);
    let rect = |(x, y, w, h): (f32, f32, f32, f32)| {
        RectF::from_xywh(origin.0 + x * s, origin.1 + y * s, w * s, h * s)
    };
    // SAFETY: Colour get/create on live COM objects between BeginDraw and EndDraw.
    let outline = unsafe {
        let (a, b) = (brushes.on.GetColor(), brushes.off.GetColor());
        let mixed = D2D1_COLOR_F {
            r: lerp(a.r, b.r, p),
            g: lerp(a.g, b.g, p),
            b: lerp(a.b, b.b, p),
            a: lerp(a.a, b.a, p),
        };
        rt.CreateSolidColorBrush(&mixed, None)
    };
    let Ok(outline) = outline else { return };

    let lit = 1.0 - (p / LIT_END).min(1.0);
    if lit > 0.0 {
        let (x, y, w, h) = LIT;
        let inner = rect((x, y + h * (1.0 - lit) * 0.5, w, h * lit));
        // SAFETY: Restores the shared brush's opacity right after use.
        unsafe { brushes.on.SetOpacity(LIT_OPACITY * lit) };
        fill_rounded_rect(rt, inner, 0.75 * s, brushes.on);
        unsafe { brushes.on.SetOpacity(1.0) };
    }
    draw_rounded_rect(rt, rect(SCREEN), SCREEN_RADIUS * s, STROKE * s, &outline);
    let line = |a: (f32, f32), b: (f32, f32), width: f32, brush: &ID2D1SolidColorBrush| {
        draw_line(rt, a.0, a.1, b.0, b.1, width * s, brush);
        for end in [a, b] {
            fill_circle(rt, end.0, end.1, width * s * 0.5, brush);
        }
    };
    line(at(8.0, 11.0), at(8.0, 13.5), STROKE, &outline);
    line(at(5.25, 13.5), at(10.75, 13.5), STROKE, &outline);

    let drawn = ((p - SLASH_BEGIN) / (1.0 - SLASH_BEGIN)).max(0.0);
    if drawn > 0.0 {
        let ((x0, y0), (x1, y1)) = SLASH;
        let (from, to) = (at(x0, y0), at(lerp(x0, x1, drawn), lerp(y0, y1, drawn)));
        line(from, to, SLASH_GAP_STROKE, brushes.background);
        line(from, to, SLASH_STROKE, &outline);
    }
}

// Küçük SVG simge belgesini (path, circle, rect) çizilecek düzleştirilmiş şekillere çevirir; platformdan bağımsız
// Turns a small SVG icon document (path, circle, rect) into flattened shapes to paint; platform independent
use crate::ui::svg_flatten::{flatten, Contour};
use crate::ui::svg_path::{parse, Seg};

// Bir öğe: alt yollar, dolgu kuralı ve kontur yarı kalınlığı (birimleri viewBox)
// One element: its subpaths, fill rule and half stroke width (viewBox units)
#[derive(Debug, Clone)]
pub struct Shape {
    pub contours: Vec<Contour>,
    pub fill: Option<FillRule>,
    pub half_stroke: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}

// SVG varsayılan kontur kalınlığı / The SVG default stroke width
const DEFAULT_STROKE_WIDTH: f32 = 1.0;

pub fn shapes(svg: &str) -> Vec<Shape> {
    svg.split('<').filter_map(element).collect()
}

fn element(tag: &str) -> Option<Shape> {
    let tag = tag.split('>').next()?;
    let (name, attrs) = tag.split_once(char::is_whitespace)?;
    let num = |key: &str| attribute(attrs, key).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let segs = match name {
        "path" => parse(attribute(attrs, "d")?),
        "circle" => ellipse((num("cx"), num("cy")), num("r")),
        "rect" => rounded_rect((num("x"), num("y")), (num("width"), num("height")), num("rx")),
        _ => return None,
    };
    let rule = if attribute(attrs, "fill-rule") == Some("evenodd") { FillRule::EvenOdd } else { FillRule::NonZero };
    let stroked = attribute(attrs, "stroke").is_some_and(|v| v != "none");
    let width = attribute(attrs, "stroke-width").and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_STROKE_WIDTH);
    Some(Shape {
        contours: flatten(&segs),
        fill: (attribute(attrs, "fill") != Some("none")).then_some(rule),
        half_stroke: stroked.then_some(width * 0.5),
    })
}

// Boşlukla ayrılmış ad="değer" çiftlerinde tam ad eşleşmesi / Exact name match among whitespace separated name="value" pairs
fn attribute<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let mut parts = attrs.split('"');
    while let (Some(name), Some(value)) = (parts.next(), parts.next()) {
        if name.trim().strip_suffix('=') == Some(key) {
            return Some(value);
        }
    }
    None
}

fn ellipse((cx, cy): (f32, f32), r: f32) -> Vec<Seg> {
    let half = |x: f32| Seg::Arc { rx: r, ry: r, rotation: 0.0, large: false, sweep: true, x, y: cy };
    vec![Seg::Move(cx + r, cy), half(cx - r), half(cx + r), Seg::Close]
}

fn rounded_rect((x, y): (f32, f32), (w, h): (f32, f32), r: f32) -> Vec<Seg> {
    let corner = |x: f32, y: f32| Seg::Arc { rx: r, ry: r, rotation: 0.0, large: false, sweep: true, x, y };
    vec![
        Seg::Move(x + r, y),
        Seg::Line(x + w - r, y),
        corner(x + w, y + r),
        Seg::Line(x + w, y + h - r),
        corner(x + w - r, y + h),
        Seg::Line(x + r, y + h),
        corner(x, y + h - r),
        Seg::Line(x, y + r),
        corner(x + r, y),
        Seg::Close,
    ]
}

#[cfg(test)]
#[path = "svg_shapes_tests.rs"]
mod tests;

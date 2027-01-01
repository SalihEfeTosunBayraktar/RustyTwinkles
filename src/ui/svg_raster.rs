// Şekilleri kare bir kapsama haritasına çizer: yuvarlak uçlu kontur ve kenarı yumuşatılmış dolgu
// Paints shapes into a square coverage map: round capped/joined strokes and anti-aliased fills
use crate::ui::svg_flatten::{Contour, Point};
use crate::ui::svg_shapes::{FillRule, Shape};

// Dolgu kenarındaki piksel başına örnek ızgarası / Sample grid per edge pixel of a fill
const SAMPLES: u8 = 4;

// `size` x `size` pikselin 0..1 kapsaması; `view` viewBox kenarıdır / Coverage 0..1 of `size` x `size` pixels; `view` is the viewBox side
pub fn coverage(shapes: &[Shape], size: i32, view: f32) -> Vec<f32> {
    let scale = size as f32 / view;
    (0..size * size)
        .map(|i| {
            let p = (((i % size) as f32 + 0.5) / scale, ((i / size) as f32 + 0.5) / scale);
            shapes.iter().map(|s| shape_coverage(s, p, scale)).fold(0.0, f32::max)
        })
        .collect()
}

fn shape_coverage(shape: &Shape, p: Point, scale: f32) -> f32 {
    let stroke = shape.half_stroke.map_or(0.0, |half| {
        ((half - distance(&shape.contours, p, false)) * scale + 0.5).clamp(0.0, 1.0)
    });
    let fill = shape.fill.map_or(0.0, |rule| fill_coverage(&shape.contours, rule, p, scale));
    stroke.max(fill)
}

// Kenardan uzak pikseller tek örnekle biter / Pixels away from every edge need only one sample
fn fill_coverage(contours: &[Contour], rule: FillRule, p: Point, scale: f32) -> f32 {
    if distance(contours, p, true) * scale >= 1.0 {
        return f32::from(u8::from(inside(contours, rule, p)));
    }
    let n = f32::from(SAMPLES);
    let offset = |i: u8| ((f32::from(i) + 0.5) / n - 0.5) / scale;
    let hits = (0..SAMPLES * SAMPLES)
        .filter(|i| inside(contours, rule, (p.0 + offset(i % SAMPLES), p.1 + offset(i / SAMPLES))))
        .count();
    hits as f32 / (n * n)
}

// Alt yolun kenarları; dolguda açık yol da kapanır / Edges of a subpath; a fill closes open subpaths too
fn edges(c: &Contour, close: bool) -> impl Iterator<Item = (Point, Point)> + '_ {
    let last = (close || c.closed).then(|| (c.points[c.points.len() - 1], c.points[0]));
    c.points.windows(2).map(|w| (w[0], w[1])).chain(last)
}

fn distance(contours: &[Contour], p: Point, close: bool) -> f32 {
    contours.iter().flat_map(|c| edges(c, close)).map(|(a, b)| to_segment(p, a, b)).fold(f32::MAX, f32::min)
}

fn to_segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn inside(contours: &[Contour], rule: FillRule, p: Point) -> bool {
    let winding: i32 = contours
        .iter()
        .flat_map(|c| edges(c, true))
        .filter(|(a, b)| (a.1 <= p.1) != (b.1 <= p.1))
        .filter(|(a, b)| a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) > p.0)
        .map(|(a, b)| if b.1 > a.1 { 1 } else { -1 })
        .sum();
    match rule {
        FillRule::NonZero => winding != 0,
        FillRule::EvenOdd => winding % 2 != 0,
    }
}

// Yol bölütlerini (yay ve eğriler dahil) nokta dizilerine düzleştirir
// Flattens path segments (arcs and curves included) into point lists
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::ui::svg_path::Seg;

pub type Point = (f32, f32);

// Bir alt yol; kapalıysa son nokta ilkine bağlanır / One subpath; when closed the last point joins the first
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contour {
    pub points: Vec<Point>,
    pub closed: bool,
}

// Eğri başına ve çeyrek tur yay başına doğru parçası / Line pieces per curve and per quarter turn of an arc
const CURVE_STEPS: u16 = 16;

pub fn flatten(segs: &[Seg]) -> Vec<Contour> {
    let mut out = Vec::new();
    let mut open = Contour::default();
    let (mut cur, mut start) = ((0.0, 0.0), (0.0, 0.0));
    for seg in segs {
        match *seg {
            Seg::Move(x, y) => {
                finish(&mut out, &mut open);
                (cur, start) = ((x, y), (x, y));
                continue;
            }
            Seg::Close => {
                open.closed = true;
                finish(&mut out, &mut open);
                cur = start;
                continue;
            }
            _ => {}
        }
        if open.points.is_empty() {
            open.points.push(cur);
        }
        cur = append(&mut open.points, cur, seg);
    }
    finish(&mut out, &mut open);
    out
}

fn finish(out: &mut Vec<Contour>, open: &mut Contour) {
    let done = std::mem::take(open);
    if !done.points.is_empty() {
        out.push(done);
    }
}

// Bölütün noktalarını ekler, yeni imleci döner / Appends the segment's points and returns the new cursor
fn append(points: &mut Vec<Point>, from: Point, seg: &Seg) -> Point {
    let steps = (1..=CURVE_STEPS).map(|i| f32::from(i) / f32::from(CURVE_STEPS));
    match *seg {
        Seg::Line(x, y) => points.push((x, y)),
        Seg::Quad([a, b, x, y]) => points.extend(steps.map(|t| bezier(&[from, (a, b), (x, y)], t))),
        Seg::Cubic([a, b, c, d, x, y]) => points.extend(steps.map(|t| bezier(&[from, (a, b), (c, d), (x, y)], t))),
        Seg::Arc { rx, ry, rotation, large, sweep, x, y } => {
            arc(points, from, (x, y), (rx.abs(), ry.abs(), rotation.to_radians()), (large, sweep));
        }
        Seg::Move(..) | Seg::Close => {}
    }
    points.last().copied().unwrap_or(from)
}

// de Casteljau
fn bezier(control: &[Point], t: f32) -> Point {
    let mut p = [(0.0, 0.0); 4];
    p[..control.len()].copy_from_slice(control);
    for level in (1..control.len()).rev() {
        for i in 0..level {
            p[i] = (p[i].0 + (p[i + 1].0 - p[i].0) * t, p[i].1 + (p[i + 1].1 - p[i].1) * t);
        }
    }
    p[0]
}

// SVG uç nokta yayını merkez gösterimine çevirir (SVG 1.1 ek F.6) / SVG endpoint arc to centre form (SVG 1.1 appendix F.6)
fn arc(points: &mut Vec<Point>, from: Point, to: Point, (rx, ry, phi): (f32, f32, f32), (large, sweep): (bool, bool)) {
    if rx == 0.0 || ry == 0.0 || from == to {
        return points.push(to);
    }
    let (sin, cos) = phi.sin_cos();
    let half = ((from.0 - to.0) * 0.5, (from.1 - to.1) * 0.5);
    let (x, y) = (cos * half.0 + sin * half.1, -sin * half.0 + cos * half.1);
    let grow = (x * x / (rx * rx) + y * y / (ry * ry)).sqrt().max(1.0);
    let (rx, ry) = (rx * grow, ry * grow);
    let spread = rx * rx * y * y + ry * ry * x * x;
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let k = sign * ((rx * rx * ry * ry - spread) / spread).max(0.0).sqrt();
    let (cx, cy) = (k * rx * y / ry, -k * ry * x / rx);
    let centre = (cos * cx - sin * cy + (from.0 + to.0) * 0.5, sin * cx + cos * cy + (from.1 + to.1) * 0.5);
    let a0 = ((y - cy) / ry).atan2((x - cx) / rx);
    let mut turn = (((-y - cy) / ry).atan2((-x - cx) / rx) - a0).rem_euclid(TAU);
    if !sweep {
        turn -= TAU;
    }
    let steps = (turn.abs() / FRAC_PI_2 * f32::from(CURVE_STEPS)).ceil().max(1.0) as u16;
    points.extend((1..steps).map(|i| {
        let (s, c) = (a0 + turn * f32::from(i) / f32::from(steps)).sin_cos();
        (centre.0 + cos * rx * c - sin * ry * s, centre.1 + sin * rx * c + cos * ry * s)
    }));
    points.push(to);
}

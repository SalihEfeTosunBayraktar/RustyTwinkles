use super::*;
use crate::ui::svg_raster::coverage;

fn alpha(svg: &str) -> Vec<f32> {
    coverage(&shapes(svg), 32, 32.0)
}

fn at(map: &[f32], x: usize, y: usize) -> f32 {
    map[y * 32 + x]
}

#[test]
fn circle_and_rect_are_filled_by_default() {
    let c = alpha(r#"<circle cx="16" cy="16" r="8"/>"#);
    assert_eq!((at(&c, 16, 16), at(&c, 1, 1)), (1.0, 0.0));
    let r = alpha(r#"<rect x="4" y="4" width="10" height="6" rx="2"/>"#);
    assert_eq!((at(&r, 8, 6), at(&r, 20, 6)), (1.0, 0.0));
    assert!(at(&r, 4, 4) < 0.5, "the corner is rounded off");
}

#[test]
fn fill_none_leaves_the_middle_of_a_stroked_circle_empty() {
    let c = alpha(r#"<circle cx="16" cy="16" r="8" fill="none" stroke="currentColor" stroke-width="3"/>"#);
    assert_eq!((at(&c, 16, 16), at(&c, 23, 16)), (0.0, 1.0));
}

#[test]
fn evenodd_cuts_the_inner_square_and_nonzero_keeps_it() {
    let path = |rule| format!(r#"<path fill-rule="{rule}" d="M2 2H30V30H2ZM10 10H22V22H10Z"/>"#);
    assert_eq!(at(&alpha(&path("evenodd")), 16, 16), 0.0);
    assert_eq!(at(&alpha(&path("nonzero")), 16, 16), 1.0);
}

#[test]
fn stroke_ends_are_round() {
    let l = alpha(r#"<path d="M8 16H24" fill="none" stroke="currentColor" stroke-width="6" stroke-linecap="round"/>"#);
    assert!(at(&l, 6, 16) > 0.9, "the cap reaches past the end point");
    assert!(at(&l, 5, 13) < 0.1, "and it is not square");
}

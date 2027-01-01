// Klavye, fare, alt menü zamanlaması ve kaydırma / Keyboard, pointer, submenu timing and scrolling
use windows::Win32::Foundation::RECT;

use crate::ui::tray::{CMD_EXIT, CMD_OPEN_PANEL, CMD_REFRESH};
use crate::ui::tray_menu::machine::{Key, Machine, Step};
use crate::ui::tray_menu::menu_tests::{open, open_at, WORK};
use crate::ui::tray_presets::CMD_PRESET_BASE;

#[test]
fn arrows_home_end_skip_the_separator_and_wrap() {
    let mut m = open(3);
    let mut seen = Vec::new();
    for _ in 0..7 {
        m.key(Key::Down);
        seen.push(m.selected.unwrap());
    }
    assert_eq!(seen, [0, 1, 2, 3, 4, 6, 0]);
    m.key(Key::End);
    assert_eq!(m.key(Key::Enter), Step::Pick(CMD_EXIT));
    m.key(Key::Home);
    m.key(Key::Up);
    assert_eq!(m.selected, Some(6));
}

#[test]
fn right_opens_the_submenu_left_and_escape_close_one_level() {
    let mut m = open(3);
    (0..4).for_each(|_| { m.key(Key::Down); });
    assert_eq!(m.key(Key::Right), Step::Redraw);
    assert_eq!((m.sub_open, m.sub_selected), (true, Some(0)));
    m.key(Key::Down);
    assert_eq!(m.key(Key::Enter), Step::Pick(CMD_PRESET_BASE + 1));
    m.key(Key::Left);
    assert_eq!((m.sub_open, m.selected), (false, Some(3)));
    m.key(Key::Enter);
    assert!(m.sub_open);
    assert_eq!(m.key(Key::Escape), Step::Redraw);
    assert_eq!(m.key(Key::Escape), Step::Close);
}

#[test]
fn first_letters_run_a_single_match_and_cycle_through_several() {
    let mut m = open(3);
    assert_eq!(m.key(Key::Char('E')), Step::Pick(CMD_EXIT));
    // "Settings" tek; "Refresh monitors" tek / Single matches
    assert_eq!(m.key(Key::Char('r')), Step::Pick(CMD_REFRESH));
    let mut m = open(0);
    m.model.rows[1].label = "Settle".into();
    assert_eq!(m.key(Key::Char('s')), Step::Redraw);
    assert_eq!(m.selected, Some(1));
    m.key(Key::Char('s'));
    assert_eq!(m.selected, Some(3));
    assert_eq!(m.key(Key::Char('z')), Step::Nothing);
}

#[test]
fn a_disabled_row_cannot_be_chosen() {
    let mut m = open(0);
    m.model.rows[0].enabled = false;
    assert_eq!(m.activate(false, 0, false), Step::Nothing);
    m.key(Key::Home);
    assert_eq!(m.selected, Some(1));
    assert_ne!(m.key(Key::Char('o')), Step::Pick(CMD_OPEN_PANEL));
}

fn centre(m: &Machine, sub: bool, row: usize) -> (f32, f32) {
    let r = if sub { m.sub.row_rect(row, m.scroll) } else { m.root.row_rect(row, 0.0) };
    (r.center_x(), r.center_y())
}

#[test]
fn hovering_opens_the_submenu_after_the_delay_and_survives_diagonal_travel() {
    let mut m = open(3);
    let parent = centre(&m, false, 3);
    m.pointer_move(parent.0, parent.1);
    assert_eq!((m.sub_open, m.pending), (false, Some(3)));
    m.timer();
    assert!(m.sub_open && m.sub_selected.is_none());
    // Çapraz yolda komşu satıra değip alt menüye varmak / Brushing a sibling row on the way into the submenu
    let sibling = centre(&m, false, 4);
    m.pointer_move(sibling.0, sibling.1);
    assert_eq!((m.sub_open, m.pending), (true, Some(4)));
    let target = centre(&m, true, 2);
    m.pointer_move(target.0, target.1);
    assert_eq!((m.selected, m.sub_selected, m.pending), (Some(3), Some(2), None));
    assert_eq!(m.timer(), Step::Nothing);
    assert_eq!(m.pointer_up(target.0, target.1), Step::Pick(CMD_PRESET_BASE + 2));
    // Komşu satırda kalınca alt menü kapanır / Resting on a sibling closes it
    m.pointer_move(sibling.0, sibling.1);
    m.timer();
    assert!(!m.sub_open);
}

#[test]
fn the_resting_pointer_selects_nothing_and_outside_presses_close() {
    let (mut m, frame) = open_at(0, (1800, 900), WORK, 96.0);
    let rest = frame.to_window((1800, 900));
    assert_eq!(m.pointer_move(rest.0, rest.1), Step::Nothing);
    assert_eq!(m.pointer_down(m.root.rect.right + 5.0, m.root.rect.top), Step::Close);
    let exit = centre(&m, false, 5);
    assert_eq!(m.pointer_down(exit.0, exit.1), Step::Redraw);
    assert_eq!(m.pointer_up(exit.0, exit.1), Step::Pick(CMD_EXIT));
}

#[test]
fn many_presets_scroll_instead_of_leaving_the_screen() {
    let short = RECT { left: 0, top: 0, right: 1920, bottom: 500 };
    let (mut m, _) = open_at(24, (1800, 520), short, 96.0);
    assert!(m.sub.max_scroll() > 0.0 && m.sub.rect.height() <= 500.0);
    m.open_sub(true);
    m.key(Key::End);
    let last = m.sub.row_rect(23, m.scroll);
    assert!(last.bottom <= m.sub.rect.bottom && m.scroll > 0.0);
    m.key(Key::Home);
    assert_eq!(m.scroll, 0.0);
    assert_eq!(m.wheel(-1.0), Step::Redraw);
    assert!(m.scroll > 0.0);
    assert_eq!(m.wheel(100.0), Step::Redraw);
    assert_eq!(m.scroll, 0.0);
}

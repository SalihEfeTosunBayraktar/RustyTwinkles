use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_RIGHT, VK_SPACE};

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::input_keyboard::key_down;
use crate::ui::settings_window::layout::{ControlRef, SwTarget};
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::page::PageItem;
use crate::ui::settings_window::state::{Env, Frame, Outcome, SwState};
use crate::ui::state::UiCommand;
use crate::ui::tray_icon_set::TRAY_ICONS;

const SIZES: [(f32, f32); 2] = [(980.0, 700.0), (640.0, 480.0)];
const GRID: usize = 4;

fn with_frame<T>(size: (f32, f32), state: &mut SwState, f: impl FnOnce(&mut SwState, &Frame, &Env<'_>) -> T) -> T {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let snap = snapshot(0);
    let env = Env { snapshot: &snap, app: &bundle.app, locale: bundle.locales.for_language(Language::En), size };
    let frame = state.build_frame(&env);
    f(state, &frame, &env)
}

fn chosen(out: &Outcome) -> &'static str {
    match out.commands[..] {
        [UiCommand::SetTrayIcon(key)] => key,
        _ => panic!("no tray icon command: {:?}", out.commands),
    }
}

#[test]
fn a_click_on_each_tile_chooses_that_icon() {
    for size in SIZES {
        for (control, &(key, _)) in TRAY_ICONS.iter().enumerate() {
            let mut state = SwState::default();
            let r = ControlRef { item: GRID, control };
            // Küçük pencerede karo görünür alana kaydırılır / Scroll the tile into view in the small window
            state.scroll = with_frame(size, &mut state, |_, f, _| f.layout.max_scroll());
            let out = with_frame(size, &mut state, |s, f, e| {
                let p = f.layout.to_window(f.layout.control(r).unwrap().rect, s.scroll);
                let _ = mouse_down(s, f, e, p.center_x(), p.center_y());
                mouse_up(s, f, e, p.center_x(), p.center_y())
            });
            assert_eq!(chosen(&out), key, "{size:?}");
        }
    }
}

#[test]
fn arrows_move_between_tiles_and_enter_or_space_chooses() {
    let mut state = SwState { focused: Some(SwTarget::Control(ControlRef { item: GRID, control: 0 })), ..Default::default() };
    let press = |state: &mut SwState, vk: u16| with_frame(SIZES[0], state, |s, f, e| key_down(s, f, e, vk, false));
    press(&mut state, VK_RIGHT.0);
    assert_eq!(chosen(&press(&mut state, VK_RETURN.0)), TRAY_ICONS[1].0);
    press(&mut state, VK_RIGHT.0);
    assert_eq!(chosen(&press(&mut state, VK_SPACE.0)), TRAY_ICONS[2].0);
}

#[test]
fn the_title_names_the_chosen_icon() {
    let mut state = SwState::default();
    let title = with_frame(SIZES[0], &mut state, |_, f, _| match &f.items[GRID] {
        PageItem::Grid { title, tiles, .. } => (title.clone(), tiles.len()),
        other => panic!("{other:?}"),
    });
    assert_eq!(title, ("Tray icon: Sun".to_string(), TRAY_ICONS.len()));
}

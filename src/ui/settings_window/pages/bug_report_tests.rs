use std::path::Path;

use crate::config::ConfigBundle;
use crate::model::Language;
use crate::ui::settings_window::evidence_tests::{render, write_png, Shot};
use crate::ui::settings_window::input::{mouse_down, mouse_up};
use crate::ui::settings_window::layout::ControlRef;
use crate::ui::settings_window::layout_tests::snapshot;
use crate::ui::settings_window::page::{ControlKind, PageItem};
use crate::ui::settings_window::state::{Env, Outcome, SwState};
use crate::ui::state::{UiCommand, UiSnapshot};

const SIZE: (f32, f32) = (980.0, 660.0);
const ENTRY: usize = 3;
const SKIP: ControlRef = ControlRef { item: 5, control: 0 };
const CANCEL: ControlRef = ControlRef { item: 6, control: 0 };
const CREATE: ControlRef = ControlRef { item: 6, control: 1 };

struct Page {
    bundle: ConfigBundle,
    snap: UiSnapshot,
    state: SwState,
}

impl Page {
    fn new(skip: bool) -> Self {
        let mut snap = snapshot(0);
        snap.settings.skip_bug_report_notice = skip;
        Self { bundle: ConfigBundle::load_embedded().unwrap(), snap, state: SwState::default() }
    }

    fn click(&mut self, r: ControlRef) -> Outcome {
        let env = Env { snapshot: &self.snap, app: &self.bundle.app, locale: self.bundle.locales.for_language(Language::En), size: SIZE };
        let frame = self.state.build_frame(&env);
        let rect = frame.layout.to_window(frame.layout.control(r).unwrap().rect, self.state.scroll);
        let _ = mouse_down(&mut self.state, &frame, &env, rect.center_x(), rect.center_y());
        mouse_up(&mut self.state, &frame, &env, rect.center_x(), rect.center_y())
    }

    fn items(&self) -> Vec<PageItem> {
        let env = Env { snapshot: &self.snap, app: &self.bundle.app, locale: self.bundle.locales.for_language(Language::En), size: SIZE };
        self.state.build_frame(&env).items
    }

    fn notice_open(&self) -> bool {
        matches!(self.items()[0], PageItem::Section(_))
    }
}

#[test]
fn nothing_is_created_before_the_user_agrees() {
    let mut page = Page::new(false);
    assert!(page.click(ControlRef { item: ENTRY, control: 0 }).commands.is_empty());
    assert!(page.notice_open());
    assert!(page.click(CANCEL).commands.is_empty());
    assert!(!page.notice_open());

    page.click(ControlRef { item: ENTRY, control: 0 });
    let out = page.click(CREATE);
    assert!(matches!(out.commands[..], [UiCommand::CreateBugReport { skip_notice: false }]));
    assert!(!page.notice_open());
}

#[test]
fn dont_ask_again_counts_only_together_with_create() {
    let mut page = Page::new(false);
    page.click(ControlRef { item: ENTRY, control: 0 });
    assert!(page.click(SKIP).commands.is_empty());
    let out = page.click(CREATE);
    assert!(matches!(out.commands[..], [UiCommand::CreateBugReport { skip_notice: true }]));
}

#[test]
fn a_skipped_notice_creates_at_once_and_can_be_turned_back_on() {
    let mut page = Page::new(true);
    let PageItem::Card(card) = &page.items()[ENTRY] else { panic!("entry card") };
    assert!(matches!(card.controls[0].kind, ControlKind::IconButton { .. }));
    let out = page.click(ControlRef { item: ENTRY, control: 1 });
    assert!(matches!(out.commands[..], [UiCommand::CreateBugReport { skip_notice: true }]) && !page.notice_open());

    page.click(ControlRef { item: ENTRY, control: 0 });
    assert!(page.notice_open());
    page.click(SKIP);
    assert!(matches!(page.click(CREATE).commands[..], [UiCommand::CreateBugReport { skip_notice: false }]));
}

// SETTINGS_EVIDENCE_DIR ayarlıysa Q57 PNG'lerini yazar / Writes the Q57 PNGs when SETTINGS_EVIDENCE_DIR is set
#[test]
fn write_bug_report_evidence_when_requested() {
    let Ok(dir) = std::env::var("SETTINGS_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let t = &bundle.theme;
    let dark = (&t.dark, &t.settings_window.dark);
    let light = (&t.light, &t.settings_window.light);
    let small = (640.0, 480.0);
    for (name, language, palettes, open, skip, size) in [
        ("entry-tr-dark", Language::Tr, dark, false, false, SIZE),
        ("entry-skip-tr-dark", Language::Tr, dark, false, true, SIZE),
        ("notice-tr-dark", Language::Tr, dark, true, false, SIZE),
        ("notice-en-dark", Language::En, dark, true, false, SIZE),
        ("notice-en-light", Language::En, light, true, false, SIZE),
        ("notice-tr-small", Language::Tr, light, true, false, small),
    ] {
        let mut page = Page::new(skip);
        if open {
            page.click(ControlRef { item: ENTRY, control: 0 });
        }
        page.state.hovered = None;
        page.state.focused = None;
        let shot = Shot { state: page.state, snap: page.snap, palettes, language, size };
        write_png(&Path::new(&dir).join(format!("q57-{name}.png")), &render(&bundle, &shot));
    }
}

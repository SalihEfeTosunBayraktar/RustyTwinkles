use crate::ui::settings_window::page::{ActionCtx, CardSpec, ControlId, ControlKind, ControlSpec, PageCtx, PageItem};
use crate::ui::state::UiCommand;

const GLYPH_BUG: &str = "\u{EBE8}";
const GLYPH_INFO: &str = "\u{E946}";
const GLYPH_APP: &str = "\u{E770}";
const GLYPH_MONITOR: &str = "\u{E7F4}";
const GLYPH_EVENTS: &str = "\u{E81C}";
const GLYPH_CANCEL: &str = "\u{E711}";
const GLYPH_PRIVATE: &str = "\u{E72E}";

const PREPARE: ControlId = ControlId(10);
const SHOW_NOTICE: ControlId = ControlId(11);
const SKIP_NEXT_TIME: ControlId = ControlId(12);
const CANCEL: ControlId = ControlId(13);
const CREATE: ControlId = ControlId(14);

// Bilgilendirme açıkken sayfa seçimi; sonek "bir daha sorma" anahtarının durumudur
// The page selection while the notice is open; the suffix is the state of the "don't ask again" switch
const NOTICE_ASK: &str = "bug-report:ask";
const NOTICE_SKIP: &str = "bug-report:skip";

fn notice_selection(skip: bool) -> Option<String> {
    Some(if skip { NOTICE_SKIP } else { NOTICE_ASK }.to_string())
}

fn notice_skip(selection: Option<&str>) -> Option<bool> {
    match selection {
        Some(NOTICE_ASK) => Some(false),
        Some(NOTICE_SKIP) => Some(true),
        _ => None,
    }
}

// Genel sayfadaki kart / The card on the General page
pub(super) fn entry_card(ctx: &PageCtx<'_>) -> PageItem {
    let s = &ctx.locale.bug_report;
    let mut controls = Vec::new();
    // Onay atlanıyorsa toplananlar bu düğmeyle yine görülür ve soru geri açılabilir
    // With the question skipped, this button still shows what is collected and lets the user turn the question back on
    if ctx.snapshot.settings.skip_bug_report_notice {
        controls.push(icon_button(SHOW_NOTICE, GLYPH_INFO, &s.notice_tooltip));
    }
    controls.push(button(PREPARE, &s.prepare_button));
    card(GLYPH_BUG, (&s.title, &s.description), controls)
}

// Dosya oluşmadan önce toplanacakları anlatan görünüm; kapalıyken None / The view that lists what is collected before the file is made; None while closed
pub(super) fn notice_items(ctx: &PageCtx<'_>) -> Option<Vec<PageItem>> {
    let skip = notice_skip(ctx.selection)?;
    let s = &ctx.locale.bug_report;
    Some(vec![
        PageItem::Section(s.notice_title.clone()),
        card(GLYPH_APP, (&s.app_title, &s.app_description), Vec::new()),
        card(GLYPH_MONITOR, (&s.monitors_title, &s.monitors_description), Vec::new()),
        card(GLYPH_EVENTS, (&s.events_title, &s.events_description), Vec::new()),
        card(GLYPH_PRIVATE, (&s.excluded_title, &s.excluded_description), Vec::new()),
        card(GLYPH_INFO, (&s.skip_title, &s.skip_description), vec![ControlSpec { id: SKIP_NEXT_TIME, kind: ControlKind::Toggle { on: skip } }]),
        card(GLYPH_BUG, (&s.create_title, &s.create_description), vec![icon_button(CANCEL, GLYPH_CANCEL, &s.cancel_tooltip), button(CREATE, &s.create_button)]),
    ])
}

pub(super) fn activate(id: ControlId, ctx: &mut ActionCtx<'_>) {
    let saved_skip = ctx.snapshot.settings.skip_bug_report_notice;
    let skip = notice_skip(ctx.selection.as_deref()).unwrap_or(saved_skip);
    match id {
        PREPARE if saved_skip => ctx.commands.push(UiCommand::CreateBugReport { skip_notice: true }),
        PREPARE | SHOW_NOTICE => *ctx.selection = notice_selection(saved_skip),
        SKIP_NEXT_TIME => *ctx.selection = notice_selection(!skip),
        CANCEL => *ctx.selection = None,
        CREATE => {
            ctx.commands.push(UiCommand::CreateBugReport { skip_notice: skip });
            *ctx.selection = None;
        }
        _ => {}
    }
}

fn icon_button(id: ControlId, glyph: &'static str, tooltip: &str) -> ControlSpec {
    ControlSpec { id, kind: ControlKind::IconButton { glyph, tooltip: tooltip.to_string() } }
}

fn button(id: ControlId, label: &str) -> ControlSpec {
    ControlSpec { id, kind: ControlKind::Button { label: label.to_string(), enabled: true } }
}

fn card(glyph: &'static str, (title, description): (&str, &str), controls: Vec<ControlSpec>) -> PageItem {
    PageItem::Card(CardSpec { glyph: Some(glyph), title: title.to_string(), description: description.to_string(), controls })
}

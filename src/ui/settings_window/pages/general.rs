use crate::config::SettingsWindowStrings;
use crate::model::{Language, ScrollKey, ThemeMode};
use crate::ui::settings_window::pages::tray_icon;
use crate::ui::settings_window::page::{
    ActionCtx, CardSpec, ControlId, ControlKind, ControlSpec, PageCtx, PageItem, SettingsPage,
};
use crate::ui::settings_window::pages::bug_report;
use crate::ui::state::UiCommand;

const GLYPH_GENERAL: &str = "\u{E713}";
const GLYPH_AUTOSTART: &str = "\u{E7E8}";
const GLYPH_THEME: &str = "\u{E790}";
const GLYPH_LANGUAGE: &str = "\u{E774}";
const GLYPH_SCROLL_KEY: &str = "\u{E962}";

const AUTOSTART: ControlId = ControlId(1);
const THEME: ControlId = ControlId(2);
const LANGUAGE: ControlId = ControlId(3);
const SCROLL_KEY: ControlId = ControlId(4);

// Segment sırası düzen ve eylemde ortaktır / Segment order shared by layout and actions
const THEMES: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
const LANGUAGES: [Language; 2] = [Language::Tr, Language::En];
const SCROLL_KEYS: [ScrollKey; 3] = [ScrollKey::Ctrl, ScrollKey::Shift, ScrollKey::Alt];

// Genel: otomatik başlatma, tema, dil, hata raporu / General: autostart, theme, language, bug report
pub struct GeneralPage;

impl SettingsPage for GeneralPage {
    fn key(&self) -> &'static str {
        "general"
    }

    fn glyph(&self) -> &'static str {
        GLYPH_GENERAL
    }

    fn title<'a>(&self, strings: &'a SettingsWindowStrings) -> &'a str {
        &strings.nav_general
    }

    fn items(&self, ctx: &PageCtx<'_>) -> Vec<PageItem> {
        if let Some(notice) = bug_report::notice_items(ctx) {
            return notice;
        }
        let (s, w, settings) = (&ctx.locale.settings, &ctx.locale.settings_window, &ctx.snapshot.settings);
        let autostart = card(GLYPH_AUTOSTART, &s.autostart_label, &s.autostart_description, AUTOSTART,
            ControlKind::Toggle { on: settings.autostart });
        let theme_labels = vec![s.theme_system.clone(), s.theme_light.clone(), s.theme_dark.clone()];
        let theme = card(GLYPH_THEME, &s.theme_label, &w.theme_description, THEME, ControlKind::Segmented {
            labels: theme_labels,
            selected: THEMES.iter().position(|t| *t == settings.theme),
        });
        let lang_labels = vec![s.language_tr.clone(), s.language_en.clone()];
        let language = card(GLYPH_LANGUAGE, &s.language_label, &w.language_description, LANGUAGE, ControlKind::Segmented {
            labels: lang_labels,
            selected: LANGUAGES.iter().position(|l| *l == settings.language),
        });
        let scroll_key = card(GLYPH_SCROLL_KEY, &w.scroll_key_title, &w.scroll_key_description, SCROLL_KEY, ControlKind::Segmented {
            labels: w.scroll_key_names.clone(),
            selected: SCROLL_KEYS.iter().position(|k| *k == settings.scroll_key),
        });
        vec![autostart, theme, language, scroll_key, tray_icon::grid(ctx), bug_report::entry_card(ctx)]
    }

    fn activate(&self, id: ControlId, option: usize, ctx: &mut ActionCtx<'_>) {
        let cmd = match id {
            AUTOSTART => Some(UiCommand::SetAutostart(!ctx.snapshot.settings.autostart)),
            THEME => THEMES.get(option).map(|t| UiCommand::SetTheme(*t)),
            LANGUAGE => LANGUAGES.get(option).map(|l| UiCommand::SetLanguage(*l)),
            SCROLL_KEY => SCROLL_KEYS.get(option).map(|k| UiCommand::SetScrollKey(*k)),
            other if tray_icon::command(other).is_some() => tray_icon::command(other),
            other => {
                bug_report::activate(other, ctx);
                None
            }
        };
        ctx.commands.extend(cmd);
    }
}

fn card(glyph: &'static str, title: &str, description: &str, id: ControlId, kind: ControlKind) -> PageItem {
    PageItem::Card(CardSpec {
        glyph: Some(glyph),
        title: title.to_string(),
        description: description.to_string(),
        controls: vec![ControlSpec { id, kind }],
    })
}

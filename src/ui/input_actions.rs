use crate::model::MonitorStatus;
use crate::ui::input::{InputCtx, InputOutcome};
pub use crate::ui::input_sliders::{
    apply_active_drag, apply_contrast_x, apply_slider_x, step_row_brightness, step_row_contrast,
};
use crate::ui::state::{HitTarget, UiCommand, UiInteraction};

pub fn activate_target(
    target: HitTarget,
    ctx: &InputCtx<'_>,
    interaction: &mut UiInteraction,
) -> InputOutcome {
    match target {
        HitTarget::LinkButton => {
            ctx.worker.send(UiCommand::ToggleLinked(!ctx.snapshot.settings.linked));
        }
        HitTarget::RefreshButton | HitTarget::EmptyRefreshButton => {
            ctx.worker.send(UiCommand::Refresh);
        }
        HitTarget::SettingsButton => {
            interaction.focused_target = None;
            return InputOutcome { open_settings: true, ..Default::default() };
        }
        HitTarget::MonitorSlider(_) | HitTarget::MonitorContrastSlider(_) => {}
        HitTarget::MonitorPower(idx) => toggle_power(idx, ctx),
        HitTarget::MonitorExpand(idx) => return toggle_monitor_expand(idx, ctx, interaction),
        HitTarget::PresetTile(idx) => crate::ui::input_strip::apply_tile(idx, ctx),
    }
    InputOutcome { needs_repaint: true, ..Default::default() }
}

// Simge tıklaması: kapalıysa açar, açıksa kapatır; açık kalan tek ekranda bir şey yapmaz
// Icon click: switches on when off, off when on; nothing on the only display that is on
fn toggle_power(idx: usize, ctx: &InputCtx<'_>) {
    let Some(mon) = ctx.snapshot.monitors.get(idx) else { return };
    let on = mon.status == MonitorStatus::PoweredOff;
    if on || !ctx.snapshot.power.blocked.contains(&mon.id) {
        ctx.worker.send(UiCommand::SetPower { id: mon.id.clone(), on });
    }
}

// Kontrast alt satırını açar/kapatır ve panel boyutu değişirken eski hover ipucunu temizler
// Toggles contrast sub-row and clears stale hover tooltip before flyout height resizes
fn toggle_monitor_expand(idx: usize, ctx: &InputCtx<'_>, interaction: &mut UiInteraction) -> InputOutcome {
    if let Some(mon) = ctx.snapshot.monitors.get(idx) {
        if !interaction.expanded_monitors.remove(&mon.id) {
            interaction.expanded_monitors.insert(mon.id.clone());
        } else if interaction.focused_target == Some(HitTarget::MonitorContrastSlider(idx)) {
            interaction.focused_target = None;
        }
    }
    interaction.hovered = None;
    InputOutcome { needs_repaint: true, needs_resize: true, ..Default::default() }
}

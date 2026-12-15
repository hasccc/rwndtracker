pub mod header;
mod icons;
pub mod lobby_table;
pub mod side_panel;
pub mod state;
pub mod theme;
pub mod widgets;

use egui::{vec2, Color32, Context, RichText};
use state::UiState;
use theme::*;

pub fn install(ctx: &Context) {
    let mut defs = egui::FontDefinitions::default();
    theme::install_fonts(&mut defs);
    ctx.set_fonts(defs);

    ctx.all_styles_mut(|style| {
        theme::apply_text_styles(style);
        theme::apply_widget_styles(style);
        style.visuals.panel_fill = Color32::TRANSPARENT;
        style.visuals.extreme_bg_color = Color32::TRANSPARENT;
        style.visuals.window_fill = CARD_BG;
        style.visuals.window_stroke = border_stroke();
        style.spacing.item_spacing = vec2(SPACE_SM, SPACE_XS);
        style.spacing.window_margin = egui::Margin::same(SPACE_SM as i8);
        style.spacing.scroll = egui::style::ScrollStyle::solid();
    });
}

pub fn draw(ui: &mut egui::Ui, state: &mut UiState) {
    theme::set_high_contrast(state.high_contrast);
    {
        let v = &mut ui.style_mut().visuals;
        v.weak_text_color = Some(theme::dim());
        v.widgets.noninteractive.bg_stroke = theme::hairline_stroke();
        v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, theme::muted());
        v.widgets.inactive.bg_stroke = theme::border_stroke();
    }
    ui.spacing_mut().item_spacing = vec2(side_panel::PANEL_GAP, 0.);
    if !state.hotkey_capture && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.interactive = false;
        state.visible = false;
    }
    if !state.interactive || state.panel_collapsed {
        state.hotkey_capture = false;
    }
    let actions = header::draw_header(ui, state);
    if actions.toggle_streamer {
        state.streamer_mode = !state.streamer_mode;
        state.search_open = false;
        state.tag_filter.clear();
        state.note_feedback = None;
    }
    if actions.toggle_panel {
        state.panel_collapsed = !state.panel_collapsed;
    }

    ui.horizontal_top(|ui| {
        if state.lobby.is_some() {
            if let Some(clicked_id) = lobby_table::draw_lobby(ui, state) {
                state.selected = Some(clicked_id);
                state.panel_collapsed = false;
                state.settings = false;
                state.tag_input.clear();
            }
        } else {
            draw_empty_state(ui, state);
        }

        if !state.panel_collapsed {
            for note in side_panel::draw_panel(ui, state) {
                state.set_note(note);
            }
        }
    });
}

fn draw_empty_state(ui: &mut egui::Ui, state: &mut UiState) {
    let pad = SPACE_LG;
    let frame = egui::Frame::new()
        .fill(card_bg(state.card_alpha))
        .inner_margin(egui::Margin::same(pad as i8))
        .corner_radius(egui::CornerRadius::ZERO);
    frame.show(ui, |ui| {
        ui.set_width(lobby_table::width(state.compact) - pad * 2.0);
        ui.set_height(lobby_table::BOARD_HEIGHT - pad * 2.0);
        ui.vertical_centered(|ui| {
            ui.add_space(lobby_table::BOARD_HEIGHT * 0.34);
            ui.label(
                RichText::new("RWND TRACKER")
                    .size(TYPE_SM)
                    .color(AMBER_BRIGHT)
                    .extra_letter_spacing(1.2),
            );
            ui.add_space(SPACE_XS);
            ui.label(
                RichText::new(if state.loading {
                    "Loading ranked profiles…"
                } else {
                    "Profiles unavailable"
                })
                .size(TYPE_LG)
                .color(muted()),
            );
            if !state.loading && ui.button("Retry").clicked() {
                state.lookup = true;
                ui.ctx().request_repaint();
            }
            if let Some(err) = &state.last_error {
                ui.add_space(SPACE_XS);
                ui.label(RichText::new(err).size(TYPE_SM).color(ROSE));
            }
        });
    });
}

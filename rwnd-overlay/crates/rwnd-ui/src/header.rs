use crate::{
    icons::Icon,
    state::UiState,
    theme::*,
    widgets::{stencil_title, underline_tab},
};
use egui::{vec2, Color32, RichText, Sense, Stroke, Ui};
use rwnd_core::state::WsStatus;

pub const HEADER_HEIGHT: f32 = 44.0;

#[derive(Default)]
pub struct HeaderActions {
    pub toggle_streamer: bool,
    pub toggle_panel: bool,
}

fn icon_button(ui: &mut Ui, icon: Icon, title: &str, on: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    if on {
        ui.painter().rect_filled(
            rect,
            RADIUS_SM,
            Color32::from_rgba_unmultiplied(AMBER.r(), AMBER.g(), AMBER.b(), 28),
        );
        ui.painter().rect_stroke(
            rect,
            RADIUS_SM,
            Stroke::new(1.0, AMBER.gamma_multiply(0.55)),
            egui::epaint::StrokeKind::Middle,
        );
    } else if r.hovered() || r.has_focus() {
        ui.painter()
            .rect_filled(rect, RADIUS_SM, SURFACE_CONTROL_HOVER);
    }
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            RADIUS_SM,
            Stroke::new(1.0, AMBER_BRIGHT),
            egui::epaint::StrokeKind::Middle,
        );
    }
    let color = if on {
        AMBER_BRIGHT
    } else if r.hovered() || r.has_focus() {
        NUM_WHITE
    } else {
        muted()
    };
    icon.paint(ui, rect.center(), 16.0, color);
    r.on_hover_text(title).clicked()
}

pub fn draw_header(ui: &mut Ui, state: &mut UiState) -> HeaderActions {
    let mut actions = HeaderActions::default();
    let frame_resp = egui::Frame::new()
        .fill(surface_alpha(state.card_alpha.max(0.94), SURFACE_BASE))
        .inner_margin(egui::Margin::symmetric(SPACE_MD as i8, 0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), HEADER_HEIGHT - 1.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x =
                        if state.compact { SPACE_SM } else { SPACE_MD };
                    stencil_title(ui, "RWND", TYPE_BRAND, AMBER_BRIGHT);
                    ui.add_space(SPACE_XS);

                    if underline_tab(
                        ui,
                        "Scoreboard",
                        !state.search_open && !state.leaderboard,
                        vec2(74.0, HEADER_HEIGHT - 2.0),
                    ) {
                        state.search_open = false;
                        state.leaderboard = false;
                        if state.ws_status != WsStatus::Connected {
                            state.query.clear();
                            state.lookup = true;
                            ui.ctx().request_repaint();
                        }
                    }
                    if state.ws_status != WsStatus::Connected
                        && underline_tab(
                            ui,
                            "Ranks",
                            state.leaderboard && !state.search_open,
                            vec2(46., HEADER_HEIGHT - 2.),
                        )
                    {
                        state.query.clear();
                        state.search_open = false;
                        state.leaderboard = true;
                        state.lookup = true;
                        ui.ctx().request_repaint();
                    }
                    if !state.streamer_mode
                        && underline_tab(
                            ui,
                            "Players",
                            state.search_open,
                            vec2(56.0, HEADER_HEIGHT - 2.0),
                        )
                    {
                        state.search_open = true;
                    }

                    if state.search_open && !state.streamer_mode {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut state.query)
                                .char_limit(64)
                                .desired_width(if state.compact { 140.0 } else { 184.0 })
                                .hint_text("Search RWND player…"),
                        );
                        if ui.button("Search").clicked()
                            || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            state.lookup = true;
                            ui.ctx().request_repaint();
                        }
                        if state.filtered && ui.button("Reset").clicked() {
                            state.query.clear();
                            state.lookup = true;
                            state.search_open = false;
                            ui.ctx().request_repaint();
                        }
                    } else if let Some(name) = &state.local_name {
                        let shown = if state.streamer_mode {
                            "YOU"
                        } else {
                            &name[..name.char_indices().nth(22).map_or(name.len(), |(i, _)| i)]
                        };
                        ui.label(RichText::new(shown).size(TYPE_BODY).color(AMBER_BRIGHT));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_XS + 2.0;
                        actions.toggle_panel = icon_button(
                            ui,
                            Icon::Panel,
                            "Notes & settings",
                            !state.panel_collapsed,
                        );
                        actions.toggle_streamer =
                            icon_button(ui, Icon::Stream, "Streamer mode", state.streamer_mode);
                        ui.add_space(SPACE_XS);
                        let (scope, detail) = if state.ws_status == WsStatus::Connected {
                            (state.playlist.as_str(), state.map.as_str())
                        } else if !state.map.is_empty() {
                            ("LAST MATCH", state.map.as_str())
                        } else if state.filtered {
                            ("PLAYERS", "SEARCH")
                        } else {
                            ("RANKED", "LEADERBOARD")
                        };
                        ui.add(
                            egui::Label::new(RichText::new(detail).size(TYPE_SM).color(NUM_WHITE))
                                .truncate(),
                        );
                        if !state.compact || !state.map.is_empty() {
                            ui.label(
                                RichText::new(format!("{scope} ·"))
                                    .size(TYPE_SM)
                                    .color(dim()),
                            );
                        }
                    });
                },
            );
        });
    let r = frame_resp.response.rect;
    ui.painter()
        .hline(r.x_range(), r.bottom(), hairline_stroke());
    actions
}

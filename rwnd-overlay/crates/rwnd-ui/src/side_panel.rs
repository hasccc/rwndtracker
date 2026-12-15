use egui::{vec2, RichText, Ui};
use rwnd_core::model::PlayerNote;

use crate::state::UiState;
use crate::theme::*;
use crate::widgets::{
    keycap, kv_row, mono, section_heading, tag_chip, toggle_switch, underline_tab,
};

pub const PANEL_WIDTH: f32 = 248.0;
const PANEL_PADDING: f32 = SPACE_MD;
pub const PANEL_GAP: f32 = 0.0;
pub const OUTER_WIDTH: f32 = PANEL_WIDTH + PANEL_PADDING * 2.0 + PANEL_GAP;

pub fn draw_panel(ui: &mut Ui, state: &mut UiState) -> Vec<PlayerNote> {
    let mut edited_notes: Vec<PlayerNote> = Vec::new();

    let frame = egui::Frame::new()
        .fill(card_bg(state.card_alpha))
        .inner_margin(egui::Margin::same(PANEL_PADDING as i8))
        .corner_radius(egui::CornerRadius::ZERO);

    let resp = frame.show(ui, |ui| {
        ui.set_width(PANEL_WIDTH);
        ui.set_height(crate::lobby_table::BOARD_HEIGHT - PANEL_PADDING * 2.0);
        ui.spacing_mut().item_spacing.y = SPACE_XS;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                draw_panel_inner(ui, state, &mut edited_notes);
            });
    });
    ui.painter().vline(
        resp.response.rect.left(),
        resp.response.rect.y_range(),
        hairline_stroke(),
    );

    edited_notes
}

fn profile_card(ui: &mut Ui, state: &UiState, player: &rwnd_core::model::LobbyPlayer) {
    use crate::{lobby_table::picture, state::Art};
    let a = &player.profile;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_SM;
        let (rect, _) = ui.allocate_exact_size(vec2(42.0, 42.0), egui::Sense::hover());
        if !picture(ui, state, &a.id, Art::Avatar, rect.center(), 40.0) {
            ui.painter().rect_filled(rect, RADIUS_SM, SURFACE_CONTROL);
            ui.painter().rect_stroke(
                rect,
                RADIUS_SM,
                hairline_stroke(),
                egui::epaint::StrokeKind::Middle,
            );
        }
        ui.vertical(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(&a.display_name)
                        .size(TYPE_LG)
                        .color(NUM_WHITE),
                )
                .truncate(),
            );
            ui.label(
                RichText::new(format!("Level {} · {} matches", a.level, a.matches_played))
                    .size(TYPE_SM)
                    .color(dim()),
            );
        });
    });
    ui.add_space(SPACE_SM);
    section_heading(ui, "Ranked");
    let rank = &a.ranked;
    for (key, value) in [
        ("Current", rank.badge.replace('-', " ").to_uppercase()),
        (
            "All-time",
            rank.best
                .as_deref()
                .unwrap_or("—")
                .replace('-', " ")
                .to_uppercase(),
        ),
        (
            "Peak RP",
            rank.peak.map_or_else(|| "—".into(), |v| v.to_string()),
        ),
        ("Headshots", format!("{:.1}%", 100.0 * a.hs_percent())),
    ] {
        kv_row(ui, key, &value, NUM_WHITE);
    }
    ui.add_space(SPACE_SM);
    section_heading(ui, "Most played");
    for (key, kind, op) in [
        ("ATK", Art::Attack, &player.most_used_attacker),
        ("DEF", Art::Defense, &player.most_used_defender),
    ] {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
            picture(ui, state, &a.id, kind, rect.center(), 24.0);
            ui.label(RichText::new(key).size(TYPE_SM).color(muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(op.as_ref().map_or("—", |o| &o.name))
                        .size(TYPE_SM)
                        .color(NUM_WHITE),
                );
            });
        });
    }
}

fn draw_panel_inner(ui: &mut Ui, state: &mut UiState, edited_notes: &mut Vec<PlayerNote>) {
    ui.set_width(PANEL_WIDTH);
    ui.vertical(|ui| {
        let tabs_resp = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_MD;
            if underline_tab(ui, "Profile & notes", !state.settings, vec2(106.0, 28.0)) {
                state.settings = false;
            }
            if underline_tab(ui, "Settings", state.settings, vec2(68.0, 28.0)) {
                state.settings = true;
            }
        });
        ui.painter().hline(
            tabs_resp.response.rect.x_range(),
            tabs_resp.response.rect.bottom() - 1.0,
            hairline_stroke(),
        );
        ui.add_space(SPACE_SM);

        if !state.settings {
            state.hotkey_capture = false;
            if let Some(p) = state
                .lobby
                .iter()
                .flat_map(|l| &l.players)
                .find(|p| Some(&p.profile.id) == state.selected.as_ref())
            {
                if !state.streamer_mode {
                    profile_card(ui, state, p);
                    ui.add_space(SPACE_XS);
                    ui.separator();
                    ui.add_space(SPACE_XS);
                }
            }

            ui.horizontal(|ui| {
                section_heading(ui, "Notes & tags");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some((until, ok)) = state.note_feedback {
                        let left = until - ui.input(|i| i.time);
                        if left > 0.0 {
                            let alpha = if state.reduced_motion {
                                1.0
                            } else {
                                (left * 5.0).min(1.0) as f32
                            };
                            ui.label(
                                RichText::new(if ok { "Saved" } else { "Save failed" })
                                    .size(TYPE_XS)
                                    .color(if ok { MINT } else { ROSE }.gamma_multiply(alpha)),
                            );
                            if left > 0.2 {
                                ui.ctx()
                                    .request_repaint_after(std::time::Duration::from_secs_f64(
                                        left - 0.2,
                                    ));
                            } else {
                                ui.ctx().request_repaint();
                            }
                        }
                    }
                });
            });
            if state.streamer_mode {
                ui.label(
                    RichText::new("Notes hidden in streamer mode")
                        .size(TYPE_SM)
                        .color(dim()),
                );
                return;
            }
            ui.horizontal(|ui| {
                let w = if state.tag_filter.is_empty() {
                    PANEL_WIDTH
                } else {
                    PANEL_WIDTH - 28.0
                };
                ui.add(
                    egui::TextEdit::singleline(&mut state.tag_filter)
                        .desired_width(w)
                        .hint_text("Filter lobby by tag…"),
                );
                if !state.tag_filter.is_empty()
                    && ui
                        .add(egui::Button::new("×").min_size(vec2(22.0, 20.0)))
                        .on_hover_text("Clear filter")
                        .clicked()
                {
                    state.tag_filter.clear();
                }
            });
            ui.add_space(SPACE_XS);

            match state.selected.clone() {
                Some(id) => {
                    let name = state
                        .lobby
                        .as_ref()
                        .and_then(|l| {
                            l.players
                                .iter()
                                .find(|p| p.profile.id == id)
                                .map(|p| p.profile.display_name.clone())
                        })
                        .unwrap_or_else(|| id.clone());

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(truncate_name(&name, 18))
                                .size(TYPE_BODY)
                                .color(NUM_WHITE)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("Local only").size(TYPE_XS).color(dim()));
                        });
                    });

                    let existing = state.notes.get(&id).cloned();
                    let mut note_text = existing
                        .as_ref()
                        .map(|n| n.note.clone())
                        .unwrap_or_default();
                    let resp = {
                        use egui::Widget as _;
                        egui::text_edit::TextEdit::multiline(&mut note_text)
                            .hint_text("Write a private note…")
                            .id(egui::Id::unique(("note", &id)))
                            .desired_width(PANEL_WIDTH)
                            .desired_rows(3)
                            .ui(ui)
                    };
                    if resp.changed() {
                        edited_notes.push(PlayerNote {
                            player_id: id.clone(),
                            note: note_text,
                            tags: existing.map(|n| n.tags).unwrap_or_default(),
                            updated_at: rwnd_core::now_unix(),
                        });
                    }

                    ui.add_space(SPACE_SM);
                    ui.horizontal(|ui| {
                        section_heading(ui, "Tags");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let add_resp = ui.add(
                                egui::TextEdit::singleline(&mut state.tag_input)
                                    .hint_text("+ add tag")
                                    .desired_width(104.0)
                                    .font(egui::FontId::new(
                                        TYPE_SM,
                                        egui::FontFamily::Proportional,
                                    )),
                            );
                            if add_resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                if let Some(tag) = UiState::normalize_tag(&state.tag_input) {
                                    let mut tags = state.tags_of(&id);
                                    if !tags.iter().any(|t| t == &tag) {
                                        tags.push(tag);
                                        state.set_tags(&id, tags);
                                    }
                                }
                                state.tag_input.clear();
                            }
                        });
                    });

                    let tags = state.tags_of(&id);
                    if tags.is_empty() {
                        ui.label(
                            RichText::new("No tags yet (e.g. \"stack\", \"duo\")")
                                .size(TYPE_SM)
                                .color(dim()),
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(SPACE_XS, SPACE_XS);
                            let mut remove: Option<String> = None;
                            for tag in &tags {
                                if tag_chip(ui, tag) {
                                    remove = Some(tag.clone());
                                    break;
                                }
                            }
                            if let Some(tag) = remove {
                                let mut next = tags.clone();
                                next.retain(|t| t != &tag);
                                state.set_tags(&id, next);
                            }
                        });
                    }
                }
                None => {
                    ui.label(
                        RichText::new(
                            "Select any player row to view details and save private notes.",
                        )
                        .size(TYPE_SM)
                        .color(dim()),
                    );
                }
            }
            return;
        }

        section_heading(ui, "Display");
        ui.add_space(SPACE_XS);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Opacity").size(TYPE_BODY).color(muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                mono(
                    ui,
                    format!("{:.0}%", state.card_alpha * 100.0),
                    TYPE_SM,
                    NUM_WHITE,
                );
                ui.add(
                    egui::Slider::new(&mut state.card_alpha, 0.5..=1.0)
                        .step_by(0.05)
                        .show_value(false),
                );
            });
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("UI scale").size(TYPE_BODY).color(muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_XS;
                if pref_button(ui, "+").clicked() {
                    state.ui_scale = (state.ui_scale + 0.25).min(1.5);
                }
                mono(ui, format!("{:.2}×", state.ui_scale), TYPE_SM, NUM_WHITE);
                if pref_button(ui, "−").clicked() {
                    state.ui_scale = (state.ui_scale - 0.25).max(0.75);
                }
            });
        });

        if let Some(next) = toggle_switch(ui, state.high_contrast, "High contrast") {
            state.high_contrast = next;
        }
        if let Some(next) = toggle_switch(ui, state.reduced_motion, "Reduce motion") {
            state.reduced_motion = next;
        }

        ui.add_space(SPACE_XS);
        ui.separator();
        ui.add_space(SPACE_XS);

        section_heading(ui, "Overlay");
        ui.label(
            RichText::new(if state.launcher_detected {
                "RWND launcher detected"
            } else {
                "RWND launcher not detected"
            })
            .size(TYPE_SM)
            .color(muted()),
        );
        ui.add_space(SPACE_XS);
        ui.input(|i| crate::state::apply_hotkey_capture(state, &i.events));
        ui.horizontal(|ui| {
            ui.label(RichText::new("Hotkey").size(TYPE_BODY).color(muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_XS;
                let (btn_label, btn_color) = if state.hotkey_capture {
                    ("Esc", AMBER_BRIGHT)
                } else {
                    ("Change", muted())
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(btn_label).size(TYPE_SM).color(btn_color))
                            .min_size(vec2(52.0, 22.0)),
                    )
                    .on_hover_text(if state.hotkey_capture {
                        "Press a key with Ctrl, Shift, Alt or Win. Esc cancels."
                    } else {
                        "Change global hotkey"
                    })
                    .clicked()
                {
                    state.hotkey_capture = !state.hotkey_capture;
                }
                keycap(
                    ui,
                    &state.hotkey_label,
                    if state.hotkey_conflict.is_some() {
                        ROSE
                    } else {
                        NUM_WHITE
                    },
                );
            });
        });

        if let Some(message) = &state.hotkey_conflict {
            ui.label(RichText::new(message.as_str()).size(TYPE_SM).color(AMBER));
        }

        ui.add_space(SPACE_SM);
        ui.separator();
        ui.add_space(SPACE_XS);
        if ui
            .add(
                egui::Button::new(
                    RichText::new("Quit RWND Tracker")
                        .size(TYPE_SM)
                        .color(muted()),
                )
                .min_size(vec2(PANEL_WIDTH, 26.0)),
            )
            .clicked()
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}

fn pref_button(ui: &mut Ui, glyph: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(glyph)
                .family(egui::FontFamily::Monospace)
                .size(TYPE_SM),
        )
        .min_size(vec2(24.0, 22.0)),
    )
}

fn truncate_name(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_name_works() {
        assert_eq!(truncate_name("corto", 10), "corto");
        assert_eq!(truncate_name("nombrelarguisimo", 8), "nombrel…");
    }
}

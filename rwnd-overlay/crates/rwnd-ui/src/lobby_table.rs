use crate::{
    header::HEADER_HEIGHT,
    icons::Icon,
    state::{Art, UiState},
    theme::*,
    widgets::{keycap, profile_tooltip_text, ws_dot},
};
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Ui};
use rwnd_core::model::{LobbyPlayer, TeamSide};

pub const WIDTH: f32 = 1044.;
pub const COMPACT_WIDTH: f32 = 752.;
const TEAM_RAIL: f32 = 76.;
const RANK_RAIL: f32 = 48.;
const HEAD: f32 = 30.;
const ROW: f32 = 42.;
const TEAM: f32 = HEAD + 5. * ROW;
const SUMMARY_HEIGHT: f32 = 58.;
const FOOTER_HEIGHT: f32 = 32.;
pub const BOARD_HEIGHT: f32 = 2. * TEAM + SUMMARY_HEIGHT + FOOTER_HEIGHT;
pub const HEIGHT: f32 = HEADER_HEIGHT + BOARD_HEIGHT;

const COMPACT_DROP_START: f32 = 480.;
const COMPACT_DROP_END: f32 = 770.;
const COMPACT_SHIFT: f32 = WIDTH - COMPACT_WIDTH;

const COLS: [(f32, &str); 11] = [
    (316., "LVL"),
    (372., "RANK"),
    (436., "RATING"),
    (506., "TOP"),
    (576., "MATCHES"),
    (654., "W / L"),
    (732., "WIN %"),
    (798., "K/D"),
    (862., "ATK"),
    (924., "DEF"),
    (998., "MAX RANK"),
];

pub fn width(compact: bool) -> f32 {
    if compact {
        COMPACT_WIDTH
    } else {
        WIDTH
    }
}

fn col(x: f32, compact: bool) -> f32 {
    if compact && x >= COMPACT_DROP_END {
        x - COMPACT_SHIFT
    } else {
        x
    }
}

fn label(ui: &Ui, pos: Pos2, value: impl ToString, size: f32, c: Color32) {
    ui.painter().text(
        pos,
        Align2::CENTER_CENTER,
        value,
        FontId::proportional(size),
        c,
    );
}

fn tone(side: TeamSide) -> Color32 {
    if side == TeamSide::Attack {
        TEAM_ATTACK
    } else {
        TEAM_DEFENSE
    }
}

fn fill(ui: &Ui, r: Rect, c: Color32) {
    ui.painter().rect_filled(r, 0., c);
}

fn band(ui: &mut Ui, width: f32, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(width, height), Sense::hover())
        .0
}

pub fn draw_lobby(ui: &mut Ui, state: &mut UiState) -> Option<String> {
    let width = width(state.compact);
    if state.filtered && state.lobby.as_ref().is_some_and(|l| l.players.is_empty()) {
        let r = band(ui, width, BOARD_HEIGHT);
        fill(ui, r, surface_alpha(state.card_alpha, SURFACE_ELEVATED));
        label(
            ui,
            r.center() - vec2(0., 12.),
            "No players found",
            TYPE_LG,
            NUM_WHITE,
        );
        label(
            ui,
            r.center() + vec2(0., 14.),
            "Try another name or return to Scoreboard",
            TYPE_BODY,
            muted(),
        );
        return None;
    }

    let mut clicked = None;
    let mut swap = false;
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.;
        let grouped = state.lobby.as_ref().is_some_and(|l| !l.match_id.is_empty());
        let rail = if grouped { TEAM_RAIL } else { RANK_RAIL };
        for (i, side) in state.ordered_sides().into_iter().enumerate() {
            if !grouped && i == 1 {
                break;
            }
            if i == 1 {
                let r = band(ui, width, SUMMARY_HEIGHT);
                summary(ui, state, r);
            }
            let card = band(
                ui,
                width,
                if grouped {
                    TEAM
                } else {
                    BOARD_HEIGHT - FOOTER_HEIGHT
                },
            );
            let p = ui.painter();

            fill(ui, card, surface_alpha(state.card_alpha, SURFACE_ELEVATED));
            let head = Rect::from_min_size(card.min, vec2(width, HEAD));
            fill(ui, head, surface_alpha(state.card_alpha, SURFACE_SUBHEADER));
            p.hline(head.x_range(), head.bottom(), hairline_stroke());

            let origin = head.left_center();
            p.text(
                origin + vec2(rail + 48., 0.),
                Align2::LEFT_CENTER,
                "PLAYER",
                FontId::proportional(TYPE_XS),
                dim(),
            );
            for (x, key) in COLS {
                if state.compact && (COMPACT_DROP_START..COMPACT_DROP_END).contains(&x) {
                    continue;
                }
                let x = col(x, state.compact);
                label(ui, origin + vec2(x, 0.), key, TYPE_XS, dim());
            }

            if grouped {
                let left = Rect::from_min_size(card.min, vec2(rail, TEAM));
                let live = state.lobby.as_ref().is_some_and(|l| l.is_live);
                let (id, icon, tag, base) = match side {
                    TeamSide::Attack => (
                        "atk",
                        Icon::Attack,
                        "ATTACKERS",
                        Color32::from_rgb(20, 74, 111),
                    ),
                    TeamSide::Defense => (
                        "def",
                        Icon::Defense,
                        "DEFENDERS",
                        Color32::from_rgb(133, 77, 28),
                    ),
                };
                fill(ui, left, surface_alpha(state.card_alpha, base));
                let mid = left.center();
                for y in [54., 76.] {
                    let start = pos2(left.left(), mid.y + y);
                    let end = pos2(left.right(), start.y - rail * 0.65);
                    let depth = vec2(0., 15.);
                    p.add(egui::Shape::convex_polygon(
                        vec![start, end, end + depth, start + depth],
                        Color32::from_white_alpha(13),
                        egui::Stroke::NONE,
                    ));
                }
                icon.paint(ui, mid - vec2(0., 16.), 40., NUM_WHITE);
                label(ui, mid + vec2(0., 21.), tag, TYPE_MD, NUM_WHITE);

                let flip = ui.interact(left, egui::Id::unique(("flip", id)), Sense::click());
                flip.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Swap teams")
                });
                if flip.hovered() || flip.has_focus() {
                    Icon::Swap.paint(ui, left.center_top() + vec2(0., 16.), 14., NUM_WHITE);
                }
                let hint = if live {
                    "Swap teams"
                } else {
                    "Swap teams\nSide labels follow scoreboard order. Round sides are unavailable."
                };
                if flip.on_hover_text(hint).clicked() {
                    swap = true;
                }
            }
            let mut players = state.lobby.iter().flat_map(|l| &l.players).filter(|a| {
                (!grouped || a.side == side) && state.matches_tag_filter(&a.profile.id)
            });
            let count = if grouped {
                state
                    .lobby
                    .iter()
                    .flat_map(|l| &l.players)
                    .filter(|p| p.side == side)
                    .count()
                    .clamp(1, 5)
            } else {
                10
            };
            let height = (card.height() - HEAD) / count as f32;
            for n in 0..count {
                let rect = Rect::from_min_size(
                    card.min + vec2(rail, HEAD + n as f32 * height),
                    vec2(width - rail, height),
                );
                if n > 0 {
                    p.hline(rect.x_range(), rect.top(), hairline_stroke());
                }
                if let Some(player) = players.next() {
                    if !grouped {
                        label(
                            ui,
                            rect.left_center() - vec2(rail * 0.5, 0.),
                            if player.is_self {
                                "YOU".into()
                            } else {
                                format!("{:02}", n + 1)
                            },
                            TYPE_XS,
                            dim(),
                        );
                    }
                    if row(ui, state, player, rect, rail) {
                        clicked = Some(player.profile.id.clone());
                    }
                } else if grouped {
                    label(
                        ui,
                        rect.left_center() + vec2(48., 0.),
                        "—",
                        TYPE_BODY,
                        dim(),
                    );
                }
            }
        }
        let r = band(ui, width, FOOTER_HEIGHT);
        footer(ui, state, r);
    });

    if swap {
        state.swap_card_order();
    }
    clicked
}

pub(crate) fn picture(
    ui: &Ui,
    state: &UiState,
    id: &str,
    kind: Art,
    center: Pos2,
    size: f32,
) -> bool {
    let Some(t) = state.pictures.get(id).and_then(|m| m.get(&kind)) else {
        return false;
    };
    let physical = t.resolution_vec2();
    let size = physical * (size / physical.max_elem());
    ui.painter().image(
        t.id(),
        Rect::from_center_size(center, size),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    true
}

fn row(ui: &Ui, state: &UiState, player: &LobbyPlayer, r: Rect, rail: f32) -> bool {
    let a = &player.profile;
    let id = &a.id;
    let masked = state.streamer_mode && player.is_self;
    let name = state.display_name(id, &a.display_name);
    let response = ui.interact(r, egui::Id::unique(("row", id)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let selected = state.selected.as_ref() == Some(id) && !state.panel_collapsed;

    if response.hovered() || response.has_focus() {
        fill(ui, r, surface_alpha(state.card_alpha, ROW_HOVER));
    } else if selected {
        fill(ui, r, surface_alpha(state.card_alpha, ROW_SELECTED));
    } else if player.is_self {
        fill(ui, r, surface_alpha(state.card_alpha, ROW_SELF));
    }
    if player.is_self || selected || response.has_focus() {
        let bar_color = if response.has_focus() || player.is_self {
            AMBER
        } else {
            border()
        };
        fill(
            ui,
            Rect::from_min_size(r.min, vec2(2., r.height())),
            bar_color,
        );
    }

    let at = |x| r.left_center() + vec2(col(x, state.compact) - rail, 0.);
    let p = ui.painter();
    let avatar = r.left_center() + vec2(24., 0.);
    let name_origin = r.left_center() + vec2(48., 0.);
    if masked || !picture(ui, state, id, Art::Avatar, avatar, 28.) {
        let av = Rect::from_center_size(avatar, vec2(28., 28.));
        p.rect_filled(av, RADIUS_SM, SURFACE_CONTROL);
        p.rect_stroke(
            av,
            RADIUS_SM,
            hairline_stroke(),
            egui::epaint::StrokeKind::Middle,
        );
        label(
            ui,
            avatar,
            name.chars().take(2).collect::<String>().to_uppercase(),
            TYPE_SM,
            muted(),
        );
    }

    p.with_clip_rect(Rect::from_min_max(
        pos2(name_origin.x, r.top()),
        pos2(at(248.).x, r.bottom()),
    ))
    .text(
        name_origin,
        Align2::LEFT_CENTER,
        truncate(&name, 18),
        FontId::proportional(TYPE_MD),
        if player.is_self {
            AMBER_BRIGHT
        } else {
            NUM_WHITE
        },
    );

    if state.has_local_info(id) && !state.streamer_mode {
        Icon::Note.paint(ui, at(260.), 13., AMBER);
    }
    if state.show_stacks && state.stack_group_of(id).is_some() {
        Icon::Stack.paint(ui, at(278.), 13., STACK);
    }

    let stat = |x, v: String, size, c| label(ui, at(x), v, size, c);
    stat(316., a.level.to_string(), TYPE_BODY, muted());
    if !picture(ui, state, id, Art::Current, at(372.), 32.) {
        label(
            ui,
            at(372.),
            rank_short(a.rank_tier),
            TYPE_SM,
            rank_color(a.rank_tier),
        );
    }
    stat(
        436.,
        a.rating_rp.map_or_else(|| "—".into(), |n| n.to_string()),
        TYPE_MD,
        NUM_WHITE,
    );
    if !state.compact {
        stat(
            506.,
            a.leaderboard_pos
                .map_or_else(|| "—".into(), |v| format!("#{v}")),
            TYPE_BODY,
            muted(),
        );
        stat(576., a.matches_played.to_string(), TYPE_BODY, muted());
        stat(
            654.,
            format!("{} / {}", a.wins, a.losses),
            TYPE_BODY,
            muted(),
        );
        stat(
            732.,
            format!("{:.1}%", a.win_rate() * 100.),
            TYPE_MD,
            NUM_WHITE,
        );
    }
    stat(798., format!("{:.2}", a.kd()), TYPE_MD, kd_color(a.kd()));

    for (x, kind, op) in [
        (862., Art::Attack, &player.most_used_attacker),
        (924., Art::Defense, &player.most_used_defender),
    ] {
        if !picture(ui, state, id, kind, at(x), 26.) {
            label(
                ui,
                at(x),
                op.as_ref()
                    .map_or_else(|| "—".into(), |o| truncate(&o.name, 8)),
                TYPE_SM,
                muted(),
            );
        }
    }

    let best = a.ranked.best.as_deref();
    let same = best == Some(&a.ranked.badge);
    if !picture(
        ui,
        state,
        id,
        if same { Art::Current } else { Art::Best },
        at(998.),
        32.,
    ) {
        label(
            ui,
            at(998.),
            best.filter(|b| *b != "unranked")
                .map_or_else(|| "—".into(), |b| truncate(b, 10)),
            TYPE_SM,
            muted(),
        );
    }

    let clicked = response.clicked();
    if !state.streamer_mode {
        response.on_hover_ui(|ui| {
            ui.label(profile_tooltip_text(a));
            let name = |op: &Option<rwnd_core::model::OperatorRef>| {
                op.as_ref().map_or_else(|| "—".into(), |o| o.name.clone())
            };
            ui.label(format!(
                "Most played   {} / {}",
                name(&player.most_used_attacker),
                name(&player.most_used_defender)
            ));
            ui.label(format!(
                "Rank   {}   ·   Max   {}   ·   Peak MMR   {}",
                a.ranked.badge,
                best.unwrap_or("—"),
                a.ranked.peak.map_or_else(|| "—".into(), |n| n.to_string())
            ));
        });
    }
    clicked
}

fn summary(ui: &Ui, state: &UiState, r: Rect) {
    fill(
        ui,
        r,
        surface_alpha(state.card_alpha.max(0.94), SURFACE_BASE),
    );
    let p = ui.painter();
    p.hline(r.x_range(), r.top(), hairline_stroke());
    p.hline(r.x_range(), r.bottom(), hairline_stroke());

    let at = |x, y| r.left_center() + vec2(x, y);
    let sides = state.ordered_sides();
    let live = !state.rounds.is_empty();
    let div_x = r.width() - 324.;

    if live {
        p.text(
            at(SPACE_MD, -8.),
            Align2::LEFT_CENTER,
            "ROUNDS",
            FontId::proportional(TYPE_XS),
            muted(),
        );
        p.text(
            at(SPACE_MD, 9.),
            Align2::LEFT_CENTER,
            "RANKED",
            FontId::proportional(TYPE_XS),
            dim(),
        );
        let slots = state.rounds.len().clamp(6, 9);
        let span = (div_x - 96.).max(140.);
        for n in 0..slots {
            let x = 92. + (n as f32 + 0.5) * span / slots as f32;
            label(ui, at(x, 0.), format!("R{:02}", n + 1), TYPE_XS, dim());
            for (i, side) in sides.iter().enumerate() {
                let (value, color) = match state.rounds.get(n) {
                    Some(winner) if winner == side => ("W", tone(*side)),
                    Some(_) => ("L", dim()),
                    None => ("—", dim()),
                };
                label(
                    ui,
                    at(x, if i == 0 { -16. } else { 16. }),
                    value,
                    TYPE_SM,
                    color,
                );
            }
        }
    } else {
        p.text(
            at(SPACE_MD, -7.),
            Align2::LEFT_CENTER,
            "TEAM COMPARISON",
            FontId::proportional(TYPE_XS),
            muted(),
        );
        p.text(
            at(SPACE_MD, 9.),
            Align2::LEFT_CENTER,
            "Published scoreboard · season averages",
            FontId::proportional(TYPE_SM),
            dim(),
        );
    }

    p.vline(at(div_x, 0.).x, r.y_range().shrink(8.), hairline_stroke());

    let cell_width = 71.;
    let col_xs = [0., 1., 2., 3.].map(|i| div_x + 14. + cell_width * 0.5 + i * (cell_width + 5.));
    for (x, key) in col_xs.iter().zip(["AVG M", "AVG K/D", "AVG KPM", "AVG WR"]) {
        label(ui, at(*x, 0.), key, TYPE_XS, muted());
    }

    for (i, side) in sides.into_iter().enumerate() {
        let mut totals = [0.; 4];
        let mut count = 0.;
        for player in state
            .lobby
            .iter()
            .flat_map(|l| &l.players)
            .filter(|p| p.side == side && state.matches_tag_filter(&p.profile.id))
        {
            let a = &player.profile;
            count += 1.;
            for (sum, x) in totals.iter_mut().zip([
                a.matches_played as f32,
                a.kd(),
                a.kills_per_match(),
                a.win_rate() * 100.,
            ]) {
                *sum += x;
            }
        }
        let y = if i == 0 { -16.5 } else { 16.5 };
        let background = match side {
            TeamSide::Attack => Color32::from_rgb(43, 79, 103),
            TeamSide::Defense => Color32::from_rgb(105, 71, 41),
        };
        for (j, x) in col_xs.iter().enumerate() {
            let v = if count == 0. {
                "—".into()
            } else {
                let v = totals[j] / count;
                match j {
                    0 => format!("{v:.0}"),
                    3 => format!("{v:.1}%"),
                    _ => format!("{v:.2}"),
                }
            };
            let center = at(*x, y);
            fill(
                ui,
                Rect::from_center_size(center, vec2(cell_width, 19.)),
                surface_alpha(state.card_alpha.max(0.94), background),
            );
            label(ui, center, v, TYPE_MD, NUM_WHITE);
        }
    }
}

fn footer(ui: &mut Ui, state: &mut UiState, r: Rect) {
    fill(
        ui,
        r,
        surface_alpha(state.card_alpha.max(0.94), SURFACE_BASE),
    );
    ui.painter().hline(r.x_range(), r.top(), hairline_stroke());

    let t = if state.reduced_motion {
        u8::from(state.interactive) as f32
    } else {
        ui.ctx()
            .animate_bool_with_time(egui::Id::unique("edit"), state.interactive, 0.14)
    };
    let mode_color = muted().lerp_to_gamma(AMBER_BRIGHT, t);

    let inner = r.shrink2(vec2(SPACE_MD, 0.));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.allocate_ui_with_layout(
            inner.size(),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_SM;
                let (icon_rect, _) = ui.allocate_exact_size(vec2(14., 14.), Sense::hover());
                if state.interactive {
                    Icon::Pointer
                } else {
                    Icon::View
                }
                .paint(ui, icon_rect.center(), 14., mode_color);

                ui.label(
                    egui::RichText::new(if state.desktop {
                        "DESKTOP"
                    } else if state.interactive {
                        "INTERACTIVE"
                    } else {
                        "CLICK-THROUGH"
                    })
                    .size(TYPE_XS)
                    .color(mode_color),
                );

                keycap(
                    ui,
                    &state.hotkey_label,
                    if state.hotkey_conflict.is_some() {
                        ROSE
                    } else {
                        NUM_WHITE
                    },
                );

                let status = if state.loading {
                    "Loading profiles…"
                } else if state.last_error.is_some() {
                    state
                        .last_error
                        .as_deref()
                        .filter(|e| e.len() < 45)
                        .unwrap_or("Lookup incomplete · hover for details")
                } else if !state.map.is_empty() {
                    "Season stats · last published roster"
                } else {
                    "RWND.GG · Ranked"
                };
                let status_resp = ui.add(
                    egui::Label::new(egui::RichText::new(status).size(TYPE_SM).color(dim()))
                        .truncate(),
                );
                if let Some(e) = &state.last_error {
                    status_resp.on_hover_text(e);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_SM;
                    if state.desktop
                        && ui
                            .selectable_label(
                                state.show_next,
                                if state.show_next {
                                    "Cancel show in game"
                                } else {
                                    "Show in game"
                                },
                            )
                            .on_hover_text("Open once when you switch back to RWND")
                            .clicked()
                    {
                        state.show_next = !state.show_next;
                    }
                    let ws = match state.ws_status {
                        rwnd_core::state::WsStatus::Connected => "Connected",
                        rwnd_core::state::WsStatus::Connecting => "Connecting…",
                        rwnd_core::state::WsStatus::Degraded => "Delayed",
                        _ => {
                            if state.desktop {
                                "Esc to minimize"
                            } else {
                                "Esc to hide"
                            }
                        }
                    };
                    ui.label(egui::RichText::new(ws).size(TYPE_SM).color(muted()));
                    if state.ws_status != rwnd_core::state::WsStatus::Offline {
                        ws_dot(ui, state.ws_status);
                    }
                });
            },
        );
    });
}

fn truncate(s: &str, max: usize) -> String {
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
    fn truncate_adds_ellipsis() {
        assert_eq!(truncate("abcdef", 6), "abcdef");
        assert_eq!(truncate("abcdefg", 4), "abc…");
    }
}

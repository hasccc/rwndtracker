use egui::{epaint::Shape, pos2, vec2, Color32, FontFamily, RichText, Sense, Stroke, Ui};
use rwnd_core::model::{MatchSummary, OperatorRef, PlayerProfile, RankTier};

use crate::theme::{self, *};

fn hsv_color(h: f32, s: f32, v: f32) -> Color32 {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i as u32 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

fn hash_name(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn stencil_title(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.label(
        RichText::new(text.to_uppercase())
            .family(theme::f_stencil())
            .size(size)
            .color(color)
            .extra_letter_spacing(1.4),
    );
}

pub fn section_heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .family(FontFamily::Proportional)
            .size(TYPE_XS)
            .color(muted())
            .extra_letter_spacing(0.9),
    );
}

pub fn underline_tab(ui: &mut Ui, label: &str, active: bool, min_size: egui::Vec2) -> bool {
    let resp = ui.add(
        egui::Button::new(
            RichText::new(label)
                .family(FontFamily::Proportional)
                .size(TYPE_MD)
                .color(if active { NUM_WHITE } else { muted() }),
        )
        .frame(false)
        .min_size(min_size),
    );
    if active {
        ui.painter().hline(
            resp.rect.x_range(),
            resp.rect.bottom() - 1.0,
            Stroke::new(2.0, AMBER_BRIGHT),
        );
    } else if resp.hovered() || resp.has_focus() {
        ui.painter().hline(
            resp.rect.x_range(),
            resp.rect.bottom() - 1.0,
            Stroke::new(1.0, border()),
        );
    }
    resp.clicked()
}

pub fn keycap(ui: &mut Ui, text: &str, fg: Color32) {
    let font = egui::FontId::new(TYPE_XS, FontFamily::Monospace);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, fg);
    let pad = vec2(6.0, 2.5);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let r = egui::CornerRadius::same(RADIUS_SM);
    ui.painter().add(Shape::rect_filled(rect, r, SURFACE_INPUT));
    ui.painter().add(Shape::rect_stroke(
        rect,
        r,
        border_stroke(),
        egui::epaint::StrokeKind::Middle,
    ));
    ui.painter().add(Shape::galley(rect.min + pad, galley, fg));
}

pub fn kv_row(ui: &mut Ui, key: &str, value: &str, value_color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).size(TYPE_SM).color(muted()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).size(TYPE_SM).color(value_color));
        });
    });
}

pub fn mono(ui: &mut Ui, text: impl std::fmt::Display, size: f32, color: Color32) {
    ui.label(
        RichText::new(text.to_string())
            .family(FontFamily::Monospace)
            .size(size)
            .color(color),
    );
}

pub fn avatar(ui: &mut Ui, name: &str, diameter: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::hover());
    let hue = (hash_name(name) % 360) as f32 / 360.0;
    let fill = hsv_color(hue, 0.35, 0.32);
    let center = rect.center();
    ui.painter()
        .add(Shape::circle_filled(center, diameter / 2.0, fill));
    ui.painter().add(Shape::circle_stroke(
        center,
        diameter / 2.0,
        Stroke::new(1.0, border()),
    ));
    let initials: String = name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let galley = ui.painter().layout_no_wrap(
        initials,
        egui::FontId::proportional(diameter * 0.42),
        NUM_WHITE,
    );
    ui.painter().add(Shape::galley(
        pos2(
            center.x - galley.size().x / 2.0,
            center.y - galley.size().y / 2.0,
        ),
        galley,
        NUM_WHITE,
    ));
}

pub fn level_pill(ui: &mut Ui, level: u32) {
    let text = format!("L{level}");
    let font = egui::FontId::new(TYPE_XS, FontFamily::Monospace);
    let galley = ui.painter().layout_no_wrap(text, font, muted());
    let pad = vec2(5.0, 1.5);
    let size = galley.size() + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let r = egui::CornerRadius::same(RADIUS_SM);
    ui.painter()
        .add(Shape::rect_filled(rect, r, SURFACE_CONTROL));
    ui.painter().add(Shape::rect_stroke(
        rect,
        r,
        border_stroke(),
        egui::epaint::StrokeKind::Middle,
    ));
    ui.painter().add(Shape::galley(
        pos2(rect.min.x + pad.x, rect.min.y + pad.y),
        galley,
        muted(),
    ));
}

pub fn rank_badge(ui: &mut Ui, tier: RankTier, rp: Option<i64>, compact: bool) {
    let color = theme::rank_color(tier);
    let size = if compact { 8.0 } else { 10.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(size + 4.0, size + 4.0), Sense::hover());
    let c = rect.center();
    ui.painter().add(Shape::convex_polygon(
        vec![
            pos2(c.x, c.y - size / 2.0),
            pos2(c.x + size / 2.0, c.y),
            pos2(c.x, c.y + size / 2.0),
            pos2(c.x - size / 2.0, c.y),
        ],
        color,
        Stroke::NONE,
    ));
    ui.label(
        RichText::new(theme::rank_short(tier))
            .family(FontFamily::Monospace)
            .size(TYPE_XS)
            .color(color),
    );
    if let Some(rp) = rp {
        mono(ui, rp, TYPE_SM, NUM_WHITE);
    }
}

pub fn operator_icon(ui: &mut Ui, op: &OperatorRef) {
    let size = 18.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let hue = (hash_name(&op.id) % 360) as f32 / 360.0;
    let fill = hsv_color(hue, 0.38, 0.34);
    let r = egui::CornerRadius::same(RADIUS_SM);
    ui.painter().add(Shape::rect_filled(rect, r, fill));
    ui.painter().add(Shape::rect_stroke(
        rect,
        r,
        border_stroke(),
        egui::epaint::StrokeKind::Middle,
    ));
    let initials: String = op
        .name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let galley = ui.painter().layout_no_wrap(
        initials,
        egui::FontId::new(8.5, FontFamily::Monospace),
        NUM_WHITE,
    );
    ui.painter().add(Shape::galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        NUM_WHITE,
    ));
    resp.on_hover_text(format!("{} — most used", op.name));
}

pub fn ws_dot(ui: &mut Ui, status: rwnd_core::state::WsStatus) {
    let (rgb, alpha) = status.dot_color();
    let color = Color32::from_rgba_unmultiplied(
        (rgb[0] * 255.0) as u8,
        (rgb[1] * 255.0) as u8,
        (rgb[2] * 255.0) as u8,
        (alpha * 255.0) as u8,
    );
    let size = 6.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(size + 2.0, size + 2.0), Sense::hover());
    ui.painter()
        .add(Shape::circle_filled(rect.center(), size / 2.0, color));
    let label = match status {
        rwnd_core::state::WsStatus::Connected => "Connected",
        rwnd_core::state::WsStatus::Connecting => "Connecting…",
        rwnd_core::state::WsStatus::Degraded => "Cached data",
        rwnd_core::state::WsStatus::Offline => "Offline",
    };
    resp.on_hover_text(label);
}

pub fn note_icon(ui: &mut Ui, has_note: bool) {
    let size = 6.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(size + 2.0, size + 2.0), Sense::hover());
    if has_note {
        ui.painter()
            .add(Shape::circle_filled(rect.center(), size / 2.0, AMBER));
        resp.on_hover_text("Has private local note or tags");
    } else {
        ui.painter().add(Shape::circle_stroke(
            rect.center(),
            size / 2.0,
            border_stroke(),
        ));
    }
}

pub fn tag_chip(ui: &mut Ui, tag: &str) -> bool {
    let text_font = egui::FontId::new(TYPE_XS, FontFamily::Proportional);
    let cross_font = egui::FontId::new(TYPE_SM, FontFamily::Proportional);
    let text_galley = ui
        .painter()
        .layout_no_wrap(tag.to_string(), text_font, NUM_WHITE);
    let cross_galley = ui
        .painter()
        .layout_no_wrap("×".to_string(), cross_font, muted());

    let pad = vec2(7.0, 3.0);
    let gap = 6.0;
    let w = pad.x * 2.0 + text_galley.size().x + gap + cross_galley.size().x;
    let h = pad.y * 2.0 + text_galley.size().y.max(cross_galley.size().y);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());

    let r = egui::CornerRadius::same(RADIUS_SM);
    ui.painter()
        .add(Shape::rect_filled(rect, r, SURFACE_CONTROL));
    ui.painter().add(Shape::rect_stroke(
        rect,
        r,
        border_stroke(),
        egui::epaint::StrokeKind::Middle,
    ));
    ui.painter().add(Shape::galley(
        pos2(
            rect.min.x + pad.x,
            rect.center().y - text_galley.size().y / 2.0,
        ),
        text_galley,
        NUM_WHITE,
    ));

    let cross_hit = egui::Rect::from_min_max(
        pos2(rect.max.x - pad.x - cross_galley.size().x - 3.0, rect.min.y),
        rect.max,
    );
    let cross_resp = ui.interact(
        cross_hit,
        ui.scope_id().with(("rwnd_tag_cross", tag)),
        Sense::click(),
    );
    cross_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Remove tag"));
    let cross_color = if cross_resp.hovered() || cross_resp.has_focus() {
        ROSE
    } else {
        dim()
    };
    ui.painter().text(
        pos2(
            rect.max.x - pad.x - cross_galley.size().x / 2.0,
            rect.center().y,
        ),
        egui::Align2::CENTER_CENTER,
        "×",
        egui::FontId::new(TYPE_SM, FontFamily::Proportional),
        cross_color,
    );
    let removed = cross_resp.clicked();
    cross_resp.on_hover_text("Remove tag");
    removed
}

pub fn leaderboard_badge(ui: &mut Ui, pos: Option<u32>) {
    match pos {
        Some(p) if p <= 50 => {
            ui.label(
                RichText::new(format!("#{p}"))
                    .family(FontFamily::Monospace)
                    .size(TYPE_XS)
                    .color(AMBER_BRIGHT),
            );
        }
        Some(p) => {
            mono(ui, format!("#{p}"), TYPE_XS, dim());
        }
        None => {}
    }
}

pub fn kd_label(ui: &mut Ui, kd: f32) {
    mono(ui, format!("{kd:.2}"), TYPE_SM, theme::kd_color(kd));
}

pub fn time_ago(then: i64, now: i64) -> String {
    let secs = (now - then).max(0);
    if secs < 60 {
        "Just now".to_string()
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86_400)
    }
}

pub fn match_tooltip_text(m: &MatchSummary) -> String {
    format!(
        "{} · {}\n{} / {} / {} K/D/A · {}{} RP · {}",
        theme::match_label(m.result),
        theme::mode_short(m.mode),
        m.kills,
        m.deaths,
        m.assists,
        if m.rp_delta > 0 { "+" } else { "" },
        m.rp_delta,
        time_ago(m.played_at, rwnd_core::now_unix()),
    )
}

pub fn match_chip(ui: &mut Ui, m: &MatchSummary) {
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 18.0), Sense::hover());
    let color = theme::match_color(m.result);
    let r = egui::CornerRadius::same(RADIUS_SM);
    ui.painter().add(Shape::rect_filled(rect, r, color));
    let ink = SURFACE_INPUT;
    let galley = ui.painter().layout_no_wrap(
        theme::match_letter(m.result).to_string(),
        egui::FontId::new(TYPE_XS, FontFamily::Monospace),
        ink,
    );
    ui.painter().add(Shape::galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        ink,
    ));
    resp.on_hover_text(match_tooltip_text(m));
}

pub fn stack_badge(ui: &mut Ui, count: usize) {
    let n = count.max(2);
    let r = 3.2;
    let step = 4.2;
    let w = (n - 1) as f32 * step + r * 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, r * 2.0), Sense::hover());
    let cy = rect.center().y;
    for i in 0..n {
        let cx = rect.min.x + r + i as f32 * step;
        ui.painter()
            .add(Shape::circle_filled(pos2(cx, cy), r + 0.8, CARD_BG));
        ui.painter()
            .add(Shape::circle_filled(pos2(cx, cy), r, STACK));
    }
}

pub fn toggle_switch(ui: &mut Ui, on: bool, label: &str) -> Option<bool> {
    let mut result = None;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .family(FontFamily::Proportional)
                .size(TYPE_BODY)
                .color(muted()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 16.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, on, label));
            let track = if on {
                Color32::from_rgba_unmultiplied(AMBER.r(), AMBER.g(), AMBER.b(), 85)
            } else {
                SURFACE_INPUT
            };
            let edge = if resp.has_focus() {
                AMBER_BRIGHT
            } else if on || resp.hovered() {
                AMBER
            } else {
                border()
            };
            let radius = egui::CornerRadius::same(8);
            ui.painter().add(Shape::rect_filled(rect, radius, track));
            ui.painter().add(Shape::rect_stroke(
                rect,
                radius,
                Stroke::new(if resp.has_focus() { 1.5 } else { 1.0 }, edge),
                egui::epaint::StrokeKind::Middle,
            ));
            let knob_r = 5.5;
            let cx = if on {
                rect.max.x - knob_r - 2.0
            } else {
                rect.min.x + knob_r + 2.0
            };
            let knob = if on { AMBER_BRIGHT } else { dim() };
            ui.painter().add(Shape::circle_filled(
                pos2(cx, rect.center().y),
                knob_r,
                knob,
            ));
            if resp.clicked() {
                result = Some(!on);
            }
        });
    });
    result
}

pub fn profile_tooltip_text(p: &PlayerProfile) -> String {
    let mut s = format!(
        "{} · LVL {}\n{}W-{}L-{}A · {} matches\nK/D {:.2} · HS {:.0}% · K/M {:.1}",
        p.display_name,
        p.level,
        p.wins,
        p.losses,
        p.abandons,
        p.matches_played,
        p.kd(),
        p.hs_percent() * 100.0,
        p.kills_per_match(),
    );
    if let Some(pos) = p.leaderboard_pos {
        s.push_str(&format!("\nLeaderboard: #{pos}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic() {
        assert_eq!(hash_name("ViperStrike"), hash_name("ViperStrike"));
        assert_ne!(hash_name("ViperStrike"), hash_name("GhostRidge"));
    }

    #[test]
    fn time_ago_buckets() {
        let now = 1_000_000;
        assert_eq!(time_ago(now - 10, now), "Just now");
        assert_eq!(time_ago(now - 59 * 60, now), "59m ago");
        assert_eq!(time_ago(now - 2 * 3600, now), "2h ago");
        assert_eq!(time_ago(now - 3 * 86_400, now), "3d ago");
        assert_eq!(time_ago(now + 100, now), "Just now");
    }
}

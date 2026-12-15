use std::sync::Arc;

use egui::epaint::text::{FontTweak, VariationCoords};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};

pub const SURFACE_BASE: Color32 = Color32::from_rgb(16, 18, 21);
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(21, 24, 29);
pub const SURFACE_SUBHEADER: Color32 = Color32::from_rgb(25, 29, 35);
pub const SURFACE_INPUT: Color32 = Color32::from_rgb(12, 14, 17);
pub const SURFACE_CONTROL: Color32 = Color32::from_rgb(28, 32, 39);
pub const SURFACE_CONTROL_HOVER: Color32 = Color32::from_rgb(36, 41, 50);

pub const CARD_BG: Color32 = SURFACE_ELEVATED;
pub const BORDER: Color32 = Color32::from_rgb(54, 60, 71);
pub const HAIRLINE: Color32 = Color32::from_rgb(34, 39, 47);
pub const AMBER: Color32 = Color32::from_rgb(232, 162, 68);
pub const AMBER_BRIGHT: Color32 = Color32::from_rgb(244, 184, 96);
pub const AMBER_ACTIVE_BG: Color32 = Color32::from_rgb(44, 35, 22);
pub const NUM_WHITE: Color32 = Color32::from_rgb(235, 236, 238);
pub const MUTED: Color32 = Color32::from_rgb(164, 171, 182);
pub const DIM: Color32 = Color32::from_rgb(128, 135, 146);
pub const GREEN: Color32 = Color32::from_rgb(76, 175, 80);
pub const ROSE: Color32 = Color32::from_rgb(224, 106, 96);
pub const MINT: Color32 = Color32::from_rgb(102, 196, 144);
pub const ROW_HOVER: Color32 = Color32::from_rgb(29, 33, 40);
pub const ROW_SELF: Color32 = Color32::from_rgb(28, 29, 32);
pub const ROW_SELECTED: Color32 = Color32::from_rgb(33, 38, 46);
pub const STACK: Color32 = Color32::from_rgb(150, 136, 226);
pub const TEAM_ATTACK: Color32 = Color32::from_rgb(82, 166, 224);
pub const TEAM_DEFENSE: Color32 = Color32::from_rgb(224, 148, 72);

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

pub const RADIUS_SM: u8 = 3;
pub const RADIUS_MD: u8 = 5;

pub const TYPE_XS: f32 = 10.5;
pub const TYPE_SM: f32 = 11.5;
pub const TYPE_BODY: f32 = 12.5;
pub const TYPE_MD: f32 = 13.5;
pub const TYPE_LG: f32 = 15.0;
pub const TYPE_BRAND: f32 = 20.0;

pub const CARD_ALPHA: f32 = 0.90;

static HIGH_CONTRAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const BORDER_HC: Color32 = Color32::from_rgb(90, 102, 118);
const HAIRLINE_HC: Color32 = Color32::from_rgb(64, 74, 88);
const MUTED_HC: Color32 = Color32::from_rgb(220, 225, 232);
const DIM_HC: Color32 = Color32::from_rgb(196, 203, 212);

pub fn set_high_contrast(on: bool) {
    HIGH_CONTRAST.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn high_contrast() -> bool {
    HIGH_CONTRAST.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn border() -> Color32 {
    if high_contrast() {
        BORDER_HC
    } else {
        BORDER
    }
}

pub fn hairline() -> Color32 {
    if high_contrast() {
        HAIRLINE_HC
    } else {
        HAIRLINE
    }
}

pub fn muted() -> Color32 {
    if high_contrast() {
        MUTED_HC
    } else {
        MUTED
    }
}

pub fn dim() -> Color32 {
    if high_contrast() {
        DIM_HC
    } else {
        DIM
    }
}

pub fn surface_alpha(alpha: f32, base: Color32) -> Color32 {
    let alpha = if high_contrast() {
        alpha.max(0.96)
    } else {
        alpha
    };
    let a = (alpha.clamp(0.5, 1.0) * 255.0) as u8;
    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), a)
}

pub fn card_bg(alpha: f32) -> Color32 {
    surface_alpha(alpha, CARD_BG)
}

pub fn border_stroke() -> Stroke {
    Stroke::new(1.0, border())
}

pub fn hairline_stroke() -> Stroke {
    Stroke::new(1.0, hairline())
}

pub fn kd_color(kd: f32) -> Color32 {
    if kd >= 1.5 {
        MINT
    } else if kd >= 1.0 {
        NUM_WHITE
    } else {
        ROSE
    }
}

pub fn match_color(result: rwnd_core::model::MatchResult) -> Color32 {
    use rwnd_core::model::MatchResult::*;
    match result {
        Win => MINT,
        Loss => ROSE,
        Draw | Abandoned => Color32::from_rgb(142, 148, 158),
        Unknown => dim(),
    }
}

pub fn match_letter(result: rwnd_core::model::MatchResult) -> &'static str {
    use rwnd_core::model::MatchResult::*;
    match result {
        Win => "W",
        Loss => "L",
        Draw => "D",
        Abandoned => "A",
        Unknown => "?",
    }
}

pub fn match_label(result: rwnd_core::model::MatchResult) -> &'static str {
    use rwnd_core::model::MatchResult::*;
    match result {
        Win => "WIN",
        Loss => "LOSS",
        Draw => "DRAW",
        Abandoned => "ABANDON",
        Unknown => "NO RESULT",
    }
}

pub fn mode_short(mode: rwnd_core::model::GameMode) -> &'static str {
    use rwnd_core::model::GameMode::*;
    match mode {
        Ranked => "RANKED",
        Casual => "CASUAL",
        Event => "EVENT",
        Unknown => "—",
    }
}

pub fn rank_color(tier: rwnd_core::model::RankTier) -> Color32 {
    use rwnd_core::model::RankTier::*;
    match tier {
        Unranked => dim(),
        Copper => ROSE,
        Emerald => MINT,
        Bronze => Color32::from_rgb(222, 155, 107),
        Silver => Color32::from_rgb(170, 178, 189),
        Gold => AMBER_BRIGHT,
        Platinum => Color32::from_rgb(94, 200, 189),
        Diamond => Color32::from_rgb(116, 156, 235),
        Champion => Color32::from_rgb(235, 96, 96),
        Legend => Color32::from_rgb(190, 130, 255),
        Unknown => dim(),
    }
}

pub fn rank_short(tier: rwnd_core::model::RankTier) -> &'static str {
    use rwnd_core::model::RankTier::*;
    match tier {
        Unranked => "—",
        Copper => "COP",
        Emerald => "EMR",
        Bronze => "BRZ",
        Silver => "SLV",
        Gold => "GLD",
        Platinum => "PLT",
        Diamond => "DIA",
        Champion => "CHM",
        Legend => "LGD",
        Unknown => "?",
    }
}

const SAIRA_STENCIL: &[u8] = include_bytes!("../../../assets/fonts/SairaStencil.ttf");
const SAIRA: &[u8] = include_bytes!("../../../assets/fonts/Saira.ttf");

pub const STENCIL_FAMILY: &str = "RWNDStencil";

pub fn f_stencil() -> FontFamily {
    FontFamily::Name(STENCIL_FAMILY.into())
}

pub fn install_fonts(defs: &mut FontDefinitions) {
    let saira = Arc::new(FontData::from_static(SAIRA).tweak(FontTweak {
        coords: VariationCoords::new([("wght", 450.0), ("wdth", 100.0)]),
        ..Default::default()
    }));
    let stencil = Arc::new(FontData::from_static(SAIRA_STENCIL).tweak(FontTweak {
        coords: VariationCoords::new([("wght", 700.0), ("wdth", 85.0)]),
        ..Default::default()
    }));

    defs.font_data.insert(
        "Barlow".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/BarlowSemiCondensed-SemiBold.ttf"
        ))),
    );
    defs.font_data.insert("Saira".into(), saira);
    defs.font_data.insert("SairaStencil".into(), stencil);

    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Saira".into());

    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Barlow".into());
    defs.families
        .entry(f_stencil())
        .or_default()
        .push("SairaStencil".into());
}

pub fn apply_text_styles(style: &mut egui::Style) {
    use egui::FontFamily::{Monospace, Proportional};

    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(TYPE_XS, Proportional));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(TYPE_BODY, Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(TYPE_SM, Proportional));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(TYPE_MD, Proportional));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::new(TYPE_SM, Monospace));
}

pub fn apply_widget_styles(style: &mut egui::Style) {
    use egui::style::{Selection, WidgetVisuals};

    let v = &mut style.visuals;

    v.text_cursor.stroke = Stroke::new(1.5, AMBER_BRIGHT);

    v.selection = Selection {
        bg_fill: Color32::from_rgba_unmultiplied(AMBER.r(), AMBER.g(), AMBER.b(), 64),
        stroke: Stroke::new(1.0, AMBER),
    };

    v.hyperlink_color = AMBER;
    v.weak_text_color = Some(dim());
    v.warn_fg_color = AMBER_BRIGHT;
    v.error_fg_color = ROSE;

    v.text_edit_bg_color = Some(SURFACE_INPUT);

    fn wv(weak_bg: Color32, bg: Color32, stroke: Stroke, fg: Stroke, radius: u8) -> WidgetVisuals {
        WidgetVisuals {
            weak_bg_fill: weak_bg,
            bg_fill: bg,
            bg_stroke: stroke,
            corner_radius: egui::CornerRadius::same(radius),
            fg_stroke: fg,
            expansion: 0.0,
        }
    }

    v.widgets.noninteractive = wv(
        SURFACE_ELEVATED,
        SURFACE_ELEVATED,
        hairline_stroke(),
        Stroke::new(1.0, muted()),
        RADIUS_MD,
    );
    v.widgets.inactive = wv(
        SURFACE_CONTROL,
        SURFACE_CONTROL,
        border_stroke(),
        Stroke::new(1.0, NUM_WHITE),
        RADIUS_SM,
    );
    v.widgets.hovered = wv(
        SURFACE_CONTROL_HOVER,
        SURFACE_CONTROL_HOVER,
        Stroke::new(1.0, muted()),
        Stroke::new(1.25, NUM_WHITE),
        RADIUS_SM,
    );
    v.widgets.active = wv(
        AMBER_ACTIVE_BG,
        AMBER_ACTIVE_BG,
        Stroke::new(1.0, AMBER),
        Stroke::new(1.5, AMBER_BRIGHT),
        RADIUS_SM,
    );
    v.widgets.open = wv(
        SURFACE_CONTROL,
        SURFACE_CONTROL,
        Stroke::new(1.0, AMBER),
        Stroke::new(1.0, NUM_WHITE),
        RADIUS_SM,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_embed_and_defs_build() {
        let mut defs = FontDefinitions::default();
        install_fonts(&mut defs);
        assert!(defs.font_data.contains_key("Saira"));
        assert!(defs.font_data.contains_key("SairaStencil"));
        assert_eq!(
            defs.families[&f_stencil()],
            vec!["SairaStencil".to_string()]
        );
        assert_eq!(defs.families[&FontFamily::Proportional][0], "Barlow");
    }

    #[test]
    fn stencil_font_is_variable() {
        let data = FontData::from_static(SAIRA_STENCIL);
        let axes = data.variation_axes();
        assert!(
            axes.iter().any(|a| a.tag == "wght"),
            "Saira Stencil debe ser variable (eje wght)"
        );
    }

    #[test]
    fn kd_thresholds() {
        assert_eq!(kd_color(2.0), MINT);
        assert_eq!(kd_color(1.0), NUM_WHITE);
        assert_eq!(kd_color(0.9), ROSE);
    }

    #[test]
    fn card_alpha_clamps() {
        assert_eq!(card_bg(0.1).a(), (0.5 * 255.0) as u8);
        assert_eq!(card_bg(2.0).a(), 255);
    }

    #[test]
    fn match_visuals_map() {
        use rwnd_core::model::{GameMode, MatchResult};
        assert_eq!(match_letter(MatchResult::Win), "W");
        assert_eq!(match_letter(MatchResult::Loss), "L");
        assert_eq!(match_letter(MatchResult::Draw), "D");
        assert_eq!(match_letter(MatchResult::Abandoned), "A");
        assert_eq!(match_label(MatchResult::Win), "WIN");
        assert_eq!(match_label(MatchResult::Unknown), "NO RESULT");
        assert_eq!(match_color(MatchResult::Win), MINT);
        assert_eq!(match_color(MatchResult::Loss), ROSE);
        assert_eq!(
            match_color(MatchResult::Draw),
            match_color(MatchResult::Abandoned)
        );
        assert_eq!(mode_short(GameMode::Ranked), "RANKED");
        assert_eq!(mode_short(GameMode::Event), "EVENT");
        assert_eq!(mode_short(GameMode::Unknown), "—");
    }
}

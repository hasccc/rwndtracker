use eframe::egui::{pos2, vec2, Pos2, Vec2};
use rwnd_ui::lobby_table::{COMPACT_WIDTH, HEIGHT, WIDTH};
use rwnd_ui::side_panel::OUTER_WIDTH;
use rwnd_watcher::GameArea;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub compact: bool,
    pub zoom: f32,
    pub pixels: Vec2,
    pub origin: Pos2,
}
pub fn layout(area: GameArea, dpi: f32, scale: f32, panel: bool) -> Placement {
    let screen = vec2(area.width as f32, area.height as f32);
    let extra = if panel { OUTER_WIDTH } else { 0. };
    let dpi = if dpi.is_finite() && dpi > 0. { dpi } else { 1. };
    let user = if scale.is_finite() {
        scale.clamp(0.5, 3.)
    } else {
        1.
    };
    let preferred = dpi.max((screen.x / 1920.).min(screen.y / 1080.).clamp(1., 2.5)) * user;
    let available = screen * 0.96;
    let compact = available.x / (WIDTH + extra) < preferred.min(available.y / HEIGHT) * 0.9;
    let logical = vec2(if compact { COMPACT_WIDTH } else { WIDTH } + extra, HEIGHT);
    let factor = preferred
        .min(available.x / logical.x)
        .min(available.y / logical.y);
    let pixels = (logical * factor).round();
    let margin = ((screen - pixels) * 0.5).round();
    Placement {
        compact,
        zoom: factor / dpi,
        pixels,
        origin: pos2(area.x as f32 + margin.x, area.y as f32 + margin.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_sizes_and_origins() {
        for (width, height) in [
            (640, 480),
            (800, 600),
            (1024, 768),
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (2560, 1440),
            (3440, 1440),
            (5120, 1440),
            (1080, 1920),
            (3840, 2160),
            (7680, 4320),
        ] {
            for dpi in [1., 1.25, 1.5, 1.75, 2., 3.] {
                for scale in [0.75, 1., 1.5] {
                    for panel in [false, true] {
                        for (x, y) in [(0, 0), (-width, -431), (2560, 900)] {
                            let area = GameArea {
                                x,
                                y,
                                width,
                                height,
                            };
                            let p = layout(area, dpi, scale, panel);
                            let center = p.origin + p.pixels * 0.5;
                            assert!((center.x - (x as f32 + width as f32 / 2.)).abs() <= 0.5);
                            assert!((center.y - (y as f32 + height as f32 / 2.)).abs() <= 0.5);
                            assert!(p.pixels.x <= width as f32 && p.pixels.y <= height as f32);
                            let board = if p.compact { COMPACT_WIDTH } else { WIDTH };
                            let rendered =
                                vec2(board + if panel { OUTER_WIDTH } else { 0. }, HEIGHT)
                                    * p.zoom
                                    * dpi;
                            assert!((rendered - p.pixels).abs().max_elem() <= 0.501);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn portrait_and_wide() {
        let screen = |width, height| GameArea {
            x: 0,
            y: 0,
            width,
            height,
        };
        assert!(layout(screen(900, 1600), 1., 1., false).compact);
        assert!(!layout(screen(1920, 1080), 1., 1., true).compact);
        assert_eq!(
            layout(screen(3840, 2160), 2., 1., false).pixels.x,
            WIDTH * 2.
        );
    }
}

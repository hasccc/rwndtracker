use egui::{vec2, Color32, Pos2, Rect, Ui};

#[derive(Clone, Copy)]
pub enum Icon {
    Panel,
    Stream,
    Pointer,
    View,
    Attack,
    Defense,
    Stack,
    Note,
    Swap = 9,
}

impl Icon {
    pub fn paint(self, ui: &Ui, center: Pos2, size: f32, color: Color32) {
        const MASKS: &[u8; 48 * 48 * 10] = include_bytes!("../lucide.alpha");
        let key = egui::Id::unique("lucide-atlas");
        let atlas = ui
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(key))
            .unwrap_or_else(|| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [48, 480],
                    &MASKS
                        .iter()
                        .flat_map(|&a| [255, 255, 255, a])
                        .collect::<Vec<_>>(),
                );
                let handle = ui
                    .ctx()
                    .load_texture("lucide", image, egui::TextureOptions::LINEAR);
                ui.ctx().data_mut(|d| d.insert_temp(key, handle.clone()));
                handle
            });
        let v = self as u8 as f32 / 10.;
        ui.painter().image(
            atlas.id(),
            Rect::from_center_size(center, vec2(size, size)),
            Rect::from_min_max(egui::pos2(0., v), egui::pos2(1., v + 0.1)),
            color,
        );
    }
}

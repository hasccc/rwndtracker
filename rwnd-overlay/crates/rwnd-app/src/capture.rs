use eframe::egui;
use std::time::Duration;
#[derive(Default)]
pub struct Capture {
    deadline: Option<f64>,
    requested: bool,
}
impl Capture {
    pub fn update(&mut self, ctx: &egui::Context, ready: bool) {
        if !ready {
            return;
        }
        let now = ctx.input(|i| i.time);
        let end = *self.deadline.get_or_insert(now + 3.);
        if now < end {
            ctx.request_repaint_after(Duration::from_secs_f64(end - now));
            return;
        }
        if !self.requested {
            self.requested = true;
            let done = ctx.clone();
            let rect = ctx.input(|i| i.viewport().outer_rect);
            ctx.request_screenshot(move |img| {
                let bytes: Vec<_> = img
                    .pixels()
                    .iter()
                    .flat_map(|p| p.to_srgba_unmultiplied())
                    .collect();
                let path =
                    std::env::temp_dir().join(format!("rwnd-overlay-{}.png", std::process::id()));
                if let Err(e) = image::save_buffer(
                    &path,
                    &bytes,
                    img.resolution()[0] as u32,
                    img.resolution()[1] as u32,
                    image::ColorType::Rgba8,
                ) {
                    tracing::warn!(%e,"Overlay capture failed");
                }
                tracing::info!(?path, ?rect, "Overlay capture");
                done.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
    }
}

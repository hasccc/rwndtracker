use eframe::egui;

struct Probe;

impl eframe::App for Probe {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.04, 0.06, 0.09, 1.0]
    }
    fn ui(&mut self, _ui: &mut egui::Ui, _frame: &mut eframe::Frame) {}
}

fn dim(index: usize, default: f32) -> f32 {
    std::env::args()
        .nth(index)
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}
fn main() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RWND Probe")
            .with_decorations(false)
            .with_transparent(false)
            .with_position(egui::pos2(32., 40.))
            .with_taskbar(true)
            .with_resizable(false)
            .with_inner_size(egui::vec2(dim(1, 744.), dim(2, 500.)))
            .with_mouse_passthrough(false)
            .with_active(true),
        ..Default::default()
    };
    #[cfg(feature = "renderer-wgpu")]
    match &mut options.wgpu_options.wgpu_setup {
        eframe::egui_wgpu::WgpuSetup::CreateNew(create_new) => {
            create_new.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
            create_new
                .instance_descriptor
                .backend_options
                .dx12
                .presentation_system = eframe::wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        other => eprintln!("wgpu_setup inesperado: {other:?}"),
    }
    eframe::run_native("RWND Probe", options, Box::new(|_cc| Ok(Box::new(Probe))))
}

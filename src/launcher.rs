//! Intégration launcher AlphaLagoon (masquage Dock macOS).
//!
//! Le launcher Xcode définit `ALPHA_LAGOON_HIDE_DOCK=1` pour toute la stack.

use eframe::{App, Frame};
use egui::ViewportCommand;

/// Fond viewport + thème avant le premier paint (toutes les apps `run_native`).
struct StackClearColorApp<'a> {
    inner: Box<dyn App + 'a>,
    /// macOS Accessory (`HIDE_DOCK`) peut laisser le viewport root à 0×0 au boot — quelques frames max.
    viewport_repair_frames: u8,
}

impl<'a> StackClearColorApp<'a> {
    fn new(inner: Box<dyn App + 'a>) -> Self {
        Self {
            inner,
            viewport_repair_frames: 0,
        }
    }
}

fn parse_boot_geometry_vec2() -> egui::Vec2 {
    let geom = app_runtime::boot_gui_geometry("");
    let normalized = geom
        .trim()
        .to_ascii_lowercase()
        .replace('×', "x")
        .replace(' ', "");
    if let Some((w, h)) = normalized.split_once('x') {
        if let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>()) {
            if w > 0.0 && h > 0.0 {
                return egui::vec2(w, h);
            }
        }
    }
    egui::vec2(1280.0, 720.0)
}

/// Répare un viewport root invalide (0×0) — stack entière, pas une app isolée.
fn repair_degenerate_root_viewport(ctx: &egui::Context) -> bool {
    let inner = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
    let Some(size) = inner else {
        return true;
    };
    if size.x >= 64.0 && size.y >= 64.0 {
        return false;
    }
    let target = parse_boot_geometry_vec2();
    let size = egui::vec2(target.x.max(320.0), target.y.max(96.0));
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    tracing::warn!(
        target: "trading_ui_style",
        "VIEWPORT_REPAIR_DEGENERATE | inner_size={:.0}x{:.0}",
        size.x,
        size.y
    );
    true
}

impl<'a> App for StackClearColorApp<'a> {
    fn update(&mut self, ctx: &egui::Context, frame: &mut Frame) {
        crate::egui_theme::apply_system_visuals(ctx);
        if hide_dock_requested() && self.viewport_repair_frames < 8 {
            if repair_degenerate_root_viewport(ctx) {
                self.viewport_repair_frames = self.viewport_repair_frames.saturating_add(1);
            } else {
                self.viewport_repair_frames = 8;
            }
        }
        self.inner.update(ctx, frame);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        crate::egui_theme::stack_clear_color(visuals)
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.inner.save(storage);
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        self.inner.auto_save_interval()
    }

    fn persist_egui_memory(&self) -> bool {
        self.inner.persist_egui_memory()
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.inner.on_exit(gl);
    }
}

/// `true` si le launcher a demandé de masquer l'icône Dock.
pub fn hide_dock_requested() -> bool {
    std::env::var("ALPHA_LAGOON_HIDE_DOCK")
        .map(|v| v.trim() == "1")
        .unwrap_or(false)
}

/// `true` pour rester en application « régulière » (icône Dock), même si `ALPHA_LAGOON_HIDE_DOCK=1`.
/// Repli si une combinaison macOS + winit/eframe laisse le process sans fenêtre visible avec Accessory.
fn gui_regular_activation_requested() -> bool {
    std::env::var("ALPHA_LAGOON_GUI_REGULAR")
        .map(|v| v.trim() == "1")
        .unwrap_or(false)
}

/// Applique la politique Dock launcher sur des `eframe::NativeOptions`.
pub fn prepare_native_options(mut options: eframe::NativeOptions) -> eframe::NativeOptions {
    if !hide_dock_requested() || gui_regular_activation_requested() {
        return options;
    }

    let previous = options.event_loop_builder.take();
    options.event_loop_builder = Some(Box::new(move |builder| {
        if let Some(prev) = previous {
            prev(builder);
        }
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
            builder.with_activation_policy(ActivationPolicy::Accessory);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = builder;
        }
    }));
    options
}

/// Point d'entrée GUI standard stack : masque le Dock si demandé par le launcher.
pub fn run_native(
    app_name: &str,
    options: eframe::NativeOptions,
    creator: eframe::AppCreator<'_>,
) -> eframe::Result {
    app_runtime::ensure_config_persist_relay();
    let wrapped: eframe::AppCreator<'_> = Box::new(move |cc| {
        crate::egui_theme::apply_system_visuals(&cc.egui_ctx);
        let app = creator(cc)?;
        Ok(Box::new(StackClearColorApp::new(app)) as Box<dyn App>)
    });
    eframe::run_native(app_name, prepare_native_options(options), wrapped)
}

/// Compatibilité — préférer [`prepare_native_options`] ou [`run_native`].
#[macro_export]
macro_rules! apply_launcher_hide_dock {
    ($native_options:expr) => {
        $native_options = $crate::prepare_native_options($native_options);
    };
}

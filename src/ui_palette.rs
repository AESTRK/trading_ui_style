//! Palette egui dérivée de [`TradingPalette`] — point d’entrée unique pour les GUIs.

use egui::Color32;

use crate::chart_colors::ExposureScopePlotColors;
use crate::egui_theme::{color, theme_mode_ctx};
use crate::{order_new_highlight, palette, palette_semantic_epoch, ThemeMode, TradingPalette};

#[derive(Clone, Copy, Debug)]
pub struct UiPalette {
    pub theme: ThemeMode,
    /// Voir [`crate::palette_semantic_epoch()`] — caches GUI figés.
    pub semantic_epoch: u8,
    pub text: Color32,
    pub muted: Color32,
    pub window_fill: Color32,
    pub panel_fill: Color32,
    pub plot_bg: Color32,
    pub faint_bg: Color32,
    pub code_bg: Color32,
    pub border: Color32,
    pub grid: Color32,
    pub buy: Color32,
    pub sell: Color32,
    pub mid: Color32,
    pub warning: Color32,
    pub widget_inactive: Color32,
    /// Courbes exposition (Risk) — capital / crypto par défaut.
    pub chart_exposure: ExposureScopePlotColors,
}

impl UiPalette {
    pub fn from_trading(mode: ThemeMode, p: TradingPalette) -> Self {
        let chart_exposure = crate::chart_colors::exposure_chart_colors(mode);
        Self {
            theme: mode,
            semantic_epoch: palette_semantic_epoch(),
            text: color(p.text),
            muted: color(p.muted),
            window_fill: color(p.window_fill),
            panel_fill: color(p.panel_fill),
            plot_bg: color(p.plot_bg),
            faint_bg: color(p.faint_bg),
            code_bg: color(p.code_bg),
            border: color(p.border),
            grid: color(p.grid),
            buy: color(p.buy),
            sell: color(p.sell),
            mid: color(p.mid),
            warning: color(p.warning),
            widget_inactive: color(p.widget_inactive),
            chart_exposure,
        }
    }

    pub fn from_mode(mode: ThemeMode) -> Self {
        Self::from_trading(mode, palette(mode))
    }

    /// Limite API (klines) — même teinte que `mid`.
    pub fn api_limit(self) -> Color32 {
        self.mid
    }

    pub fn order_new(self) -> Color32 {
        color(order_new_highlight())
    }
}

pub fn ui_palette_mode(mode: ThemeMode) -> UiPalette {
    UiPalette::from_mode(mode)
}

pub fn ui_palette_ctx(ctx: &egui::Context) -> UiPalette {
    // Hot-reload uniquement dans `apply_system_visuals` (évite double bump generation / frame).
    let mode = theme_mode_ctx(ctx);
    ui_palette_mode(mode)
}

pub fn ui_palette_ui(ui: &egui::Ui) -> UiPalette {
    ui_palette_ctx(ui.ctx())
}
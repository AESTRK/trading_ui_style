//! Couleurs graphiques (Risk, chartboard, …) — une seule source RGB.

use egui::Color32;

use crate::egui_theme::color;
use crate::{Rgb, ThemeMode};

#[derive(Clone, Copy, Debug)]
pub struct ExposureChartRgb {
    pub capital_line: Rgb,
    pub capital_area: Rgb,
    pub crypto_line: Rgb,
    pub crypto_area: Rgb,
}

#[derive(Clone, Copy, Debug)]
pub struct ExposureScopePlotColors {
    pub capital_line: Color32,
    pub capital_area: Color32,
    pub crypto_line: Color32,
    pub crypto_area: Color32,
}

/// Courbes exposition par défaut (capital bleu, crypto jaune).
pub fn exposure_chart_rgb(mode: ThemeMode) -> ExposureChartRgb {
    match mode {
        ThemeMode::Dark => ExposureChartRgb {
            capital_line: Rgb::new(130, 200, 255),
            capital_area: Rgb::new(55, 150, 255),
            crypto_line: Rgb::new(255, 238, 55),
            crypto_area: Rgb::new(255, 228, 110),
        },
        ThemeMode::Light => ExposureChartRgb {
            capital_line: Rgb::new(12, 88, 210),
            capital_area: Rgb::new(85, 150, 240),
            crypto_line: Rgb::new(255, 238, 55),
            crypto_area: Rgb::new(255, 228, 110),
        },
    }
}

pub fn exposure_chart_colors(mode: ThemeMode) -> ExposureScopePlotColors {
    let rgb = exposure_chart_rgb(mode);
    ExposureScopePlotColors {
        capital_line: color(rgb.capital_line),
        capital_area: color(rgb.capital_area),
        crypto_line: color(rgb.crypto_line),
        crypto_area: color(rgb.crypto_area),
    }
}

/// Palier capital (blanc / gris) — indépendant des courbes crypto par venue.
fn exposure_capital_plateau(mode: ThemeMode) -> (Color32, Color32) {
    match mode {
        ThemeMode::Dark => (
            color(Rgb::new(255, 255, 255)),
            color(Rgb::new(210, 210, 215)),
        ),
        ThemeMode::Light => (
            color(Rgb::new(152, 156, 166)),
            color(Rgb::new(208, 211, 219)),
        ),
    }
}

/// `scope_key` = clé venue en minuscules ; `"total"` ou vide → palette par défaut.
pub fn exposure_scope_plot_colors(scope_key: &str, mode: ThemeMode) -> ExposureScopePlotColors {
    let default = exposure_chart_colors(mode);
    let (capital_line, capital_area) = exposure_capital_plateau(mode);
    let key = scope_key.trim().to_ascii_lowercase();
    if key.is_empty() || key == "total" {
        return ExposureScopePlotColors {
            capital_line,
            capital_area,
            crypto_line: default.crypto_line,
            crypto_area: default.crypto_area,
        };
    }
    let (crypto_line, crypto_area) = match key.as_str() {
        "binance" => (default.crypto_line, default.crypto_area),
        "coinbase" => (default.capital_line, default.capital_area),
        "okx" => match mode {
            ThemeMode::Dark => (
                color(Rgb::new(175, 175, 185)),
                color(Rgb::new(105, 105, 115)),
            ),
            ThemeMode::Light => (
                color(Rgb::new(148, 152, 162)),
                color(Rgb::new(178, 182, 192)),
            ),
        },
        "kraken" => match mode {
            ThemeMode::Dark => (
                color(Rgb::new(190, 150, 255)),
                color(Rgb::new(115, 75, 175)),
            ),
            ThemeMode::Light => (
                color(Rgb::new(115, 65, 185)),
                color(Rgb::new(210, 190, 240)),
            ),
        },
        _ => (default.crypto_line, default.crypto_area),
    };
    ExposureScopePlotColors {
        capital_line,
        capital_area,
        crypto_line,
        crypto_area,
    }
}

pub const PNL_REALIZED: Rgb = Rgb::new(255, 148, 40);
pub const PNL_UNREALIZED_LINE: Rgb = Rgb::new(120, 62, 175);

pub fn pnl_unrealized_fill_rgb(mode: ThemeMode) -> Rgb {
    match mode {
        ThemeMode::Light => Rgb::new(140, 85, 200),
        ThemeMode::Dark => Rgb::new(168, 98, 220),
    }
}

/// Plages creux mémorisées (klines_cache — réparation Binance).
pub fn klines_gap_skip_memory(mode: ThemeMode) -> Rgb {
    match mode {
        ThemeMode::Dark => Rgb::new(175, 125, 255),
        ThemeMode::Light => Rgb::new(105, 58, 175),
    }
}
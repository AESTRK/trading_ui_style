//! Couleurs graphiques (Risk, klines_cache, …) — source `ui_palette.json`.

use egui::Color32;

use crate::egui_theme::accent_color;
use crate::palette_config::{self, ExposureRgbPair};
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

pub fn exposure_chart_rgb(mode: ThemeMode) -> ExposureChartRgb {
    let pair = match mode {
        ThemeMode::Dark => palette_config::active().chart.exposure_default.dark,
        ThemeMode::Light => palette_config::active().chart.exposure_default.light,
    };
    exposure_from_pair(pair)
}

pub fn exposure_chart_colors(mode: ThemeMode) -> ExposureScopePlotColors {
    let rgb = exposure_chart_rgb(mode);
    ExposureScopePlotColors {
        capital_line: accent_color(rgb.capital_line),
        capital_area: accent_color(rgb.capital_area),
        crypto_line: accent_color(rgb.crypto_line),
        crypto_area: accent_color(rgb.crypto_area),
    }
}

fn exposure_capital_plateau(mode: ThemeMode) -> (Color32, Color32) {
    let pair = match mode {
        ThemeMode::Dark => palette_config::active().chart.exposure_capital_plateau.dark,
        ThemeMode::Light => palette_config::active().chart.exposure_capital_plateau.light,
    };
    (accent_color(pair.capital_line), accent_color(pair.capital_area))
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
    let venues = &palette_config::active().chart.exposure_venue_scope;
    let (crypto_line, crypto_area) = venues
        .crypto_for_venue(&key, mode)
        .map(|p| (accent_color(p.crypto_line), accent_color(p.crypto_area)))
        .unwrap_or_else(|| {
            panic!(
                "exposure_venue_scope.{key} absent dans ui_palette.json — venues Risk : binance, coinbase, okx, kraken"
            )
        });
    ExposureScopePlotColors {
        capital_line,
        capital_area,
        crypto_line,
        crypto_area,
    }
}

fn exposure_from_pair(pair: ExposureRgbPair) -> ExposureChartRgb {
    ExposureChartRgb {
        capital_line: pair.capital_line,
        capital_area: pair.capital_area,
        crypto_line: pair.crypto_line,
        crypto_area: pair.crypto_area,
    }
}

pub fn pnl_realized() -> Rgb {
    palette_config::active().chart.pnl_realized
}

pub fn pnl_unrealized_line() -> Rgb {
    palette_config::active().chart.pnl_unrealized_line
}

pub fn pnl_unrealized_fill_rgb(mode: ThemeMode) -> Rgb {
    let pair = palette_config::active().chart.pnl_unrealized_fill;
    match mode {
        ThemeMode::Light => pair.light,
        ThemeMode::Dark => pair.dark,
    }
}

/// Violet creux mémorisés — klines_cache (catalogue/chrono Binance).
pub fn klines_gap_skip_memory(mode: ThemeMode) -> Rgb {
    let pair = palette_config::active().chart.klines_gap_skip_memory;
    match mode {
        ThemeMode::Light => pair.light,
        ThemeMode::Dark => pair.dark,
    }
}

/// Bandeau couverture klines — barres en cache (vert d’origine, thème clair/sombre).
pub fn klines_coverage_stored(mode: ThemeMode) -> Rgb {
    let pair = palette_config::active().chart.klines_coverage.stored;
    match mode {
        ThemeMode::Light => pair.light,
        ThemeMode::Dark => pair.dark,
    }
}

/// Bandeau couverture klines — creux non couverts.
pub fn klines_coverage_gap(mode: ThemeMode) -> Rgb {
    let pair = palette_config::active().chart.klines_coverage.gap;
    match mode {
        ThemeMode::Light => pair.light,
        ThemeMode::Dark => pair.dark,
    }
}
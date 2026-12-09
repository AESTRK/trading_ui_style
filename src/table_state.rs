//! Couleurs ON/OFF des tableaux état (Trading Control, Statics Currency, …).
//! Une seule source — voir `GUI_ISSUE_STRIP_POLICY.md` (config_manager).

use egui::Color32;

fn row_fill_strength() -> f32 {
    crate::palette_config::table_state_strength().row_fill
}

fn chip_fill_strength() -> f32 {
    crate::palette_config::table_state_strength().chip_fill
}

/// Fond ligne (vert / rouge léger).
pub fn table_state_row_fill() -> f32 {
    row_fill_strength()
}

/// Pastille cellule ON/OFF.
pub fn table_state_chip_fill() -> f32 {
    chip_fill_strength()
}

#[derive(Debug, Clone)]
pub struct StateTableCell {
    pub text: String,
    pub color: Color32,
    pub bg: Option<Color32>,
}

pub fn state_row_tint(color: Color32) -> Color32 {
    color.linear_multiply(row_fill_strength())
}

pub fn state_chip_tint(color: Color32) -> Color32 {
    color.linear_multiply(chip_fill_strength())
}

pub fn enabled_row_fill(enabled: bool, buy: Color32, sell: Color32) -> Option<Color32> {
    if enabled {
        Some(state_row_tint(buy))
    } else {
        Some(state_row_tint(sell))
    }
}

/// Statics fiat / tableaux simples : pastille ON/OFF, fond ligne **uniquement si OFF**.
pub fn off_only_row_fill(enabled: bool, sell: Color32) -> Option<Color32> {
    if enabled {
        None
    } else {
        Some(state_row_tint(sell))
    }
}

/// Stablecoins : N/A grisé ; OFF rouge ; ON sans fond (pastille verte).
pub fn statics_stable_row_fill(
    enabled: bool,
    market_available: bool,
    sell: Color32,
    unavailable_band: Color32,
) -> Option<Color32> {
    if !market_available {
        Some(unavailable_band.gamma_multiply(0.14))
    } else {
        off_only_row_fill(enabled, sell)
    }
}

/// Trading Control : désactivé → rouge ; actif + algo → vert ; actif sans algo → pas de fond.
pub fn trading_control_row_fill(
    symbol_enabled: bool,
    algo_enabled: bool,
    buy: Color32,
    sell: Color32,
) -> Option<Color32> {
    if !symbol_enabled {
        Some(state_row_tint(sell))
    } else if algo_enabled {
        Some(state_row_tint(buy))
    } else {
        None
    }
}

pub fn on_off_cell(enabled: bool, buy: Color32, sell: Color32) -> StateTableCell {
    if enabled {
        StateTableCell {
            text: "ON".into(),
            color: Color32::WHITE,
            bg: Some(state_chip_tint(buy)),
        }
    } else {
        StateTableCell {
            text: "OFF".into(),
            color: Color32::WHITE,
            bg: Some(state_chip_tint(sell)),
        }
    }
}
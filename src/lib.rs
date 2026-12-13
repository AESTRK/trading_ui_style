pub mod app_issues;
pub mod chart_colors;
pub mod banner;
pub mod palette_config;
pub mod banner_dismiss;
pub mod config_window;
pub mod data_table;
pub mod egui_theme;
pub mod gui_refresh;
pub mod issues;
pub mod launcher;
pub mod window_hdr;
pub mod order_amount_format;
pub mod order_grid;
pub mod orders_table;
pub mod stack_export_menu;
pub mod stack_refresh_menu;
pub mod stack_panel;
pub mod table_state;
pub mod ui_palette;
pub mod toolbar;
pub mod workspace_tabs;

pub mod widgets;

pub use stack_panel::{show_feed_status_strip_panel, show_stack_aux_top_panel, show_stack_strip_panel};
pub use stack_export_menu::{
    draw_export_menu, if_spreadsheet_export_triggered, paint_db_export_progress,
    poll_stack_export_menu, spreadsheet_export_hook, take_spreadsheet_export_trigger,
    ExportToolbarHook, SpreadsheetExport,
};
pub use stack_refresh_menu::{
    draw_refresh_menu, if_refresh_triggered, set_refresh_app_code, take_refresh_app_code,
    take_refresh_trigger, RefreshAction, RefreshSlot, RefreshToolbarHook,
};
pub use toolbar::{
    apply_toolbar_row_style, show_app_toolbar, show_app_toolbar_ex, show_app_toolbar_with_refresh,
    toolbar_before_app_content, toolbar_font, toolbar_menu_button, toolbar_menu_button_label,
    draw_filter_selection_row, draw_selection_cluster, toolbar_readonly_chip, toolbar_row_caption,
    toolbar_row_status, toolbar_selectable_label, toolbar_separator, toolbar_text_button,
    FilterBarActions,
};

pub use workspace_tabs::{
    show_workspace_tab_strip, show_workspace_tab_strip_in_toolbar, workspace_tab_strip_trailer,
    workspace_tab_style_for_toolbar, workspace_tab_style_from_ui, WorkspaceTab, WorkspaceTabStyle,
};

pub use widgets::{checkbox, checkbox_readonly, checkbox_row, selection_button, side_toggle_button, SideAccent};

pub use launcher::{
    hide_dock_requested, prepare_native_options, run_native,
};
pub use egui_theme::apply_viewport_theme;

pub use banner::{
    feed_banner_blink_alert, issue_strip_blink_enabled, request_repaint_for_issue_blink, FeedBanner,
};
pub use banner_dismiss::{
    draw_dismissible_warning_row, with_dismiss_registry, BannerDismissRegistry,
};
pub use gui_refresh::{
    chartboard_repaint_ms, klines_repaint_ms, live_repaint_ms, manual_probe_status_ms,
    manual_probe_step_ms, orders_fast_poll_ms, portfolio_repaint_ms, portfolio_repaint_ms_for_app,
    schedule_gui_refresh, schedule_gui_refresh_for_app, schedule_gui_refresh_ms,
    statics_instrument_map_repaint_ms, supervision_repaint_ms,
    trading_tier_ms, GuiRefreshTier,
};
pub use app_issues::{
    build_issue_board, connectivity_issue_board, issue_error_title, issue_resolved_title,
    resolved_alert_line,
    append_feed_local_freshness_warnings, default_resolved_detail,
    feed_publisher_issue_board, feed_publisher_issue_board_with_freshness,
    harmonized_connectivity_banner, DEFAULT_FEED_ZMQ_STALL_MS,
    operational_issue_board,
    show_app_issues, show_harmonized_issue_banner,
    show_resolved_banner, AppIssueReporter, IssueBannerController, DEFAULT_ISSUE_TTL,
    DEFAULT_MAX_BANNER_ISSUES, DEFAULT_MAX_ISSUE_RECORDS, DEFAULT_RESOLVED_BANNER_DETAIL,
    DEFAULT_RESOLVED_BANNER_SECS, DEFAULT_WARNING_BANNER_TITLE,
};

pub use issues::{
    append_journal_to_board, classify_issue_severity, IssueJournal, IssueSeverity, StackIssueBoard,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug)]
pub struct TradingPalette {
    pub text: Rgb,
    pub muted: Rgb,
    pub window_fill: Rgb,
    pub panel_fill: Rgb,
    pub plot_bg: Rgb,
    pub faint_bg: Rgb,
    pub code_bg: Rgb,
    pub border: Rgb,
    pub grid: Rgb,
    pub widget_inactive: Rgb,
    pub widget_hovered: Rgb,
    pub widget_active: Rgb,
    pub widget_open: Rgb,
    pub selection_bg: Rgb,
    pub selection_stroke: Rgb,
    pub buy: Rgb,
    pub sell: Rgb,
    pub mid: Rgb,
    pub warning: Rgb,
}

#[derive(Clone, Copy, Debug)]
pub struct TradingTextSizes {
    pub toolbar: f32,
    pub table: f32,
    pub table_header: f32,
    pub heading: f32,
    pub chart_label: f32,
    pub small_chart_title: f32,
    pub status: f32,
    pub button: f32,
    pub body: f32,
    pub legend: f32,
    pub monospace: f32,
    pub caption: f32,
    pub side_toggle: f32,
    pub orderbook_waiting: f32,
    pub orderbook_tick: f32,
    pub tooltip_section: f32,
    pub mini_chart_title: f32,
    pub session_title: f32,
    pub emphasis: f32,
    pub price_emphasis: f32,
    pub detail_title: f32,
    pub kpi: f32,
    pub stat_value: f32,
    pub catalog_header: f32,
}

impl TradingTextSizes {
    pub const fn orders_defaults() -> Self {
        Self {
            toolbar: 12.0,
            table: 11.0,
            table_header: 11.5,
            heading: 18.0,
            chart_label: 10.0,
            small_chart_title: 13.5,
            status: 11.0,
            button: 12.5,
            body: 12.5,
            legend: 9.0,
            monospace: 12.0,
            caption: 11.5,
            side_toggle: 13.0,
            orderbook_waiting: 14.0,
            orderbook_tick: 10.5,
            tooltip_section: 10.5,
            mini_chart_title: 16.5,
            session_title: 16.0,
            emphasis: 20.0,
            price_emphasis: 17.0,
            detail_title: 15.0,
            kpi: 26.0,
            stat_value: 22.0,
            catalog_header: 24.0,
        }
    }
}

/// Incrémenter dans le référentiel `ui_palette.json` (`semantic_epoch`) — invalide les caches GUI.
pub fn palette_semantic_epoch() -> u8 {
    palette_config::semantic_epoch()
}

#[inline]
pub fn buy_green() -> Rgb {
    palette_config::active().semantic.buy_green
}

#[inline]
pub fn sell_red() -> Rgb {
    palette_config::active().semantic.sell_red
}

#[inline]
pub fn mid_blue() -> Rgb {
    palette_config::active().semantic.mid_blue
}

#[inline]
pub fn warning_yellow() -> Rgb {
    palette_config::active().semantic.warning_yellow
}

#[inline]
pub fn order_new_highlight() -> Rgb {
    palette_config::active().semantic.order_new_highlight
}

#[inline]
pub fn banner_network_ok() -> Rgb {
    palette_config::active().banner.network_ok
}

#[inline]
pub fn banner_network_alert() -> Rgb {
    palette_config::active().banner.network_alert
}

#[inline]
pub fn banner_resolved() -> Rgb {
    palette_config::active().banner.resolved
}

#[inline]
pub fn banner_carnets_warn() -> Rgb {
    palette_config::active().banner.carnets_warn
}

#[inline]
pub fn banner_neutral() -> Rgb {
    palette_config::active().banner.neutral
}

#[inline]
pub fn app_chrome() -> palette_config::AppChromePalette {
    palette_config::active().app_chrome.clone()
}

#[inline]
pub fn danger_button_rgb() -> Rgb {
    app_chrome().danger_button
}

#[inline]
pub fn my_order_rgb() -> Rgb {
    app_chrome().my_order
}

#[inline]
pub fn venue_label_rgb(venue: &str) -> Rgb {
    app_chrome().venue_label.for_venue(venue)
}

#[inline]
pub fn validation_fail_rgb() -> Rgb {
    app_chrome().validation.fail
}

#[inline]
pub fn validation_warn_rgb() -> Rgb {
    app_chrome().validation.warn
}

#[inline]
pub fn validation_warn_soft_rgb() -> Rgb {
    app_chrome().validation.warn_soft
}

#[inline]
pub fn validation_ok_rgb() -> Rgb {
    app_chrome().validation.ok
}

#[inline]
pub fn validation_ok_alt_rgb() -> Rgb {
    app_chrome().validation.ok_alt
}

#[inline]
pub fn validation_neutral_rgb() -> Rgb {
    app_chrome().validation.neutral
}

#[inline]
pub fn validation_muted_gold_rgb() -> Rgb {
    app_chrome().validation.muted_gold
}

#[inline]
pub fn overlay_warn_rgb() -> Rgb {
    app_chrome().overlay_warn
}

#[inline]
pub fn overlay_highlight_rgb() -> Rgb {
    app_chrome().overlay_highlight
}

#[inline]
pub fn statics_feedback_banner_rgb() -> Rgb {
    app_chrome().statics_feedback_banner
}

#[inline]
pub fn algo_executor_inset_panel_rgb() -> Rgb {
    app_chrome().algo_executor_inset_panel
}

#[inline]
pub fn algo_executor_inset_text_muted_rgb() -> Rgb {
    app_chrome().algo_executor_inset_text_muted
}

pub fn risk_equity_caption_rgb(mode: ThemeMode) -> Rgb {
    let p = app_chrome().risk_equity_caption;
    match mode {
        ThemeMode::Dark => p.dark,
        ThemeMode::Light => p.light,
    }
}

pub use chart_colors::{
    exposure_chart_colors, exposure_chart_rgb, exposure_scope_plot_colors,
    klines_coverage_gap, klines_coverage_stored, klines_gap_skip_memory, pnl_unrealized_fill_rgb,
    ExposureChartRgb, ExposureScopePlotColors, pnl_realized, pnl_unrealized_line,
};
pub use table_state::{
    enabled_row_fill, off_only_row_fill, on_off_cell, state_chip_tint, state_row_tint,
    statics_stable_row_fill, trading_control_row_fill, StateTableCell, table_state_chip_fill,
    table_state_row_fill,
};
pub use egui_theme::{ui_color_cache_key, UiColorCacheKey};
pub use ui_palette::{ui_palette_ctx, ui_palette_mode, ui_palette_ui, UiPalette};
pub use palette_config::pnl_flat_abs;

/// Tailles lues dans `ui_palette.json` → `fonts` (Config Manager → Police).
pub fn text_sizes() -> TradingTextSizes {
    palette_config::text_sizes()
}

pub fn palette(mode: ThemeMode) -> TradingPalette {
    palette_config::trading_palette(mode)
}

pub fn pct_rgb(value: Option<f64>, mode: ThemeMode) -> Rgb {
    let palette = palette(mode);
    match value {
        Some(v) if v > 0.10 => palette.buy,
        Some(v) if v < -0.10 => palette.sell,
        Some(_) => palette.warning,
        None => palette.muted,
    }
}

pub fn format_pct(value: Option<f64>) -> String {
    value
        .map(|v| format!("{v:+.2}%"))
        .unwrap_or_else(|| "n/a".to_string())
}

pub fn format_eur_compact(amount: f64) -> String {
    if amount >= 1_000_000_000.0 {
        format!("{:.2}B€", amount / 1_000_000_000.0)
    } else if amount >= 1_000_000.0 {
        format!("{:.2}M€", amount / 1_000_000.0)
    } else if amount >= 1_000.0 {
        format!("{:.2}K€", amount / 1_000.0)
    } else {
        format!("{amount:.2}€")
    }
}

pub fn format_volume_compact(volume: f64) -> String {
    if volume >= 1_000_000.0 {
        format!("{:.2}M", volume / 1_000_000.0)
    } else if volume >= 1_000.0 {
        format!("{:.2}K", volume / 1_000.0)
    } else {
        format!("{volume:.3}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pct_formatting_keeps_sign() {
        assert_eq!(format_pct(Some(1.234)), "+1.23%");
        assert_eq!(format_pct(Some(-1.234)), "-1.23%");
        assert_eq!(format_pct(None), "n/a");
    }
}

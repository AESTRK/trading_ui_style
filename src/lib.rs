pub mod app_issues;
pub mod chart_colors;
pub mod banner;
pub mod banner_dismiss;
pub mod config_window;
pub mod data_table;
pub mod egui_theme;
pub mod gui_refresh;
pub mod issues;
pub mod launcher;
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
    draw_export_menu, if_spreadsheet_export_triggered, poll_stack_export_menu,
    spreadsheet_export_hook, take_spreadsheet_export_trigger, ExportToolbarHook, SpreadsheetExport,
};
pub use stack_refresh_menu::{
    draw_refresh_menu, if_refresh_triggered, set_refresh_app_code, take_refresh_app_code,
    take_refresh_trigger, RefreshAction, RefreshSlot, RefreshToolbarHook,
};
pub use toolbar::{
    apply_toolbar_row_style, show_app_toolbar, show_app_toolbar_ex, show_app_toolbar_with_refresh,
    toolbar_before_app_content, toolbar_font, toolbar_menu_button, toolbar_menu_button_label,
    toolbar_readonly_chip, toolbar_row_caption, toolbar_row_status, toolbar_selectable_label,
    toolbar_separator, toolbar_text_button,
};

pub use workspace_tabs::{
    show_workspace_tab_strip, show_workspace_tab_strip_in_toolbar, workspace_tab_strip_trailer,
    workspace_tab_style_for_toolbar, workspace_tab_style_from_ui, WorkspaceTab, WorkspaceTabStyle,
};

pub use widgets::{checkbox, checkbox_readonly, checkbox_row, selection_button, side_toggle_button, SideAccent};

pub use launcher::{
    hide_dock_requested, prepare_native_options, run_native,
};

pub use banner::{feed_banner_blink_alert, issue_strip_blink_enabled, FeedBanner};
pub use banner_dismiss::{
    draw_dismissible_warning_row, with_dismiss_registry, BannerDismissRegistry,
};
pub use gui_refresh::{
    chartboard_repaint_ms, klines_repaint_ms, live_repaint_ms, manual_probe_status_ms,
    manual_probe_step_ms, orders_fast_poll_ms, portfolio_repaint_ms, schedule_gui_refresh,
    schedule_gui_refresh_ms, statics_instrument_map_repaint_ms, supervision_repaint_ms,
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
}

/// Vert achat (canal B bas — évite le bleu-vert à l’écran, surtout en mode clair).
pub const BUY_GREEN: Rgb = Rgb::new(0, 176, 44);
pub const SELL_RED: Rgb = Rgb::new(220, 45, 65);
pub const MID_BLUE: Rgb = Rgb::new(60, 130, 255);
pub const WARNING_YELLOW: Rgb = Rgb::new(220, 160, 20);
/// Surlignage ligne ordre « nouveau » (table orders).
pub const ORDER_NEW_HIGHLIGHT: Rgb = Rgb::new(88, 166, 255);

pub use chart_colors::{
    exposure_chart_colors, exposure_chart_rgb, exposure_scope_plot_colors,
    klines_gap_skip_memory, pnl_unrealized_fill_rgb, ExposureChartRgb, ExposureScopePlotColors,
    PNL_REALIZED, PNL_UNREALIZED_LINE,
};
pub use table_state::{
    enabled_row_fill, off_only_row_fill, on_off_cell, state_chip_tint, state_row_tint,
    statics_stable_row_fill, trading_control_row_fill, StateTableCell, TABLE_STATE_CHIP_FILL,
    TABLE_STATE_ROW_FILL,
};
pub use ui_palette::{ui_palette_ctx, ui_palette_mode, ui_palette_ui, UiPalette};

pub const TEXT_SIZES: TradingTextSizes = TradingTextSizes {
    toolbar: 12.0,
    table: 11.0,
    table_header: 11.5,
    heading: 18.0,
    chart_label: 10.0,
    small_chart_title: 13.5,
    status: 11.0,
};

pub const DARK_PALETTE: TradingPalette = TradingPalette {
    text: Rgb::new(215, 215, 215),
    muted: Rgb::new(145, 145, 145),
    window_fill: Rgb::new(0, 0, 0),
    panel_fill: Rgb::new(0, 0, 0),
    plot_bg: Rgb::new(18, 18, 18),
    faint_bg: Rgb::new(10, 10, 10),
    code_bg: Rgb::new(10, 10, 10),
    border: Rgb::new(105, 105, 105),
    grid: Rgb::new(45, 45, 45),
    widget_inactive: Rgb::new(42, 42, 42),
    widget_hovered: Rgb::new(58, 58, 58),
    widget_active: Rgb::new(72, 72, 72),
    widget_open: Rgb::new(48, 48, 48),
    selection_bg: Rgb::new(55, 75, 110),
    selection_stroke: Rgb::new(235, 235, 235),
    buy: BUY_GREEN,
    sell: SELL_RED,
    mid: MID_BLUE,
    warning: WARNING_YELLOW,
};

pub const LIGHT_PALETTE: TradingPalette = TradingPalette {
    text: Rgb::new(25, 25, 25),
    muted: Rgb::new(75, 75, 75),
    window_fill: Rgb::new(248, 248, 248),
    panel_fill: Rgb::new(248, 248, 248),
    plot_bg: Rgb::new(255, 255, 255),
    faint_bg: Rgb::new(238, 238, 238),
    code_bg: Rgb::new(242, 242, 242),
    border: Rgb::new(125, 125, 125),
    grid: Rgb::new(210, 210, 210),
    widget_inactive: Rgb::new(232, 232, 232),
    widget_hovered: Rgb::new(220, 228, 240),
    widget_active: Rgb::new(205, 218, 236),
    widget_open: Rgb::new(225, 225, 225),
    selection_bg: Rgb::new(190, 215, 245),
    selection_stroke: Rgb::new(25, 25, 25),
    buy: BUY_GREEN,
    sell: SELL_RED,
    mid: Rgb::new(35, 95, 190),
    warning: Rgb::new(180, 140, 0),
};

pub fn palette(mode: ThemeMode) -> TradingPalette {
    match mode {
        ThemeMode::Dark => DARK_PALETTE,
        ThemeMode::Light => LIGHT_PALETTE,
    }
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

//! Thème egui partagé — une seule apparence fenêtre (sans contour parasite).

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use crate::{palette, Rgb, ThemeMode, TradingPalette};

/// Espacement standard stack (publishers + executor).
pub const ITEM_SPACING: egui::Vec2 = egui::vec2(6.0, 4.0);
pub const BUTTON_PADDING: egui::Vec2 = egui::vec2(8.0, 4.0);
/// Marge panneau central — `top` un peu plus large pour respirer sous la toolbar.
pub const CONTENT_INNER_MARGIN: egui::Margin = egui::Margin {
    top: 8,
    left: 4,
    right: 4,
    bottom: 4,
};

const THEME_UNKNOWN: u8 = 0;
const THEME_LIGHT: u8 = 1;
const THEME_DARK: u8 = 2;

static LAST_APPLIED_THEME: AtomicU8 = AtomicU8::new(THEME_UNKNOWN);
/// Dernière lecture OS non ambiguë — quand `system_theme()` est `None` un frame sur deux (macOS).
static LAST_KNOWN_OS_THEME: AtomicU8 = AtomicU8::new(THEME_UNKNOWN);

fn encode_theme_mode(mode: ThemeMode) -> u8 {
    if mode == ThemeMode::Dark {
        THEME_DARK
    } else {
        THEME_LIGHT
    }
}

fn decode_theme_mode(encoded: u8) -> Option<ThemeMode> {
    match encoded {
        THEME_DARK => Some(ThemeMode::Dark),
        THEME_LIGHT => Some(ThemeMode::Light),
        _ => None,
    }
}

pub fn color(rgb: Rgb) -> egui::Color32 {
    egui::Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

fn env_theme_override() -> Option<ThemeMode> {
    match std::env::var("AL_UI_THEME")
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("dark") => Some(ThemeMode::Dark),
        Some("light") => Some(ThemeMode::Light),
        _ => None,
    }
}

fn cached_env_theme() -> Option<ThemeMode> {
    static CACHE: OnceLock<Option<ThemeMode>> = OnceLock::new();
    *CACHE.get_or_init(env_theme_override)
}

fn os_theme_mode(ctx: &egui::Context) -> Option<ThemeMode> {
    ctx.system_theme().map(|theme| match theme {
        egui::Theme::Dark => ThemeMode::Dark,
        egui::Theme::Light => ThemeMode::Light,
    })
}

/// Thème OS via egui (`AL_UI_THEME` = override explicite).
pub fn detect_theme_mode(ctx: &egui::Context) -> Option<ThemeMode> {
    cached_env_theme().or_else(|| os_theme_mode(ctx))
}

/// Dernier thème appliqué — utilisé quand `system_theme()` est `None` (évite le scintillement clair/sombre).
fn theme_mode_from_sticky() -> ThemeMode {
    match LAST_APPLIED_THEME.load(Ordering::Relaxed) {
        THEME_DARK => ThemeMode::Dark,
        THEME_LIGHT => ThemeMode::Light,
        _ => ThemeMode::Light,
    }
}

/// OS avec mémoire — ne retombe pas sur clair quand `system_theme()` clignote.
fn os_theme_mode_sticky(ctx: &egui::Context) -> ThemeMode {
    if let Some(mode) = os_theme_mode(ctx) {
        LAST_KNOWN_OS_THEME.store(encode_theme_mode(mode), Ordering::Relaxed);
        return mode;
    }
    decode_theme_mode(LAST_KNOWN_OS_THEME.load(Ordering::Relaxed))
        .or_else(|| decode_theme_mode(LAST_APPLIED_THEME.load(Ordering::Relaxed)))
        .unwrap_or(ThemeMode::Light)
}

/// Résolution pour `apply_system_visuals` — seul endroit qui interroge l’OS (via le wrapper `run_native`).
fn resolve_theme_for_apply(ctx: &egui::Context) -> ThemeMode {
    if let Some(mode) = cached_env_theme() {
        return mode;
    }
    os_theme_mode_sticky(ctx)
}

/// Dernier thème enregistré par [`apply_system_visuals`] — ne pas utiliser pour peindre (préférer [`theme_mode_ctx`]).
pub fn theme_mode(ctx: &egui::Context) -> ThemeMode {
    let _ = ctx;
    cached_env_theme().unwrap_or_else(theme_mode_from_sticky)
}

/// Palette alignée sur les visuals egui déjà appliqués ce frame (évite décalage clair/sombre vs `theme_mode`).
pub fn theme_mode_ctx(ctx: &egui::Context) -> ThemeMode {
    if let Some(mode) = cached_env_theme() {
        return mode;
    }
    if ctx.style().visuals.dark_mode {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    }
}

pub fn theme_mode_ui(ui: &egui::Ui) -> ThemeMode {
    if ui.visuals().dark_mode {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    }
}

pub fn visuals_from_palette(mode: ThemeMode, trading: TradingPalette) -> egui::Visuals {
    let mut visuals = match mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };
    visuals.override_text_color = Some(color(trading.text));
    visuals.window_fill = color(trading.window_fill);
    visuals.panel_fill = color(trading.panel_fill);
    visuals.faint_bg_color = color(trading.faint_bg);
    visuals.extreme_bg_color = color(trading.plot_bg);
    visuals.code_bg_color = color(trading.code_bg);
    visuals.widgets.noninteractive.bg_fill = color(trading.panel_fill);
    visuals.widgets.inactive.bg_fill = color(trading.widget_inactive);
    visuals.widgets.hovered.bg_fill = color(trading.widget_hovered);
    visuals.widgets.active.bg_fill = color(trading.widget_active);
    visuals.widgets.open.bg_fill = color(trading.widget_open);
    visuals.selection.bg_fill = color(trading.selection_bg);
    visuals.selection.stroke.color = color(trading.selection_stroke);

    let widget_border = egui::Stroke::new(1.0_f32, color(trading.border));
    let widget_border_strong = egui::Stroke::new(1.25_f32, color(trading.mid));
    let widget_fg = egui::Stroke::new(1.0_f32, color(trading.text));
    visuals.window_stroke = egui::Stroke::NONE;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.inactive.bg_stroke = widget_border;
    visuals.widgets.hovered.bg_stroke = widget_border_strong;
    visuals.widgets.active.bg_stroke = widget_border_strong;
    // Contour menu ouvert = même que inactif (évite effet « parenthèses » si clip vertical).
    visuals.widgets.open.bg_stroke = widget_border;
    // fg_stroke requis pour coches, flèches ComboBox, etc. — ne pas mettre à NONE.
    visuals.widgets.noninteractive.fg_stroke = widget_fg;
    visuals.widgets.inactive.fg_stroke = widget_fg;
    visuals.widgets.hovered.fg_stroke = widget_fg;
    visuals.widgets.active.fg_stroke = widget_fg;
    visuals.widgets.open.fg_stroke = widget_fg;
    visuals
}

/// Couleur OpenGL/WGPU de fond viewport — alignée sur la palette stack (pas le défaut eframe ~noir).
pub fn stack_clear_color(visuals: &egui::Visuals) -> [f32; 4] {
    visuals.window_fill().to_normalized_gamma_f32()
}

pub fn apply_system_visuals(ctx: &egui::Context) {
    let mode = resolve_theme_for_apply(ctx);
    let encoded = encode_theme_mode(mode);
    let prev = LAST_APPLIED_THEME.load(Ordering::Relaxed);
    if prev != encoded || prev == THEME_UNKNOWN {
        LAST_APPLIED_THEME.store(encoded, Ordering::Relaxed);
        ctx.set_visuals(visuals_from_palette(mode, palette(mode)));
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = ITEM_SPACING;
        style.spacing.button_padding = BUTTON_PADDING;
        ctx.set_style(style);
    }
}

/// Fond unifié panneaux top (toolbar + bandeaux) — palette stack, pas le clear viewport (noir).
pub fn top_stack_fill(ctx: &egui::Context) -> egui::Color32 {
    color(palette(theme_mode_ctx(ctx)).panel_fill)
}

/// Peint tout le panneau top (évite une bande noire si un `add_space` laisse le viewport visible).
pub fn paint_top_stack_panel_bg(ui: &mut egui::Ui) {
    let fill = top_stack_fill(ui.ctx());
    let rect = ui.clip_rect().intersect(ui.max_rect());
    ui.painter().rect_filled(rect, 0.0, fill);
}

/// Comble un `TopBottomPanel` à hauteur fixe — sinon egui réserve moins que `exact_height` et le fond OS (noir) apparaît.
pub fn fill_top_panel_remainder(ui: &mut egui::Ui) {
    let h = ui.available_height();
    if h < 0.5 {
        return;
    }
    let w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, top_stack_fill(ui.ctx()));
}

/// Comble l’espace restant **dans** le panneau top (min_rect → max_rect), sans utiliser `available_height`
/// (qui peut couvrir toute la fenêtre → bande géante si mal utilisé).
pub fn fill_top_stack_remainder(ui: &mut egui::Ui) {
    let max = ui.max_rect();
    let used_bottom = ui.min_rect().bottom();
    let h = max.bottom() - used_bottom;
    if h < 0.5 {
        return;
    }
    let rect = egui::Rect::from_min_max(egui::pos2(max.left(), used_bottom), max.right_bottom());
    ui.painter().rect_filled(rect, 0.0, top_stack_fill(ui.ctx()));
}

/// Cadre panneau top (toolbar, bandeaux) — sans marge egui par défaut ni séparateur.
pub fn stack_top_panel_frame(ctx: &egui::Context) -> egui::Frame {
    let fill = top_stack_fill(ctx);
    egui::Frame::new()
        .fill(fill)
        .inner_margin(0.0)
        .stroke(egui::Stroke::NONE)
}

pub fn central_panel_frame(ctx: &egui::Context) -> egui::Frame {
    let fill = color(palette(theme_mode_ctx(ctx)).panel_fill);
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .inner_margin(CONTENT_INNER_MARGIN)
}

/// Panneau principal — pas de contour, fond unifié.
pub fn show_central_panel<R>(
    ctx: &egui::Context,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::CentralPanel::default()
        .frame(central_panel_frame(ctx))
        .show(ctx, add_contents)
}

/// Encadré interne (table, config) — fond seul, sans bord.
pub fn inset_frame(fill: egui::Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::NONE)
}

pub fn inset_frame_margin(fill: egui::Color32, margin: egui::Margin) -> egui::Frame {
    inset_frame(fill).inner_margin(margin)
}

/// Assombrit la fenêtre principale et bloque les interactions (popup sur viewport séparé).
pub fn show_modal_scrim(ctx: &egui::Context) {
    let rect = ctx
        .input(|i| i.viewport().inner_rect)
        .unwrap_or_else(|| ctx.screen_rect());
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("alphalagoon_modal_scrim"));
    ctx.layer_painter(layer)
        .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(175));
    egui::Area::new(egui::Id::new("alphalagoon_modal_scrim_block"))
        .order(egui::Order::Tooltip)
        .interactable(true)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(rect.size());
            ui.allocate_rect(rect, egui::Sense::click());
        });
}

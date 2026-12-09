//! Thème egui partagé — une seule apparence fenêtre (sans contour parasite).

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::OnceLock;

use crate::palette_config::palette_generation;
use crate::{palette, palette_semantic_epoch, Rgb, ThemeMode, TradingPalette};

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
static LAST_APPLIED_PALETTE_GENERATION: AtomicU32 = AtomicU32::new(u32::MAX);
/// Dernière lecture OS non ambiguë — quand `system_theme()` est `None` un frame sur deux (macOS).
static LAST_KNOWN_OS_THEME: AtomicU8 = AtomicU8::new(THEME_UNKNOWN);

/// Bascule apply seulement si l’OS annonce le nouveau mode N frames d’affilée (macOS instable).
const OS_THEME_ADOPT_STABLE_FRAMES: u32 = 8;

static OS_ADOPT_CANDIDATE: AtomicU8 = AtomicU8::new(THEME_UNKNOWN);
static OS_ADOPT_STREAK: AtomicU32 = AtomicU32::new(0);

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

pub fn color_alpha(rgb: Rgb, alpha: u8) -> egui::Color32 {
    let c = color(rgb);
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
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

/// macOS renvoie parfois `system_theme() == None` un frame sur deux — ne pas casser le debounce.
fn os_theme_mode_stable(ctx: &egui::Context) -> Option<ThemeMode> {
    if let Some(os) = os_theme_mode(ctx) {
        return Some(os);
    }
    decode_theme_mode(LAST_KNOWN_OS_THEME.load(Ordering::Relaxed)).or_else(|| {
        decode_theme_mode(LAST_APPLIED_THEME.load(Ordering::Relaxed))
    })
}

/// Thème OS via egui (`AL_UI_THEME` = override explicite).
pub fn detect_theme_mode(ctx: &egui::Context) -> Option<ThemeMode> {
    cached_env_theme().or_else(|| os_theme_mode(ctx))
}

/// Seul chemin pour **changer** le thème (`apply_system_visuals`).
fn resolve_theme_for_apply(ctx: &egui::Context) -> ThemeMode {
    if let Some(mode) = cached_env_theme() {
        OS_ADOPT_CANDIDATE.store(THEME_UNKNOWN, Ordering::Relaxed);
        OS_ADOPT_STREAK.store(0, Ordering::Relaxed);
        return mode;
    }

    let applied_enc = LAST_APPLIED_THEME.load(Ordering::Relaxed);
    let applied = decode_theme_mode(applied_enc);

    let Some(os) = os_theme_mode_stable(ctx) else {
        return decode_theme_mode(LAST_KNOWN_OS_THEME.load(Ordering::Relaxed))
            .or(applied)
            .unwrap_or(ThemeMode::Light);
    };

    let Some(applied) = applied else {
        // Boot : ne pas suivre `os` frame à frame (macOS peut osciller) — même debounce qu’en bascule.
        return debounce_os_adopt(os, ThemeMode::Light);
    };

    let applied_enc = encode_theme_mode(applied);
    let os_enc = encode_theme_mode(os);
    if os_enc == applied_enc {
        OS_ADOPT_CANDIDATE.store(THEME_UNKNOWN, Ordering::Relaxed);
        OS_ADOPT_STREAK.store(0, Ordering::Relaxed);
        LAST_KNOWN_OS_THEME.store(applied_enc, Ordering::Relaxed);
        return applied;
    }

    debounce_os_adopt(os, applied)
}

/// Adopte `os` seulement après [`OS_THEME_ADOPT_STABLE_FRAMES`] lectures identiques.
fn debounce_os_adopt(os: ThemeMode, hold: ThemeMode) -> ThemeMode {
    let os_enc = encode_theme_mode(os);
    let cand = OS_ADOPT_CANDIDATE.load(Ordering::Relaxed);
    if cand == os_enc {
        let streak = OS_ADOPT_STREAK.fetch_add(1, Ordering::Relaxed) + 1;
        if streak >= OS_THEME_ADOPT_STABLE_FRAMES {
            OS_ADOPT_STREAK.store(0, Ordering::Relaxed);
            OS_ADOPT_CANDIDATE.store(THEME_UNKNOWN, Ordering::Relaxed);
            LAST_KNOWN_OS_THEME.store(os_enc, Ordering::Relaxed);
            return os;
        }
    } else {
        OS_ADOPT_CANDIDATE.store(os_enc, Ordering::Relaxed);
        OS_ADOPT_STREAK.store(1, Ordering::Relaxed);
    }
    decode_theme_mode(LAST_KNOWN_OS_THEME.load(Ordering::Relaxed)).unwrap_or(hold)
}

/// Thème courant pour peindre — aligné sur les visuals egui déjà appliqués ce frame.
pub fn theme_mode(ctx: &egui::Context) -> ThemeMode {
    theme_mode_ctx(ctx)
}

/// Clé d’invalidation pour tableaux qui cachent des `Color32` (orders, …).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiColorCacheKey {
    pub theme: ThemeMode,
    pub palette_epoch: u8,
}

pub fn ui_color_cache_key(ctx: &egui::Context) -> UiColorCacheKey {
    UiColorCacheKey {
        theme: theme_mode_ctx(ctx),
        palette_epoch: palette_semantic_epoch(),
    }
}

/// Thème pour peindre (`ui_palette_ui`, caches couleurs) — aligné sur le dernier `apply_system_visuals`,
/// pas sur `visuals.dark_mode` seul (macOS peut osciller frame à frame avant debounce apply).
pub fn theme_mode_ctx(_ctx: &egui::Context) -> ThemeMode {
    if let Some(mode) = cached_env_theme() {
        return mode;
    }
    if let Some(mode) = decode_theme_mode(LAST_APPLIED_THEME.load(Ordering::Relaxed)) {
        return mode;
    }
    if let Some(mode) = decode_theme_mode(LAST_KNOWN_OS_THEME.load(Ordering::Relaxed)) {
        return mode;
    }
    ThemeMode::Light
}

pub fn theme_mode_ui(ui: &egui::Ui) -> ThemeMode {
    theme_mode_ctx(ui.ctx())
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
    let grid_stroke = egui::Stroke::new(1.0_f32, color(trading.grid));
    let widget_fg = egui::Stroke::new(1.0_f32, color(trading.text));
    visuals.window_stroke = egui::Stroke::NONE;
    // Separateurs `ui.separator()`, grilles `egui::Grid`, traits d’indentation (doc egui Visuals).
    visuals.widgets.noninteractive.bg_stroke = grid_stroke;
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

/// Thème déjà commité par `apply_system_visuals` (stable pour fond viewport WGPU).
pub fn applied_theme_mode() -> ThemeMode {
    if let Some(mode) = cached_env_theme() {
        return mode;
    }
    if let Some(mode) = decode_theme_mode(LAST_APPLIED_THEME.load(Ordering::Relaxed)) {
        return mode;
    }
    if let Some(mode) = decode_theme_mode(LAST_KNOWN_OS_THEME.load(Ordering::Relaxed)) {
        return mode;
    }
    ThemeMode::Light
}

/// Fond viewport stack — palette appliquée, pas `visuals` egui (peut osciller sur macOS).
pub fn stack_clear_color_for_applied_theme() -> [f32; 4] {
    let mode = applied_theme_mode();
    color(palette(mode).window_fill).to_normalized_gamma_f32()
}

/// Couleur OpenGL/WGPU de fond viewport — alignée sur la palette stack (pas le défaut eframe ~noir).
pub fn stack_clear_color(visuals: &egui::Visuals) -> [f32; 4] {
    let _ = visuals;
    stack_clear_color_for_applied_theme()
}

fn apply_already_ran_this_frame(ctx: &egui::Context) -> bool {
    let frame = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let id = egui::Id::new("alphalagoon_apply_system_visuals");
        if d.get_temp::<u64>(id) == Some(frame) {
            true
        } else {
            d.insert_temp(id, frame);
            false
        }
    })
}

/// Fenêtre principale : uniquement via [`crate::run_native`] (`StackClearColorApp`).
/// Viewports secondaires : [`apply_viewport_theme`].
pub fn apply_viewport_theme(ctx: &egui::Context) {
    apply_system_visuals_inner(ctx);
}

pub fn apply_system_visuals(ctx: &egui::Context) {
    apply_system_visuals_inner(ctx);
}

fn apply_system_visuals_inner(ctx: &egui::Context) {
    if apply_already_ran_this_frame(ctx) {
        return;
    }
    crate::palette_config::refresh_if_palette_referential_changed();
    let mode = resolve_theme_for_apply(ctx);
    let encoded = encode_theme_mode(mode);
    let generation = palette_generation();
    let prev_theme = LAST_APPLIED_THEME.load(Ordering::Relaxed);
    let prev_gen = LAST_APPLIED_PALETTE_GENERATION.load(Ordering::Relaxed);
    // Ne pas comparer `visuals.dark_mode` : sur macOS il peut osciller frame à frame alors que
    // `resolve_theme_for_apply` est stable — re-set_visuals à chaque frame = scintillement fenêtre.
    if prev_theme == encoded && prev_gen == generation && prev_theme != THEME_UNKNOWN {
        return;
    }
    LAST_APPLIED_THEME.store(encoded, Ordering::Relaxed);
    LAST_APPLIED_PALETTE_GENERATION.store(generation, Ordering::Relaxed);
    ctx.set_visuals(visuals_from_palette(mode, palette(mode)));
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = ITEM_SPACING;
    style.spacing.button_padding = BUTTON_PADDING;
    ctx.set_style(style);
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

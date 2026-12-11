//! Thème egui partagé — une seule apparence fenêtre (sans contour parasite).

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::time::Instant;

use crate::palette_config::{self, palette_generation, UiAppearance};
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
/// Même cadence que la sonde du référentiel — pas de lecture OS à chaque frame.
const SYSTEM_PROBE_MIN_MS: u128 = 350;
const SYSTEM_CONFIRM_PROBES: u32 = 2;
static LAST_SYSTEM_PROBE_MS: AtomicU32 = AtomicU32::new(0);
static SYSTEM_PROBE_ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();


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

/// Buy, sell, warning et courbes — un peu moins saturé quand HDR est forcé (`hdr_chroma`).
pub fn accent_color(rgb: Rgb) -> egui::Color32 {
    color(crate::palette_config::soften_for_hdr(rgb))
}

pub fn color_alpha(rgb: Rgb, alpha: u8) -> egui::Color32 {
    let c = color(rgb);
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

fn os_theme_mode(ctx: &egui::Context) -> Option<ThemeMode> {
    ctx.system_theme().map(|theme| match theme {
        egui::Theme::Dark => ThemeMode::Dark,
        egui::Theme::Light => ThemeMode::Light,
    })
}

/// `appearance: system` seulement. Deux sondes identiques (~350 ms) avant une bascule,
/// pour ignorer un `system_theme` macOS d’un seul tick. Pas de lecture à chaque frame.
struct SystemLatch {
    applied: u8,
    candidate: u8,
    hits: u32,
}

impl SystemLatch {
    const fn new() -> Self {
        Self {
            applied: THEME_UNKNOWN,
            candidate: THEME_UNKNOWN,
            hits: 0,
        }
    }

    fn observe(&mut self, os: Option<ThemeMode>) -> Option<ThemeMode> {
        let Some(os) = os else {
            return decode_theme_mode(self.applied);
        };
        let enc = encode_theme_mode(os);
        if self.applied == THEME_UNKNOWN {
            self.applied = enc;
            self.candidate = THEME_UNKNOWN;
            self.hits = 0;
            return Some(os);
        }
        if enc == self.applied {
            self.candidate = THEME_UNKNOWN;
            self.hits = 0;
            return decode_theme_mode(self.applied);
        }
        if self.candidate == enc {
            self.hits = self.hits.saturating_add(1);
        } else {
            self.candidate = enc;
            self.hits = 1;
        }
        if self.hits >= SYSTEM_CONFIRM_PROBES {
            self.applied = enc;
            self.candidate = THEME_UNKNOWN;
            self.hits = 0;
            return Some(os);
        }
        decode_theme_mode(self.applied)
    }
}

static SYSTEM_LATCH: std::sync::Mutex<SystemLatch> = std::sync::Mutex::new(SystemLatch::new());

fn system_probe_due(force: bool) -> bool {
    if force {
        return true;
    }
    let origin = SYSTEM_PROBE_ORIGIN.get_or_init(Instant::now);
    let elapsed = origin.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
    let last = LAST_SYSTEM_PROBE_MS.load(Ordering::Relaxed);
    u128::from(elapsed.saturating_sub(last)) >= SYSTEM_PROBE_MIN_MS
}

fn mark_system_probe() {
    let origin = SYSTEM_PROBE_ORIGIN.get_or_init(Instant::now);
    let elapsed = origin.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
    LAST_SYSTEM_PROBE_MS.store(elapsed, Ordering::Relaxed);
}

fn applied_mode() -> Option<ThemeMode> {
    decode_theme_mode(LAST_APPLIED_THEME.load(Ordering::Relaxed))
}

fn publish_mode(mode: ThemeMode) {
    LAST_APPLIED_THEME.store(encode_theme_mode(mode), Ordering::Relaxed);
}

/// Mode effectif. `dark` / `light` viennent du référentiel. `system` ne lit l’OS
/// que sur la fenêtre racine, au plus toutes les 350 ms.
fn resolve_mode(ctx: &egui::Context) -> ThemeMode {
    match palette_config::appearance() {
        UiAppearance::Dark => ThemeMode::Dark,
        UiAppearance::Light => ThemeMode::Light,
        UiAppearance::System => resolve_system_mode(ctx),
    }
}

fn resolve_system_mode(ctx: &egui::Context) -> ThemeMode {
    let known = applied_mode();
    if ctx.viewport_id() != egui::ViewportId::ROOT {
        return known.unwrap_or(ThemeMode::Light);
    }
    if !system_probe_due(known.is_none()) {
        return known.unwrap_or(ThemeMode::Light);
    }
    mark_system_probe();
    let mut latch = SYSTEM_LATCH.lock().unwrap_or_else(|err| err.into_inner());
    latch
        .observe(os_theme_mode(ctx))
        .or(known)
        .unwrap_or(ThemeMode::Light)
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

/// Thème pour peindre — le mode épinglé depuis `ui_palette.json` (`appearance`).
pub fn theme_mode_ctx(_ctx: &egui::Context) -> ThemeMode {
    if let Some(mode) = applied_mode() {
        return mode;
    }
    match palette_config::appearance() {
        UiAppearance::Dark => ThemeMode::Dark,
        UiAppearance::Light => ThemeMode::Light,
        UiAppearance::System => ThemeMode::Light,
    }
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
    // egui peint les boutons avec `weak_bg_fill`, pas `bg_fill`.
    visuals.widgets.noninteractive.weak_bg_fill = color(trading.panel_fill);
    visuals.widgets.inactive.weak_bg_fill = color(trading.widget_inactive);
    visuals.widgets.hovered.weak_bg_fill = color(trading.widget_hovered);
    visuals.widgets.active.weak_bg_fill = color(trading.widget_active);
    visuals.widgets.open.weak_bg_fill = color(trading.widget_open);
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
    applied_mode().unwrap_or_else(|| match palette_config::appearance() {
        UiAppearance::Dark => ThemeMode::Dark,
        UiAppearance::Light | UiAppearance::System => ThemeMode::Light,
    })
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

fn egui_theme_of(mode: ThemeMode) -> egui::Theme {
    match mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    }
}

/// Les deux slots reçoivent la palette du référentiel. Le gris egui par défaut ne reste pas en réserve.
fn install_stack_styles(ctx: &egui::Context) {
    install_font_faces(ctx);
    ctx.set_visuals_of(
        egui::Theme::Dark,
        visuals_from_palette(ThemeMode::Dark, palette(ThemeMode::Dark)),
    );
    ctx.set_visuals_of(
        egui::Theme::Light,
        visuals_from_palette(ThemeMode::Light, palette(ThemeMode::Light)),
    );
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = ITEM_SPACING;
        style.spacing.button_padding = BUTTON_PADDING;
        let fonts = crate::text_sizes();
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::proportional(fonts.legend),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::proportional(fonts.body),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::proportional(fonts.button),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::proportional(fonts.heading),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::monospace(fonts.monospace),
        );
    });
}

/// Les apps egui n’embarquent que les polices epaint. Le nom choisi dans `font_faces` passe en tête.
fn install_font_faces(ctx: &egui::Context) {
    let faces = crate::palette_config::font_faces();
    let mut fonts = egui::FontDefinitions::default();
    promote_face(&mut fonts, egui::FontFamily::Proportional, &faces.proportional);
    promote_face(&mut fonts, egui::FontFamily::Monospace, &faces.monospace);
    ctx.set_fonts(fonts);
}

fn promote_face(fonts: &mut egui::FontDefinitions, family: egui::FontFamily, name: &str) {
    let Some(list) = fonts.families.get_mut(&family) else {
        return;
    };
    if let Some(index) = list.iter().position(|item| item == name) {
        let chosen = list.remove(index);
        list.insert(0, chosen);
    }
}

fn pin_egui_theme(ctx: &egui::Context, mode: ThemeMode) {
    let pref = egui::ThemePreference::from(egui_theme_of(mode));
    if ctx.options(|opt| opt.theme_preference) != pref {
        ctx.set_theme(pref);
    }
}

fn apply_system_visuals_inner(ctx: &egui::Context) {
    if apply_already_ran_this_frame(ctx) {
        return;
    }
    palette_config::refresh_if_palette_referential_changed();
    let generation = palette_generation();
    if let Some(mode) = applied_mode() {
        let fixed = match palette_config::appearance() {
            UiAppearance::Dark => Some(ThemeMode::Dark),
            UiAppearance::Light => Some(ThemeMode::Light),
            UiAppearance::System => None,
        };
        if fixed == Some(mode)
            && LAST_APPLIED_PALETTE_GENERATION.load(Ordering::Relaxed) == generation
        {
            pin_egui_theme(ctx, mode);
            return;
        }
    }
    let mode = resolve_mode(ctx);
    publish_mode(mode);
    if LAST_APPLIED_PALETTE_GENERATION.load(Ordering::Relaxed) != generation {
        install_stack_styles(ctx);
        LAST_APPLIED_PALETTE_GENERATION.store(generation, Ordering::Relaxed);
    }
    pin_egui_theme(ctx, mode);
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

#[cfg(test)]
mod tests {
    use super::SystemLatch;
    use crate::palette_config::parse_appearance;
    use crate::ThemeMode;
    use crate::palette_config::UiAppearance;

    #[test]
    fn appearance_values() {
        assert_eq!(parse_appearance("system").unwrap(), UiAppearance::System);
        assert_eq!(parse_appearance(" Dark ").unwrap(), UiAppearance::Dark);
        assert_eq!(parse_appearance("light").unwrap(), UiAppearance::Light);
        assert!(parse_appearance("auto").is_err());
    }

    #[test]
    fn system_latch_ignores_a_single_glitch() {
        let mut latch = SystemLatch::new();
        assert_eq!(latch.observe(None), None);
        assert_eq!(latch.observe(Some(ThemeMode::Dark)), Some(ThemeMode::Dark));
        assert_eq!(latch.observe(Some(ThemeMode::Light)), Some(ThemeMode::Dark));
        assert_eq!(latch.observe(None), Some(ThemeMode::Dark));
        assert_eq!(latch.observe(Some(ThemeMode::Light)), Some(ThemeMode::Light));
    }

    #[test]
    fn egui_slot_roundtrip_keeps_fill_and_text() {
        let ctx = egui::Context::default();
        let fill = egui::Color32::from_rgb(1, 2, 3);
        let text = egui::Color32::from_rgb(4, 5, 6);
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = fill;
        visuals.override_text_color = Some(text);
        ctx.set_visuals_of(egui::Theme::Dark, visuals);
        ctx.set_theme(egui::Theme::Dark);
        let got = ctx.style_of(egui::Theme::Dark);
        assert_eq!(got.visuals.window_fill, fill);
        assert_eq!(got.visuals.override_text_color, Some(text));
    }
}

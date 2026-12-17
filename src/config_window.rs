//! Fenêtre de configuration détachable (viewport OS) — pattern emergency_panel / orderbook stack.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use eframe::egui::{self, FontId, RichText};
use serde_json::Value;

use crate::egui_theme;
use crate::text_sizes;

/// Hauteur alignée barre IPC / champs read-only (emergency_panel, …).
pub const TOOLBAR_CONTROL_HEIGHT: f32 = 24.0;

/// Libellé du bouton toolbar → deep link Config Manager.
pub const MENU_CONFIG_LABEL: &str = "Config Manager";

/// Taille par défaut des fenêtres config.
pub const CONFIG_WINDOW_SIZE: egui::Vec2 = egui::vec2(460.0, 520.0);

/// Fenêtre config plus haute (sélection de paires, listes longues).
pub const CONFIG_WINDOW_SIZE_TALL: egui::Vec2 = egui::vec2(520.0, 720.0);

const MIN_VIEWPORT_SIZE: egui::Vec2 = egui::vec2(360.0, 280.0);

const GEOMETRY_PERSIST_KEYS: &[&str] = &["gui_geometry", "window_geometry", "app_geometry"];

/// Parse `WxH` persist (ex. `1280x720`).
pub fn parse_window_geometry_wxh(geometry: &str) -> Option<egui::Vec2> {
    let normalized = geometry
        .trim()
        .to_ascii_lowercase()
        .replace('×', "x")
        .replace(' ', "");
    let (w, h) = normalized.split_once('x')?;
    let w: f32 = w.parse().ok()?;
    let h: f32 = h.parse().ok()?;
    if w >= MIN_VIEWPORT_SIZE.x && h >= MIN_VIEWPORT_SIZE.y {
        Some(egui::vec2(w, h))
    } else {
        None
    }
}

pub fn is_geometry_persist_key(key: &str) -> bool {
    GEOMETRY_PERSIST_KEYS
        .iter()
        .any(|k| key.eq_ignore_ascii_case(k))
}

/// Diff persist ne contient que des clés géométrie (resize live sans reload settings).
pub fn is_geometry_only_persist_diff(diff: &Value) -> bool {
    let Some(obj) = diff.as_object() else {
        return false;
    };
    if obj.is_empty() {
        return false;
    }
    obj.keys()
        .all(|k| !k.starts_with('_') && is_geometry_persist_key(k))
}

pub fn geometry_from_persist_value(value: &Value) -> Option<String> {
    let obj = value.as_object()?;
    for key in GEOMETRY_PERSIST_KEYS {
        if let Some(v) = obj.get(*key).and_then(|v| v.as_str()) {
            let t = v.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

/// Redimensionne la fenêtre principale (viewport root) sans réinitialiser le persist UI.
pub fn apply_live_window_geometry_to_root_viewport(ctx: &egui::Context, geometry: &str) {
    let Some(size) = parse_window_geometry_wxh(geometry) else {
        tracing::warn!("WINDOW_GEOMETRY_LIVE_SKIP | invalid={geometry:?}");
        return;
    };
    clear_viewport_size_hint(ctx, ctx.viewport_id());
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    tracing::info!(
        "WINDOW_GEOMETRY_LIVE | w={:.0} h={:.0}",
        size.x,
        size.y
    );
}

fn initial_size_key(viewport_id: egui::ViewportId) -> egui::Id {
    egui::Id::new((viewport_id, "initial_size_set"))
}

/// Viewport redimensionnable : `inner_size` uniquement à la première ouverture.
/// Sans ça, egui force la taille par défaut à chaque frame et le resize devient saccadé.
pub fn resizable_viewport_builder(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    title: impl Into<String>,
    default_size: egui::Vec2,
) -> egui::ViewportBuilder {
    let sized_key = initial_size_key(viewport_id);
    let mut builder = egui::ViewportBuilder::default()
        .with_title(title.into())
        .with_resizable(true)
        .with_min_inner_size(MIN_VIEWPORT_SIZE);
    if !ctx.data(|d| d.get_temp::<bool>(sized_key).unwrap_or(false)) {
        builder = builder.with_inner_size(default_size);
        ctx.data_mut(|d| d.insert_temp(sized_key, true));
    }
    builder
}

/// Même builder, avec une position d'ouverture imposée.
///
/// `place_at` ne doit être `Some` que les frames où la fenêtre doit être
/// replacée. Les frames suivantes omettent la position pour laisser le déplacement utilisateur.
pub fn resizable_viewport_builder_placed(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    title: impl Into<String>,
    default_size: egui::Vec2,
    place_at: Option<egui::Pos2>,
) -> egui::ViewportBuilder {
    let mut builder = resizable_viewport_builder(ctx, viewport_id, title, default_size);
    if let Some(pos) = place_at {
        builder = builder.with_position(pos);
    }
    builder
}

/// Clic qui doit retrouver une fenêtre déjà ouverte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetachedReveal {
    /// Premier plan. Replacement seulement si la barre de titre n'est plus sur la fenêtre parente.
    IfLost,
    /// Replace toujours sur la fenêtre parente.
    Force,
}

const DETACHED_FORCE_FRAMES: u8 = 2;
const DETACHED_TRACK_FRAMES: u8 = 6;
const REVEAL_IF_LOST: u8 = 1;
const REVEAL_FORCE: u8 = 2;
const TITLE_BAR_POINTS: f32 = 36.0;
const PARENT_NEIGHBORHOOD: f32 = 80.0;
const VISIBLE_OVERLAP_W: f32 = 160.0;
const VISIBLE_OVERLAP_H: f32 = 80.0;

#[derive(Clone, Copy)]
struct DetachedRevealState {
    force_frames: u8,
    track_frames: u8,
}

fn detached_shown_key(viewport_id: egui::ViewportId) -> egui::Id {
    egui::Id::new((viewport_id, "detached_shown"))
}

fn detached_state_key(viewport_id: egui::ViewportId) -> egui::Id {
    egui::Id::new((viewport_id, "detached_reveal_state"))
}

fn reveal_request_key(viewport_id: egui::ViewportId) -> egui::Id {
    egui::Id::new((viewport_id, "detached_reveal_request"))
}

/// Demande de ramener une fenêtre détachée. Consommée par [`begin_detached_viewport`].
pub fn request_detached_viewport_reveal(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    mode: DetachedReveal,
) {
    let value = match mode {
        DetachedReveal::IfLost => REVEAL_IF_LOST,
        DetachedReveal::Force => REVEAL_FORCE,
    };
    let key = reveal_request_key(viewport_id);
    ctx.data_mut(|d| {
        let prev = d.get_temp::<u8>(key).unwrap_or(0);
        d.insert_temp(key, prev.max(value));
    });
}

/// Oublie l'état d'ouverture (fenêtre fermée). La prochaine ouverture est recentrée sur le parent.
pub fn end_detached_viewport(ctx: &egui::Context, viewport_id: egui::ViewportId) {
    clear_viewport_size_hint(ctx, viewport_id);
    ctx.data_mut(|d| {
        d.remove::<bool>(detached_shown_key(viewport_id));
        d.remove::<DetachedRevealState>(detached_state_key(viewport_id));
        d.remove::<u8>(reveal_request_key(viewport_id));
    });
}

/// À appeler chaque frame où la fenêtre détachée est affichée.
///
/// Retourne la position à passer au builder quand il faut la poser sur le parent.
/// macOS cascade les fenêtres du même titre : sans position explicite, la deuxième
/// ouverture sort de l'écran et la fenêtre parente reste bloquée.
pub fn begin_detached_viewport(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    default_size: egui::Vec2,
) -> Option<egui::Pos2> {
    let shown_key = detached_shown_key(viewport_id);
    let request_key = reveal_request_key(viewport_id);
    let (was_shown, request) = ctx.data_mut(|d| {
        let was_shown = d.get_temp::<bool>(shown_key).unwrap_or(false);
        d.insert_temp(shown_key, true);
        let request = d.get_temp::<u8>(request_key);
        if request.is_some() {
            d.remove::<u8>(request_key);
        }
        (was_shown, request)
    });
    let just_opened = !was_shown;

    let mut state = ctx
        .data(|d| d.get_temp::<DetachedRevealState>(detached_state_key(viewport_id)))
        .unwrap_or(DetachedRevealState {
            force_frames: 0,
            track_frames: 0,
        });
    if just_opened || request == Some(REVEAL_FORCE) {
        state.force_frames = state.force_frames.max(DETACHED_FORCE_FRAMES);
        state.track_frames = state.track_frames.max(DETACHED_TRACK_FRAMES);
    }
    let misses = child_title_misses_parent(ctx, viewport_id);
    if request == Some(REVEAL_IF_LOST) && (misses || just_opened) {
        state.force_frames = state.force_frames.max(DETACHED_FORCE_FRAMES);
        state.track_frames = state.track_frames.max(DETACHED_TRACK_FRAMES);
    }

    let place = state.force_frames > 0 || (state.track_frames > 0 && misses);
    if state.force_frames > 0 {
        state.force_frames -= 1;
    } else if state.track_frames > 0 {
        if misses {
            state.track_frames -= 1;
        } else {
            state.track_frames = 0;
        }
    }
    let state_key = detached_state_key(viewport_id);
    ctx.data_mut(|d| {
        if state.force_frames == 0 && state.track_frames == 0 {
            d.remove::<DetachedRevealState>(state_key);
        } else {
            d.insert_temp(state_key, state);
        }
    });

    if request.is_some() || place {
        focus_detached_viewport(ctx, viewport_id);
    }
    if !place {
        return None;
    }
    let pos = anchor_on_parent(ctx, viewport_id, default_size);
    ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::OuterPosition(pos));
    Some(pos)
}

fn focus_detached_viewport(ctx: &egui::Context, viewport_id: egui::ViewportId) {
    ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Focus);
}

fn child_title_misses_parent(ctx: &egui::Context, viewport_id: egui::ViewportId) -> bool {
    let parent = ctx.input(|i| i.viewport().outer_rect);
    let child = ctx.input_for(viewport_id, |i| i.viewport().outer_rect);
    match (parent, child) {
        (Some(parent), Some(child)) => title_bar_misses_parent(parent, child),
        _ => true,
    }
}

fn anchor_on_parent(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    default_size: egui::Vec2,
) -> egui::Pos2 {
    let parent = ctx.input(|i| i.viewport().outer_rect).unwrap_or_else(|| {
        egui::Rect::from_min_size(egui::pos2(80.0, 48.0), egui::vec2(1100.0, 720.0))
    });
    let child_size = ctx
        .input_for(viewport_id, |i| i.viewport().outer_rect.map(|rect| rect.size()))
        .filter(|size| size.x >= 64.0 && size.y >= 64.0)
        .unwrap_or(default_size);
    detached_viewport_anchor(parent.min, parent.size(), child_size)
}

/// Barre de titre hors de la fenêtre parente (et pas juste à côté).
fn title_bar_misses_parent(parent: egui::Rect, child: egui::Rect) -> bool {
    if parent.width() < 1.0
        || parent.height() < 1.0
        || child.width() < 1.0
        || child.height() < 1.0
    {
        return true;
    }
    let title = egui::Rect::from_min_size(
        child.min,
        egui::vec2(child.width(), TITLE_BAR_POINTS.min(child.height())),
    );
    if parent.expand(PARENT_NEIGHBORHOOD).intersects(title) {
        return false;
    }
    let overlap = parent.intersect(child);
    let visible = overlap.width() >= VISIBLE_OVERLAP_W && overlap.height() >= VISIBLE_OVERLAP_H;
    !visible
}

/// Coin haut-gauche de la fenêtre détachée, sur la fenêtre parente.
fn detached_viewport_anchor(
    parent_min: egui::Pos2,
    parent_size: egui::Vec2,
    child_size: egui::Vec2,
) -> egui::Pos2 {
    let margin = 24.0;
    let child_w = child_size.x.max(1.0);
    let child_h = child_size.y.max(1.0);
    let mut x = parent_min.x + 40.0;
    let mut y = parent_min.y + 36.0;
    if child_w + margin <= parent_size.x {
        let max_x = parent_min.x + parent_size.x - child_w - margin;
        x = x.min(max_x).max(parent_min.x);
    } else {
        x = parent_min.x + 16.0;
    }
    if child_h + margin <= parent_size.y {
        let max_y = parent_min.y + parent_size.y - child_h - margin;
        y = y.min(max_y).max(parent_min.y);
    } else {
        y = parent_min.y + 16.0;
    }
    let max_x = (parent_min.x + parent_size.x - 48.0).max(parent_min.x);
    let max_y = (parent_min.y + parent_size.y - 48.0).max(parent_min.y);
    egui::pos2(x.clamp(parent_min.x, max_x), y.clamp(parent_min.y, max_y))
}

fn clear_initial_size_hint(ctx: &egui::Context, viewport_id: egui::ViewportId) {
    ctx.data_mut(|d| d.remove::<bool>(initial_size_key(viewport_id)));
}

pub fn clear_viewport_size_hint(ctx: &egui::Context, viewport_id: egui::ViewportId) {
    clear_initial_size_hint(ctx, viewport_id);
}

/// Titre barre OS : « {app} — Configuration ».
pub fn config_viewport_title(app_title: &str) -> String {
    format!("{app_title} — Configuration")
}

/// Identifiant viewport config pour une app mono-fenêtre.
pub fn config_viewport_id(app_id: &str) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("alphalagoon_config_viewport", app_id))
}

/// Identifiant viewport config lié à une fenêtre parente (ex. orderbook dupliqué).
pub fn paired_config_viewport_id(app_id: &str, parent: egui::ViewportId) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("alphalagoon_config_viewport", app_id, parent))
}

/// Lance Config Manager pour le crate courant (`APP_PERSIST_ID` si défini).
pub fn open_config_manager_for_crate(crate_app_id: &str) {
    open_config_manager(&resolve_persist_app_id(crate_app_id));
}

/// Bouton / menu toolbar — hauteur et rayon alignés (`Config Manager`, Export, Rafraîchir).
pub fn toolbar_styled_button(label: RichText) -> egui::Button<'static> {
    egui::Button::new(label)
        .corner_radius(4.0)
        .min_size(egui::vec2(0.0, TOOLBAR_CONTROL_HEIGHT))
}

/// Bouton toolbar : ouvre Config Manager sur la section persist de cette app.
pub fn config_manager_toolbar_button(ui: &mut egui::Ui, crate_app_id: &str) -> bool {
    let response = ui.add(toolbar_styled_button(
        RichText::new(MENU_CONFIG_LABEL).font(FontId::proportional(text_sizes().toolbar)),
    ));
    if response.clicked() {
        open_config_manager_for_crate(crate_app_id);
        true
    } else {
        false
    }
}

/// Ancien bouton — ouvrait une fenêtre config in-app (préférer `config_manager_toolbar_button`).
pub fn menu_config_button(ui: &mut egui::Ui, open: &mut bool) -> bool {
    if ui.button(MENU_CONFIG_LABEL).clicked() {
        *open = true;
        true
    } else {
        false
    }
}

/// Affiche une fenêtre OS détachable si `open` est vrai. Met à jour `open` à la fermeture.
pub fn show_config_viewport(
    ctx: &egui::Context,
    app_id: &str,
    app_title: &str,
    open: &mut bool,
    add_contents: impl FnMut(&mut egui::Ui),
) {
    show_config_viewport_sized(ctx, app_id, app_title, open, CONFIG_WINDOW_SIZE, add_contents);
}

/// Variante avec taille initiale personnalisée.
pub fn show_config_viewport_sized(
    ctx: &egui::Context,
    app_id: &str,
    app_title: &str,
    open: &mut bool,
    default_size: egui::Vec2,
    add_contents: impl FnMut(&mut egui::Ui),
) {
    show_config_viewport_with_id_sized(
        ctx,
        config_viewport_id(app_id),
        app_title,
        open,
        default_size,
        add_contents,
    );
}

/// Variante avec identifiant viewport explicite (fenêtres multiples).
pub fn show_config_viewport_with_id(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    app_title: &str,
    open: &mut bool,
    add_contents: impl FnMut(&mut egui::Ui),
) {
    show_config_viewport_with_id_sized(
        ctx,
        viewport_id,
        app_title,
        open,
        CONFIG_WINDOW_SIZE,
        add_contents,
    );
}

pub fn show_config_viewport_with_id_sized(
    ctx: &egui::Context,
    viewport_id: egui::ViewportId,
    app_title: &str,
    open: &mut bool,
    default_size: egui::Vec2,
    mut add_contents: impl FnMut(&mut egui::Ui),
) {
    if !*open {
        clear_initial_size_hint(ctx, viewport_id);
        return;
    }
    let title = config_viewport_title(app_title);
    let mut still_open = *open;
    ctx.show_viewport_immediate(
        viewport_id,
        resizable_viewport_builder(ctx, viewport_id, title, default_size),
        |ctx, _class| {
            egui_theme::apply_viewport_theme(ctx);
            egui_theme::show_central_panel(ctx, |ui| {
                ui.heading("Configuration");
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt(egui::Id::new((viewport_id, "config_scroll")))
                    .auto_shrink([false, false])
                    .show(ui, |ui| add_contents(ui));
            });
            if ctx.input(|i| i.viewport().close_requested()) {
                still_open = false;
            }
        },
    );
    if !still_open {
        clear_initial_size_hint(ctx, viewport_id);
    }
    *open = still_open;
}

/// Grille lecture seule label / valeur (endpoints stack, inject).
pub fn readonly_grid(ui: &mut egui::Ui, id: &str, rows: &[(&str, &str)]) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .striped(true)
        .show(ui, |ui| {
            for (label, value) in rows {
                ui.label(egui::RichText::new(*label).weak());
                ui.add(
                    egui::Label::new(egui::RichText::new(*value).monospace())
                        .wrap()
                        .selectable(true),
                );
                ui.end_row();
            }
        });
}

/// Pied de page chemins config (référence + runtime).
pub fn config_paths_footer(ui: &mut egui::Ui, reference: &str, runtime: &str) {
    ui.separator();
    ui.label("Référence:");
    ui.add(
        egui::Label::new(egui::RichText::new(reference).monospace().small())
            .wrap()
            .selectable(true),
    );
    ui.label("Overrides (config/local):");
    ui.add(
        egui::Label::new(egui::RichText::new(runtime).monospace().small())
            .wrap()
            .selectable(true),
    );
}

/// Bundle macOS Config Manager (`io.aestrk.configmanager`).
pub const CONFIG_MANAGER_BUNDLE_ID: &str = "io.aestrk.configmanager";

/// Schéma URL deep link : `io.aestrk.configmanager://app/<app_id>`.
pub const CONFIG_MANAGER_URL_SCHEME: &str = "io.aestrk.configmanager";

/// Lance Config Manager (macOS `open`), optionnellement sur la section d'une app.
/// Une seule fenêtre côté Config Manager (`Window` + deep link sur l'existant).
pub fn open_config_manager(app_id: &str) {
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let url = format!("{CONFIG_MANAGER_URL_SCHEME}://app/{app_id}");
        let _ = Command::new("open").arg(url).status();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app_id;
    }
}

/// Corps standard du menu config : Config Manager + chemins fichiers.
pub fn minimal_config_panel(ui: &mut egui::Ui, app_id: &str, reference: &str, runtime: &str) {
    config_manager_hint(ui, app_id);
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(
            "Les modifications enregistrées dans Config Manager sont poussées en temps réel (bus ZMQ).",
        )
        .weak()
        .small(),
    );
    config_paths_footer(ui, reference, runtime);
}

/// ID stack (`APP_PERSIST_ID`) ou nom crate Rust.
fn resolve_persist_app_id(crate_app_id: &str) -> String {
    app_runtime::persist_app_id(crate_app_id)
}

/// Installe l'écouteur ZMQ + relay (une fois par app).
fn ensure_config_persist_listener(ctx: &egui::Context, app_id: &str, env_keys: &[&str]) {
    static INSTALLED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let persist_id = resolve_persist_app_id(app_id);
    let key = if env_keys.is_empty() {
        persist_id.clone()
    } else {
        format!("{persist_id}\0{}", env_keys.join("\0"))
    };
    let mut installed = INSTALLED
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if !installed.insert(key) {
        return;
    }
    let ctx = ctx.clone();
    let persist_id = persist_id.clone();
    app_runtime::install_config_persist_listener(&persist_id, move || {
        ctx.request_repaint();
    });
    if std::env::var("CONFIG_PERSIST_RELAY_EXTERNAL")
        .map(|v| {
            let v = v.trim().to_lowercase();
            !(v == "1" || v == "true" || v == "yes" || v == "on")
        })
        .unwrap_or(true)
    {
        app_runtime::ensure_config_persist_relay();
    }
}

/// À appeler en tête de `update()` — `Some(persist)` si Config Manager a poussé une mise à jour.
pub fn poll_config_persist(
    ctx: &egui::Context,
    app_id: &str,
    env_keys: &[&str],
) -> Option<Value> {
    poll_config_persist_for(ctx, app_id, env_keys)
}

/// Applique `statics_auto_reload` (persist) et commande `statics_consumer_reload`.
pub fn process_statics_consumer_config(sync: &ConfigPersistSync) {
    reference_client::process_statics_consumer_config_sync(
        sync.persist.as_ref(),
        &sync.commands,
    );
}

/// Mise à jour bus config persist (réglages + commandes éphémères).
pub struct ConfigPersistSync {
    pub persist: Option<serde_json::Value>,
    pub persist_diff: serde_json::Value,
    pub commands: Vec<app_runtime::ConfigPersistCommand>,
}

/// Variante avec les mêmes `env_keys` que `AppPaths::runtime_settings_file`.
pub fn poll_config_persist_sync_for(
    ctx: &egui::Context,
    app_id: &str,
    env_keys: &[&str],
) -> Option<ConfigPersistSync> {
    let persist_id = resolve_persist_app_id(app_id);
    ensure_config_persist_listener(ctx, app_id, env_keys);
    let message = app_runtime::take_config_persist_update(&persist_id)?;
    let commands = message.commands.clone();
    let persist_diff = message.persist_diff.clone();
    let filtered = app_runtime::filter_persist_for_app(&persist_id, &message.persist);
    let mut msg = message;
    msg.persist = filtered.clone();
    let persist = if persist_payload_nonempty(&filtered) {
        app_runtime::apply_config_persist_message(&persist_id, env_keys, &msg)
            .ok()
            .filter(|v| persist_payload_nonempty(v))
            .map(|v| app_runtime::expand_persist_for_reload(&persist_id, env_keys, &v))
    } else {
        let _ = app_runtime::apply_config_persist_message(&persist_id, env_keys, &msg);
        None
    };
    Some(ConfigPersistSync {
        persist_diff,
        persist,
        commands,
    })
}

fn persist_payload_nonempty(persist: &serde_json::Value) -> bool {
    persist
        .as_object()
        .is_some_and(|obj| obj.iter().any(|(k, v)| !k.starts_with('_') && !v.is_null()))
}

/// Variante avec les mêmes `env_keys` que `AppPaths::runtime_settings_file`.
pub fn poll_config_persist_for(
    ctx: &egui::Context,
    app_id: &str,
    env_keys: &[&str],
) -> Option<serde_json::Value> {
    poll_config_persist_sync_for(ctx, app_id, env_keys).and_then(|sync| sync.persist)
}

/// Applique le reload si Config Manager a poussé une mise à jour persist.
pub fn sync_config_persist(
    ctx: &egui::Context,
    app_id: &str,
    reload: impl FnOnce(Option<Value>),
) {
    sync_config_persist_for(ctx, app_id, &[], reload);
}

/// Persist + commandes éphémères (tests audio, etc.).
pub fn sync_config_persist_with(
    ctx: &egui::Context,
    app_id: &str,
    reload: impl FnOnce(&ConfigPersistSync),
) {
    sync_config_persist_with_for(ctx, app_id, &[], reload);
}

pub fn sync_config_persist_with_for(
    ctx: &egui::Context,
    app_id: &str,
    env_keys: &[&str],
    reload: impl FnOnce(&ConfigPersistSync),
) {
    if let Some(sync) = poll_config_persist_sync_for(ctx, app_id, env_keys) {
        process_statics_consumer_config(&sync);
        let geometry_only = is_geometry_only_persist_diff(&sync.persist_diff);
        if geometry_only {
            if let Some(geom) = geometry_from_persist_value(&sync.persist_diff) {
                apply_live_window_geometry_to_root_viewport(ctx, &geom);
            }
        }
        if !geometry_only || !sync.commands.is_empty() {
            reload(&sync);
        }
    }
}

/// Variante avec les mêmes `env_keys` que `AppPaths::runtime_settings_file`.
pub fn sync_config_persist_for(
    ctx: &egui::Context,
    app_id: &str,
    env_keys: &[&str],
    reload: impl FnOnce(Option<Value>),
) {
    if let Some(sync) = poll_config_persist_sync_for(ctx, app_id, env_keys) {
        process_statics_consumer_config(&sync);
        reload(sync.persist);
    }
}

/// Bloc standard : IPC + préférences → Config Manager.
pub fn config_manager_hint(ui: &mut egui::Ui, app_id: &str) {
    ui.separator();
    ui.label(egui::RichText::new("IPC et préférences").strong());
    ui.label(
        "Ports, endpoints et options persistées — éditez dans Config Manager (Registre IPC + onglet app). Les changements enregistrés sont poussés sur le bus config en temps réel.",
    );
    if ui.button("Ouvrir Config Manager").clicked() {
        open_config_manager(app_id);
    }
}

#[cfg(test)]
mod detached_viewport_tests {
    use super::{detached_viewport_anchor, title_bar_misses_parent};

    #[test]
    fn anchor_stays_on_parent_when_child_is_larger() {
        let parent = egui::pos2(100.0, 80.0);
        let pos = detached_viewport_anchor(parent, egui::vec2(900.0, 600.0), egui::vec2(1500.0, 820.0));
        assert!(pos.x >= parent.x && pos.x < parent.x + 900.0);
        assert!(pos.y >= parent.y && pos.y < parent.y + 600.0);
    }

    #[test]
    fn anchor_keeps_small_child_inside_parent() {
        let parent = egui::pos2(200.0, 100.0);
        let parent_size = egui::vec2(1600.0, 1000.0);
        let child = egui::vec2(960.0, 640.0);
        let pos = detached_viewport_anchor(parent, parent_size, child);
        assert!(pos.x >= parent.x);
        assert!(pos.y >= parent.y);
        assert!(pos.x + child.x <= parent.x + parent_size.x - 24.0);
        assert!(pos.y + child.y <= parent.y + parent_size.y - 24.0);
    }

    #[test]
    fn title_off_to_the_right_counts_as_lost() {
        let parent = egui::Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(900.0, 600.0));
        let child = egui::Rect::from_min_size(egui::pos2(2200.0, 80.0), egui::vec2(1500.0, 820.0));
        assert!(title_bar_misses_parent(parent, child));
    }

    #[test]
    fn title_on_parent_is_found() {
        let parent = egui::Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(1200.0, 800.0));
        let child = egui::Rect::from_min_size(egui::pos2(140.0, 116.0), egui::vec2(960.0, 640.0));
        assert!(!title_bar_misses_parent(parent, child));
    }

    #[test]
    fn window_beside_parent_is_not_lost() {
        let parent = egui::Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(800.0, 600.0));
        let child = egui::Rect::from_min_size(egui::pos2(920.0, 80.0), egui::vec2(700.0, 500.0));
        assert!(!title_bar_misses_parent(parent, child));
    }
}

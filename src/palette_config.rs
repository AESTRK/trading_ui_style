//! Chargement palette depuis `AL_UI_PALETTE_REFERENTIAL` (référentiel seul).

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use once_cell::sync::Lazy;
use serde::Deserialize;

use crate::{Rgb, ThemeMode, TradingPalette};

pub const PATH_ENV: &str = "AL_UI_PALETTE_REFERENTIAL";

static LAST_CONTENT_HASH: Lazy<RwLock<u64>> = Lazy::new(|| RwLock::new(0));
static LAST_PALETTE_PROBE: Lazy<Mutex<Instant>> = Lazy::new(|| Mutex::new(Instant::now()));
const PALETTE_PROBE_MIN: Duration = Duration::from_millis(350);

static ACTIVE: Lazy<RwLock<LoadedPalette>> = Lazy::new(|| {
    let loaded = load_palette()
        .unwrap_or_else(|e| panic!("{PATH_ENV} requis — inject suite / launcher. Détail: {e}"));
    if let Ok(h) = referential_content_hash() {
        *LAST_CONTENT_HASH.write().expect("palette hash lock") = h;
    }
    publish_appearance(loaded.appearance);
    RwLock::new(loaded)
});

static PALETTE_GENERATION: AtomicU32 = AtomicU32::new(0);
static APPEARANCE_BITS: AtomicU8 = AtomicU8::new(0);
static LAST_PALETTE_PROBE_MS: AtomicU32 = AtomicU32::new(0);
static PALETTE_PROBE_ORIGIN: OnceLock<Instant> = OnceLock::new();

const APPEARANCE_SYSTEM: u8 = 0;
const APPEARANCE_LIGHT: u8 = 1;
const APPEARANCE_DARK: u8 = 2;

/// Mode d’affichage — seule source : `ui_palette.json` → `appearance`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAppearance {
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug)]
pub struct LoadedPalette {
    pub appearance: UiAppearance,
    pub semantic_epoch: u8,
    pub semantic: SemanticColors,
    pub banner: BannerColors,
    pub table_state: TableStateStrength,
    pub app_chrome: AppChromePalette,
    pub dark: TradingPalette,
    pub light: TradingPalette,
    pub chart: ChartPalette,
    pub fonts: crate::TradingTextSizes,
    pub font_faces: FontFaceNames,
    pub window_hdr: WindowHdr,
    pub hdr_chroma: f32,
    pub pnl_flat_abs: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct SemanticColors {
    pub buy_green: Rgb,
    pub sell_red: Rgb,
    pub mid_blue: Rgb,
    pub warning_yellow: Rgb,
    pub order_new_highlight: Rgb,
}

#[derive(Clone, Copy, Debug)]
pub struct BannerColors {
    pub network_ok: Rgb,
    pub network_alert: Rgb,
    pub resolved: Rgb,
    pub carnets_warn: Rgb,
    pub neutral: Rgb,
}

#[derive(Clone, Copy, Debug)]
pub struct TableStateStrength {
    pub row_fill: f32,
    pub chip_fill: f32,
}

#[derive(Clone, Debug)]
pub struct AppChromePalette {
    pub danger_button: Rgb,
    pub my_order: Rgb,
    pub venue_label: VenueLabelRgb,
    pub validation: ValidationRgb,
    pub overlay_warn: Rgb,
    pub overlay_highlight: Rgb,
    pub risk_equity_caption: ThemeRgbPair,
    pub algo_executor_inset_panel: Rgb,
    pub algo_executor_inset_text_muted: Rgb,
    pub statics_feedback_banner: Rgb,
}

#[derive(Clone, Copy, Debug)]
pub struct VenueLabelRgb {
    pub binance: Rgb,
    pub coinbase: Rgb,
    pub okx: Rgb,
    pub kraken: Rgb,
}

impl VenueLabelRgb {
    pub fn for_venue(&self, venue: &str) -> Rgb {
        match venue.trim().to_ascii_lowercase().as_str() {
            "binance" => self.binance,
            "coinbase" => self.coinbase,
            "okx" => self.okx,
            "kraken" => self.kraken,
            other => panic!("app_chrome.venue_label — venue inconnue: {other}"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ValidationRgb {
    pub fail: Rgb,
    pub warn: Rgb,
    pub warn_soft: Rgb,
    pub ok: Rgb,
    pub ok_alt: Rgb,
    pub neutral: Rgb,
    pub muted_gold: Rgb,
}

#[derive(Clone, Debug)]
pub struct KlinesCoveragePalette {
    pub stored: ThemeRgbPair,
    pub gap: ThemeRgbPair,
}

#[derive(Clone, Debug)]
pub struct ChartPalette {
    pub pnl_realized: Rgb,
    pub pnl_unrealized_line: Rgb,
    pub pnl_unrealized_fill: ThemeRgbPair,
    pub klines_gap_skip_memory: ThemeRgbPair,
    pub klines_coverage: KlinesCoveragePalette,
    pub exposure_default: ThemeExposurePair,
    pub exposure_capital_plateau: ThemeExposurePair,
    pub exposure_venue_scope: VenueScopeColors,
}

#[derive(Clone, Copy, Debug)]
pub struct ThemeRgbPair {
    pub dark: Rgb,
    pub light: Rgb,
}

#[derive(Clone, Copy, Debug)]
pub struct ExposureRgbPair {
    pub capital_line: Rgb,
    pub capital_area: Rgb,
    pub crypto_line: Rgb,
    pub crypto_area: Rgb,
}

#[derive(Clone, Debug)]
pub struct ThemeExposurePair {
    pub dark: ExposureRgbPair,
    pub light: ExposureRgbPair,
}

#[derive(Clone, Debug)]
pub struct VenueScopeColors {
    pub binance: ThemeExposurePair,
    pub coinbase: ThemeExposurePair,
    pub okx: ThemeExposurePair,
    pub kraken: ThemeExposurePair,
}

impl VenueScopeColors {
    pub fn crypto_for_venue(&self, venue: &str, mode: ThemeMode) -> Option<ExposureRgbPair> {
        let pair = match venue.trim().to_ascii_lowercase().as_str() {
            "binance" => &self.binance,
            "coinbase" => &self.coinbase,
            "okx" => &self.okx,
            "kraken" => &self.kraken,
            _ => return None,
        };
        Some(match mode {
            ThemeMode::Dark => pair.dark,
            ThemeMode::Light => pair.light,
        })
    }
}

#[derive(Debug, Deserialize)]
struct ReferentialDoc {
    schema: String,
    id: String,
    appearance: String,
    semantic_epoch: u8,
    semantic: JsonSemantic,
    banner: JsonBanner,
    table_state: JsonTableState,
    app_chrome: JsonAppChrome,
    themes: JsonThemes,
    chart: JsonChart,
    #[serde(default)]
    fonts: JsonFonts,
    #[serde(default)]
    font_faces: JsonFontFaces,
    #[serde(default = "default_hdr_off")]
    hdr: String,
    #[serde(default = "default_hdr_chroma")]
    hdr_chroma: f32,
    #[serde(default = "default_pnl_flat_abs")]
    pnl_flat_abs: f64,
}

#[derive(Clone, Debug)]
pub struct FontFaceNames {
    pub proportional: String,
    pub monospace: String,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct JsonFontFaces {
    proportional: String,
    monospace: String,
}

impl Default for JsonFontFaces {
    fn default() -> Self {
        Self {
            proportional: "Ubuntu-Light".to_string(),
            monospace: "Hack".to_string(),
        }
    }
}

impl JsonFontFaces {
    fn into_names(self) -> FontFaceNames {
        FontFaceNames {
            proportional: builtin_face(&self.proportional, "Ubuntu-Light"),
            monospace: builtin_face(&self.monospace, "Hack"),
        }
    }
}

fn default_hdr_off() -> String {
    "off".to_string()
}

fn default_hdr_chroma() -> f32 {
    0.82
}

fn default_pnl_flat_abs() -> f64 {
    0.01
}

fn parse_window_hdr(raw: &str) -> WindowHdr {
    match raw.trim().to_ascii_lowercase().as_str() {
        "on" => WindowHdr::On,
        "system" => WindowHdr::System,
        _ => WindowHdr::Off,
    }
}

fn builtin_face(name: &str, fallback: &str) -> String {
    match name {
        "Ubuntu-Light" | "Hack" | "NotoEmoji-Regular" | "emoji-icon-font" => name.to_string(),
        _ => fallback.to_string(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct JsonFonts {
    toolbar: f32,
    table: f32,
    table_header: f32,
    heading: f32,
    chart_label: f32,
    small_chart_title: f32,
    status: f32,
    button: f32,
    body: f32,
    legend: f32,
    monospace: f32,
    caption: f32,
    side_toggle: f32,
    orderbook_waiting: f32,
    orderbook_tick: f32,
    tooltip_section: f32,
    mini_chart_title: f32,
    session_title: f32,
    emphasis: f32,
    price_emphasis: f32,
    detail_title: f32,
    kpi: f32,
    stat_value: f32,
    catalog_header: f32,
}

impl Default for JsonFonts {
    fn default() -> Self {
        let d = crate::TradingTextSizes::orders_defaults();
        Self {
            toolbar: d.toolbar,
            table: d.table,
            table_header: d.table_header,
            heading: d.heading,
            chart_label: d.chart_label,
            small_chart_title: d.small_chart_title,
            status: d.status,
            button: d.button,
            body: d.body,
            legend: d.legend,
            monospace: d.monospace,
            caption: d.caption,
            side_toggle: d.side_toggle,
            orderbook_waiting: d.orderbook_waiting,
            orderbook_tick: d.orderbook_tick,
            tooltip_section: d.tooltip_section,
            mini_chart_title: d.mini_chart_title,
            session_title: d.session_title,
            emphasis: d.emphasis,
            price_emphasis: d.price_emphasis,
            detail_title: d.detail_title,
            kpi: d.kpi,
            stat_value: d.stat_value,
            catalog_header: d.catalog_header,
        }
    }
}

impl JsonFonts {
    fn into_sizes(self) -> crate::TradingTextSizes {
        let clamp = |v: f32| v.clamp(1.0, 96.0);
        crate::TradingTextSizes {
            toolbar: clamp(self.toolbar),
            table: clamp(self.table),
            table_header: clamp(self.table_header),
            heading: clamp(self.heading),
            chart_label: clamp(self.chart_label),
            small_chart_title: clamp(self.small_chart_title),
            status: clamp(self.status),
            button: clamp(self.button),
            body: clamp(self.body),
            legend: clamp(self.legend),
            monospace: clamp(self.monospace),
            caption: clamp(self.caption),
            side_toggle: clamp(self.side_toggle),
            orderbook_waiting: clamp(self.orderbook_waiting),
            orderbook_tick: clamp(self.orderbook_tick),
            tooltip_section: clamp(self.tooltip_section),
            mini_chart_title: clamp(self.mini_chart_title),
            session_title: clamp(self.session_title),
            emphasis: clamp(self.emphasis),
            price_emphasis: clamp(self.price_emphasis),
            detail_title: clamp(self.detail_title),
            kpi: clamp(self.kpi),
            stat_value: clamp(self.stat_value),
            catalog_header: clamp(self.catalog_header),
        }
    }
}

#[derive(Debug, Deserialize)]
struct JsonAppChrome {
    danger_button: RgbTriplet,
    my_order: RgbTriplet,
    venue_label: JsonVenueLabels,
    validation: JsonValidation,
    overlay_fill_rgb: JsonOverlayFill,
    risk_equity_caption: JsonThemeRgbPair,
    algo_executor_inset: JsonAlgoInset,
    statics_feedback_banner: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonVenueLabels {
    binance: RgbTriplet,
    coinbase: RgbTriplet,
    okx: RgbTriplet,
    kraken: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonValidation {
    fail: RgbTriplet,
    warn: RgbTriplet,
    warn_soft: RgbTriplet,
    ok: RgbTriplet,
    ok_alt: RgbTriplet,
    neutral: RgbTriplet,
    muted_gold: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonOverlayFill {
    warn: RgbTriplet,
    highlight: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonAlgoInset {
    panel: RgbTriplet,
    text_muted: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonTableState {
    row_fill: f32,
    chip_fill: f32,
}

#[derive(Debug, Deserialize)]
struct JsonSemantic {
    buy_green: RgbTriplet,
    sell_red: RgbTriplet,
    mid_blue: RgbTriplet,
    warning_yellow: RgbTriplet,
    order_new_highlight: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonBanner {
    network_ok: RgbTriplet,
    network_alert: RgbTriplet,
    resolved: RgbTriplet,
    carnets_warn: RgbTriplet,
    neutral: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonThemes {
    dark: JsonTradingTheme,
    light: JsonTradingTheme,
}

#[derive(Debug, Deserialize)]
struct JsonTradingTheme {
    text: RgbTriplet,
    muted: RgbTriplet,
    window_fill: RgbTriplet,
    panel_fill: RgbTriplet,
    plot_bg: RgbTriplet,
    faint_bg: RgbTriplet,
    code_bg: RgbTriplet,
    border: RgbTriplet,
    grid: RgbTriplet,
    widget_inactive: RgbTriplet,
    widget_hovered: RgbTriplet,
    widget_active: RgbTriplet,
    widget_open: RgbTriplet,
    selection_bg: RgbTriplet,
    selection_stroke: RgbTriplet,
    buy: RgbTriplet,
    sell: RgbTriplet,
    mid: RgbTriplet,
    warning: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonKlinesCoverage {
    stored: JsonThemeRgbPair,
    gap: JsonThemeRgbPair,
}

#[derive(Debug, Deserialize)]
struct JsonChart {
    pnl_realized: RgbTriplet,
    pnl_unrealized_line: RgbTriplet,
    pnl_unrealized_fill: JsonThemeRgbPair,
    klines_gap_skip_memory: JsonThemeRgbPair,
    klines_coverage: JsonKlinesCoverage,
    exposure_default: JsonThemeExposurePair,
    exposure_capital_plateau: JsonExposurePairThemes,
    exposure_venue_scope: JsonVenueScope,
}

#[derive(Debug, Deserialize)]
struct JsonVenueScope {
    binance: JsonExposurePairThemes,
    coinbase: JsonExposurePairThemes,
    okx: JsonExposurePairThemes,
    kraken: JsonExposurePairThemes,
}

#[derive(Debug, Deserialize)]
struct JsonThemeRgbPair {
    dark: RgbTriplet,
    light: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonThemeExposurePair {
    dark: JsonExposureRgb,
    light: JsonExposureRgb,
}

#[derive(Debug, Deserialize)]
struct JsonExposurePairThemes {
    dark: JsonLineArea,
    light: JsonLineArea,
}

#[derive(Debug, Deserialize)]
struct JsonLineArea {
    line: RgbTriplet,
    area: RgbTriplet,
}

#[derive(Debug, Deserialize)]
struct JsonExposureRgb {
    capital_line: RgbTriplet,
    capital_area: RgbTriplet,
    crypto_line: RgbTriplet,
    crypto_area: RgbTriplet,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct RgbTriplet([u8; 3]);

impl From<RgbTriplet> for Rgb {
    fn from(t: RgbTriplet) -> Self {
        Rgb::new(t.0[0], t.0[1], t.0[2])
    }
}

pub fn active() -> LoadedPalette {
    ACTIVE.read().expect("palette lock").clone()
}

pub fn semantic_epoch() -> u8 {
    active().semantic_epoch
}

pub fn trading_palette(mode: ThemeMode) -> TradingPalette {
    let mut palette = match mode {
        ThemeMode::Dark => active().dark,
        ThemeMode::Light => active().light,
    };
    palette.buy = soften_for_hdr(palette.buy);
    palette.sell = soften_for_hdr(palette.sell);
    palette.mid = soften_for_hdr(palette.mid);
    palette.warning = soften_for_hdr(palette.warning);
    palette
}

pub fn table_state_strength() -> TableStateStrength {
    active().table_state
}

pub fn text_sizes() -> crate::TradingTextSizes {
    active().fonts
}

pub fn font_faces() -> FontFaceNames {
    active().font_faces.clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowHdr {
    /// Fenêtres egui en sRGB, gamme étendue coupée. Réglages Système inchangés.
    Off,
    /// Fenêtres egui en sRGB étendu, gamme étendue demandée. Réglages Système inchangés.
    On,
    /// Laisser AppKit choisir (profil écran).
    System,
}

pub fn window_hdr() -> WindowHdr {
    active().window_hdr
}

/// 1 = couleurs du référentiel. Plus bas seulement si HDR est « Forcé ».
pub fn hdr_chroma() -> f32 {
    if window_hdr() == WindowHdr::Off {
        return 1.0;
    }
    active().hdr_chroma
}

pub fn soften_for_hdr(rgb: Rgb) -> Rgb {
    let t = hdr_chroma();
    if t >= 0.999 {
        return rgb;
    }
    let mix = |channel: u8| -> u8 {
        let v = f32::from(channel);
        (v * t + 136.0 * (1.0 - t)).round().clamp(0.0, 255.0) as u8
    };
    Rgb::new(mix(rgb.r), mix(rgb.g), mix(rgb.b))
}

pub fn pnl_flat_abs() -> f64 {
    active().pnl_flat_abs
}

pub fn palette_generation() -> u32 {
    PALETTE_GENERATION.load(Ordering::Relaxed)
}

pub fn appearance() -> UiAppearance {
    let _ = &*ACTIVE;
    match APPEARANCE_BITS.load(Ordering::Relaxed) {
        APPEARANCE_LIGHT => UiAppearance::Light,
        APPEARANCE_DARK => UiAppearance::Dark,
        _ => UiAppearance::System,
    }
}

fn publish_appearance(appearance: UiAppearance) {
    let bits = match appearance {
        UiAppearance::System => APPEARANCE_SYSTEM,
        UiAppearance::Light => APPEARANCE_LIGHT,
        UiAppearance::Dark => APPEARANCE_DARK,
    };
    APPEARANCE_BITS.store(bits, Ordering::Relaxed);
}

pub fn parse_appearance(raw: &str) -> Result<UiAppearance> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "system" => Ok(UiAppearance::System),
        "light" => Ok(UiAppearance::Light),
        "dark" => Ok(UiAppearance::Dark),
        other => bail!("ui_palette appearance invalide: {other} (system|dark|light)"),
    }
}

static PALETTE_PROBE_INFLIGHT: AtomicBool = AtomicBool::new(false);

fn probe_palette_referential() {
    let Some(path) = referential_path_buf() else {
        return;
    };
    let hash = match file_content_hash(&path) {
        Ok(h) => h,
        Err(e) => {
            tracing::debug!(target: "ui_palette", "référentiel illisible (refresh ignoré): {e:#}");
            return;
        }
    };
    if *LAST_CONTENT_HASH.read().expect("palette hash lock") == hash {
        return;
    }
    let next = match load_palette() {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!(target: "ui_palette", "rechargement palette ignoré: {e:#}");
            return;
        }
    };
    publish_appearance(next.appearance);
    *ACTIVE.write().expect("palette lock") = next;
    *LAST_CONTENT_HASH.write().expect("palette hash lock") = hash;
    PALETTE_GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// `true` si le délai mini entre deux sondes est écoulé. La relecture fichier tourne hors thread UI.
pub fn refresh_if_palette_referential_changed() -> bool {
    let origin = PALETTE_PROBE_ORIGIN.get_or_init(Instant::now);
    let elapsed = origin.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
    let last = LAST_PALETTE_PROBE_MS.load(Ordering::Relaxed);
    if u128::from(elapsed.saturating_sub(last)) < PALETTE_PROBE_MIN.as_millis() {
        return false;
    }
    let Ok(mut probe) = LAST_PALETTE_PROBE.lock() else {
        return false;
    };
    let now = Instant::now();
    if now.duration_since(*probe) < PALETTE_PROBE_MIN {
        return false;
    }
    *probe = now;
    LAST_PALETTE_PROBE_MS.store(elapsed, Ordering::Relaxed);
    drop(probe);

    if PALETTE_PROBE_INFLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return true;
    }
    if std::thread::Builder::new()
        .name("ui-palette-probe".into())
        .spawn(|| {
            probe_palette_referential();
            PALETTE_PROBE_INFLIGHT.store(false, Ordering::Release);
        })
        .is_err()
    {
        probe_palette_referential();
        PALETTE_PROBE_INFLIGHT.store(false, Ordering::Release);
    }
    true
}

fn referential_path_buf() -> Option<std::path::PathBuf> {
    std::env::var(PATH_ENV)
        .ok()
        .and_then(|p| expand_tilde(&p).ok())
        .map(std::path::PathBuf::from)
}

fn file_content_hash(path: &Path) -> Result<u64> {
    let bytes = fs::read(path)?;
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    Ok(hasher.finish())
}

fn referential_content_hash() -> Result<u64> {
    let path = referential_path_buf().with_context(|| format!("{PATH_ENV} manquant"))?;
    file_content_hash(&path)
}

fn expand_tilde(path: &str) -> Result<String> {
    let trimmed = path.trim();
    if let Some(rest) = trimmed.strip_prefix("~/") {
        let home = std::env::var("HOME").context("HOME requis pour ~ dans AL_UI_PALETTE_REFERENTIAL")?;
        return Ok(format!("{home}/{rest}"));
    }
    Ok(trimmed.to_string())
}

fn load_palette() -> Result<LoadedPalette> {
    let path = std::env::var(PATH_ENV)
        .with_context(|| format!("{PATH_ENV} manquant — inject suite / launcher"))?;
    let expanded = expand_tilde(&path)?;
    let raw = fs::read_to_string(Path::new(&expanded))
        .with_context(|| format!("lecture référentiel ui_palette: {expanded}"))?;
    let doc: ReferentialDoc = serde_json::from_str(&raw).context("JSON ui_palette invalide")?;
    if doc.schema != "alpha_lagoon_referential_v1" || doc.id != "ui_palette" {
        bail!(
            "ui_palette.json attendu schema=alpha_lagoon_referential_v1 id=ui_palette (reçu {} / {})",
            doc.schema,
            doc.id
        );
    }
    let appearance = parse_appearance(&doc.appearance)?;
    Ok(doc.into_loaded(appearance))
}

impl ReferentialDoc {
    fn into_loaded(self, appearance: UiAppearance) -> LoadedPalette {
        let semantic = SemanticColors {
            buy_green: self.semantic.buy_green.into(),
            sell_red: self.semantic.sell_red.into(),
            mid_blue: self.semantic.mid_blue.into(),
            warning_yellow: self.semantic.warning_yellow.into(),
            order_new_highlight: self.semantic.order_new_highlight.into(),
        };
        let banner = BannerColors {
            network_ok: self.banner.network_ok.into(),
            network_alert: self.banner.network_alert.into(),
            resolved: self.banner.resolved.into(),
            carnets_warn: self.banner.carnets_warn.into(),
            neutral: self.banner.neutral.into(),
        };
        LoadedPalette {
            appearance,
            semantic_epoch: self.semantic_epoch,
            semantic,
            banner,
            table_state: TableStateStrength {
                row_fill: self.table_state.row_fill,
                chip_fill: self.table_state.chip_fill,
            },
            app_chrome: app_chrome_from_json(self.app_chrome),
            dark: trading_from_json(&self.themes.dark),
            light: trading_from_json(&self.themes.light),
            chart: chart_from_json(self.chart),
            fonts: self.fonts.into_sizes(),
            font_faces: self.font_faces.into_names(),
            window_hdr: parse_window_hdr(&self.hdr),
            hdr_chroma: self.hdr_chroma.clamp(0.5, 1.0),
            pnl_flat_abs: self.pnl_flat_abs.max(0.0),
        }
    }
}

fn app_chrome_from_json(c: JsonAppChrome) -> AppChromePalette {
    AppChromePalette {
        danger_button: c.danger_button.into(),
        my_order: c.my_order.into(),
        venue_label: VenueLabelRgb {
            binance: c.venue_label.binance.into(),
            coinbase: c.venue_label.coinbase.into(),
            okx: c.venue_label.okx.into(),
            kraken: c.venue_label.kraken.into(),
        },
        validation: ValidationRgb {
            fail: c.validation.fail.into(),
            warn: c.validation.warn.into(),
            warn_soft: c.validation.warn_soft.into(),
            ok: c.validation.ok.into(),
            ok_alt: c.validation.ok_alt.into(),
            neutral: c.validation.neutral.into(),
            muted_gold: c.validation.muted_gold.into(),
        },
        overlay_warn: c.overlay_fill_rgb.warn.into(),
        overlay_highlight: c.overlay_fill_rgb.highlight.into(),
        risk_equity_caption: pair(
            c.risk_equity_caption.dark,
            c.risk_equity_caption.light,
        ),
        algo_executor_inset_panel: c.algo_executor_inset.panel.into(),
        algo_executor_inset_text_muted: c.algo_executor_inset.text_muted.into(),
        statics_feedback_banner: c.statics_feedback_banner.into(),
    }
}

fn trading_from_json(t: &JsonTradingTheme) -> TradingPalette {
    TradingPalette {
        text: t.text.into(),
        muted: t.muted.into(),
        window_fill: t.window_fill.into(),
        panel_fill: t.panel_fill.into(),
        plot_bg: t.plot_bg.into(),
        faint_bg: t.faint_bg.into(),
        code_bg: t.code_bg.into(),
        border: t.border.into(),
        grid: t.grid.into(),
        widget_inactive: t.widget_inactive.into(),
        widget_hovered: t.widget_hovered.into(),
        widget_active: t.widget_active.into(),
        widget_open: t.widget_open.into(),
        selection_bg: t.selection_bg.into(),
        selection_stroke: t.selection_stroke.into(),
        buy: t.buy.into(),
        sell: t.sell.into(),
        mid: t.mid.into(),
        warning: t.warning.into(),
    }
}

fn chart_from_json(c: JsonChart) -> ChartPalette {
    ChartPalette {
        pnl_realized: c.pnl_realized.into(),
        pnl_unrealized_line: c.pnl_unrealized_line.into(),
        pnl_unrealized_fill: pair(c.pnl_unrealized_fill.dark, c.pnl_unrealized_fill.light),
        klines_gap_skip_memory: pair(
            c.klines_gap_skip_memory.dark,
            c.klines_gap_skip_memory.light,
        ),
        klines_coverage: KlinesCoveragePalette {
            stored: pair(c.klines_coverage.stored.dark, c.klines_coverage.stored.light),
            gap: pair(c.klines_coverage.gap.dark, c.klines_coverage.gap.light),
        },
        exposure_default: ThemeExposurePair {
            dark: exposure_pair(&c.exposure_default.dark),
            light: exposure_pair(&c.exposure_default.light),
        },
        exposure_capital_plateau: ThemeExposurePair {
            dark: line_area_pair(&c.exposure_capital_plateau.dark),
            light: line_area_pair(&c.exposure_capital_plateau.light),
        },
        exposure_venue_scope: venue_scope_colors_from_json(&c.exposure_venue_scope),
    }
}

fn pair(dark: RgbTriplet, light: RgbTriplet) -> ThemeRgbPair {
    ThemeRgbPair {
        dark: dark.into(),
        light: light.into(),
    }
}

fn exposure_pair(e: &JsonExposureRgb) -> ExposureRgbPair {
    ExposureRgbPair {
        capital_line: e.capital_line.into(),
        capital_area: e.capital_area.into(),
        crypto_line: e.crypto_line.into(),
        crypto_area: e.crypto_area.into(),
    }
}

fn line_area_pair(la: &JsonLineArea) -> ExposureRgbPair {
    ExposureRgbPair {
        capital_line: la.line.into(),
        capital_area: la.area.into(),
        crypto_line: Rgb::new(0, 0, 0),
        crypto_area: Rgb::new(0, 0, 0),
    }
}

fn venue_crypto_pair(la: &JsonLineArea) -> ExposureRgbPair {
    ExposureRgbPair {
        capital_line: Rgb::new(0, 0, 0),
        capital_area: Rgb::new(0, 0, 0),
        crypto_line: la.line.into(),
        crypto_area: la.area.into(),
    }
}

fn venue_theme_pair(v: &JsonExposurePairThemes) -> ThemeExposurePair {
    ThemeExposurePair {
        dark: venue_crypto_pair(&v.dark),
        light: venue_crypto_pair(&v.light),
    }
}

fn venue_scope_colors_from_json(v: &JsonVenueScope) -> VenueScopeColors {
    VenueScopeColors {
        binance: venue_theme_pair(&v.binance),
        coinbase: venue_theme_pair(&v.coinbase),
        okx: venue_theme_pair(&v.okx),
        kraken: venue_theme_pair(&v.kraken),
    }
}
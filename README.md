# trading_ui_style


> **IPC** : registre [runtime/ipc.json](https://github.com/AESTRK/config_manager/blob/main/config/runtime/ipc.json) · inject `@ipc.<canal>` au boot (pas de port en dur dans le code). Voir [IPC_AND_LOGS.md](https://github.com/AESTRK/config_manager/blob/main/config/IPC_AND_LOGS.md).
> Crate Rust partagé — thème jour/nuit, palettes, couleurs et formatters UI pour les applications de trading egui.  
Teintes stack : référentiel `ui_palette.json` (inject `AL_UI_PALETTE_REFERENTIAL`) — doc `config_manager/docs/GUI_UI_PALETTE_POLICY.md`.

## Rôle dans l'écosystème

Bibliothèque de style commune consommée par les applications Rust (`orderbook`, `chartboard`, `statics_currency`, `portfolio`, `risk`, …). Centralise les couleurs achat/vente, les palettes clair/sombre, les bandeaux connectivité / issues et les helpers de formatage pour garantir une cohérence visuelle entre les outils.

## Entrées et sorties

### Fonctionnel

| Entrées | Sorties |
|---------|---------|
| Mode thème appelant (clair / sombre) | Palette cohérente buy/sell/mid/widgets |
| Valeurs numériques (pct, EUR, volume) | Chaînes formatées pour affichage UI |
| Variation % (positive / négative) | Couleur conditionnelle (`pct_rgb`) |

### Technique

| Entrées | Sorties |
|---------|---------|
| `ThemeMode` / `palette(mode)` | `TradingPalette`, `LIGHT_PALETTE`, `DARK_PALETTE` |
| `f64` (montants, volumes) | `String` via `format_pct`, `format_eur_compact`, `format_volume_compact` |
| — | `Rgb`, `TEXT_SIZES`, constantes `BUY_GREEN`, `SELL_RED`, `MID_BLUE` |

## Stack technique

| Composant | Détail |
|-----------|--------|
| Langage | Rust 2024 |
| Dépendances runtime | `egui` 0.31 (module `banner` uniquement) |
| Type | Bibliothèque (`lib` uniquement, pas de binaire) |

## API principale

| Export | Description |
|--------|-------------|
| `TradingPalette`, `ThemeMode`, `palette(mode)` | Couleurs fenêtre **clair / sombre** (référentiel `themes.dark` / `themes.light`) |
| `run_native` | **Seul** chemin d’`apply` thème sur la fenêtre principale (wrapper `StackClearColorApp`) |
| `apply_viewport_theme` | Viewports secondaires (`show_viewport_immediate`, config, logs) — **pas** dans `App::update` |
| `theme_mode_ctx` | Mode `appearance` du référentiel (`system` \| `dark` \| `light`) ; fond viewport = palette appliquée |
| `buy_green()`, `sell_red()`, `banner_*`, … | Sémantique chargée depuis `ui_palette.json` |
| `UiPalette`, `ui_palette_ctx`, `ui_palette_ui` | Palette egui unique (toutes les GUIs) |
| `chart_colors` | Courbes Risk / klines / PnL (`exposure_scope_plot_colors`, `PNL_REALIZED`, …) |
| `TEXT_SIZES` | Tailles de police standardisées |
| `format_pct`, `format_eur_compact`, `format_volume_compact` | Formatters |
| `pct_rgb` | Couleur conditionnelle selon variation |
| `hide_dock_requested` | Lit `ALPHA_LAGOON_HIDE_DOCK` (masque l’icône Dock côté macOS) |
| `prepare_native_options` | Applique le masquage Dock sur `eframe::NativeOptions` |
| `run_native` | `eframe::run_native` + masquage Dock quand le launcher le demande |
| `apply_launcher_hide_dock!` | Compatibilité — préférer `run_native` |
| `banner::draw_feed_banner` | Bandeau réseau 2 lignes (titre, métriques, stats WS, bouton) |
| `banner::draw_secondary_banner` | Bandeau secondaire (carnets, API absente, connectivité) |
| `banner::WsDowntimeStats` | Dernière coupure / cumul / déconnexions |
| `app_issues` / `issues` | Bandeaux classifiés (`IssueBannerController`) — clé stable sur tick durée (`banner_line_key`) : seul l'âge change sans fermer la ligne |
| `issue_strip_blink_enabled`, `feed_banner_blink_alert` | Clignotement bandeaux (~2 Hz) ; `AL_UI_ISSUE_STRIP_BLINK=0` pour couper — `GUI_ISSUE_STRIP_POLICY.md` |
| `draw_filter_selection_row`, `FilterBarActions` | Barre filtres / sélection partagée (apps stack) |
| `text_sizes()`, `install_font_faces` | Typographie depuis `ui_palette.json` (préférer à `TEXT_SIZES` historique) |
| `pnl_flat_abs()` | Seuil PnL neutre (défaut 0.01) — couleur texte et stats rapport |
| `window_hdr` / palette `hdr` | Fenêtres egui : **Off** (sRGB forcé), **On** (HDR / extended sRGB), **System** ; `hdr_chroma` adoucit buy/sell sur écrans HDR |
| `table_state` | Fonds ON/OFF tableaux (`enabled_row_fill`, `on_off_cell`, `TABLE_STATE_*`) |
| `egui_theme::paint_top_stack_panel_bg` | Fond unifié derrière toolbar + bandeaux en haut de fenêtre |
| `egui_theme::top_stack_fill` | Couleur de fond du stack top (clair / sombre) |

## Launcher / Dock macOS

Le launcher Xcode définit `ALPHA_LAGOON_HIDE_DOCK=1` pour toute la stack (équivalent de `macos_dock.py` côté Python/Tk). Avec cette variable, les apps macOS passent `ActivationPolicy::Accessory` au `EventLoopBuilder` winit : **pas d’icône dans le Dock** pour chaque process (binaire non bundle).

Repli ponctuel si une version macOS / winit pose problème (fenêtre invisible) : définir **`ALPHA_LAGOON_GUI_REGULAR=1`** pour forcer une app normale avec icône Dock.

Chaque app GUI Rust doit lancer sa fenêtre via `trading_ui_style::run_native` — le masquage Dock suit `ALPHA_LAGOON_HIDE_DOCK` :

```rust
trading_ui_style::run_native(
    APP_TITLE,
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_title(APP_TITLE),
        ..Default::default()
    },
    Box::new(|_cc| Ok(Box::new(MyApp::new()))),
)?;
```

Contrôle CI : `python3 config/scripts/verify_gui_theme_apply_policy.py` — interdit `apply_system_visuals` hors `trading_ui_style` (launcher + viewports `apply_viewport_theme`).

Aucune dépendance `winit` supplémentaire dans l'app : elle est portée par `trading_ui_style` (feature `launcher`, activée par défaut).

## Installation (consommateur)

Dépendance Git dans `Cargo.toml` :

```toml
trading_ui_style = { git = "https://github.com/AESTRK/trading_ui_style.git", branch = "main" }
```

## Build et tests

```bash
cargo build
cargo test
```

## Dépôt

https://github.com/AESTRK/trading_ui_style

<!-- stack-health:start -->
## Alertes & cadence (config)

Index stack : `~/XcodeProjects/config_manager/docs/ERROR_LEVEL_BY_APP.md` · cadence : [GUI_REFRESH_POLICY.md](https://github.com/AESTRK/config_manager/blob/main/config/GUI_REFRESH_POLICY.md) · connectivité : [CONNECTIVITY_V2.md](https://github.com/AESTRK/config_manager/blob/main/docs/CONNECTIVITY_V2.md).

| | |
|---|---|
| **Boot CM** (`boot_alerts`, post-`APP_OPERATIONAL_READY`) | — |
| **Dérive CM** (`error_level.checks`) | — |
| **Refresh** (persist runtime / CM) | paliers suite (`ui_refresh_ms` / `poll_interval_ms` / `hub_tick_ms` = 0) |
| **Seuils connectivité** (bandeaux idle / EP) | Env boot `CONNECTIVITY_STREAM_IDLE_*` ← `suite.persist.connectivity` — [CONNECTIVITY_V2.md](https://github.com/AESTRK/config_manager/blob/main/docs/CONNECTIVITY_V2.md) (CM **Stack → Connectivité (seuils)**) |
<!-- stack-health:end -->

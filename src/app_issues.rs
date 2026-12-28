//! Modèle unifié erreurs / avertissements — journal TTL + bandeau egui + logs tracing.
//!
//! Pattern de référence : `orderbook` (`IssueJournal` + bandeau rouge / orange).

use crate::banner_dismiss::with_dismiss_registry;
use crate::issues::{catalog_event_for_banner, IssueJournal, IssueSeverity, StackIssueBoard};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const DEFAULT_ISSUE_TTL: Duration = Duration::from_secs(45);
pub const DEFAULT_MAX_ISSUE_RECORDS: usize = 16;
pub const DEFAULT_MAX_BANNER_ISSUES: usize = 6;
pub const DEFAULT_WARNING_BANNER_TITLE: &str = "AVERTISSEMENT";
/// Durée du message **RESOLU : alerte …** après disparition des erreurs (secondes).
pub const DEFAULT_RESOLVED_BANNER_SECS: f64 = 10.0;
/// Erreur affichée au moins ce délai avant un flash vert « RÉSOLU » (évite scintillement boot / retry).
pub const MIN_ERROR_VISIBLE_BEFORE_RESOLVED: Duration = Duration::from_millis(900);
pub const DEFAULT_RESOLVED_BANNER_DETAIL: &str = "Le problème signalé est corrigé.";

/// Journal opérationnel par application (`ORDERBOOK`, `MANUAL_ORDERS`, …).
pub struct AppIssueReporter {
    journal: IssueJournal,
    app_id: String,
}

impl AppIssueReporter {
    pub fn new(app_id: &str, ttl: Duration, max_records: usize) -> Self {
        Self {
            journal: IssueJournal::new(ttl, max_records),
            app_id: app_id.trim().to_ascii_uppercase(),
        }
    }

    pub fn with_defaults(app_id: &str) -> Self {
        Self::new(app_id, DEFAULT_ISSUE_TTL, DEFAULT_MAX_ISSUE_RECORDS)
    }

    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    pub fn journal(&self) -> &IssueJournal {
        &self.journal
    }

    pub fn journal_mut(&mut self) -> &mut IssueJournal {
        &mut self.journal
    }

    pub fn prune(&mut self) {
        self.journal.prune();
    }

    pub fn clear_if(&mut self, pred: impl Fn(&str) -> bool) {
        self.journal.clear_if(pred);
    }

    pub fn report(&mut self, severity: IssueSeverity, text: impl Into<String>) {
        Self::log_and_push(&mut self.journal, &self.app_id, severity, text, None);
    }

    pub fn report_keyed(
        &mut self,
        severity: IssueSeverity,
        text: impl Into<String>,
        dedupe_key: &str,
    ) {
        Self::log_and_push(
            &mut self.journal,
            &self.app_id,
            severity,
            text,
            Some(dedupe_key),
        );
    }

    fn log_and_push(
        journal: &mut IssueJournal,
        app_id: &str,
        severity: IssueSeverity,
        text: impl Into<String>,
        dedupe_key: Option<&str>,
    ) {
        let text = text.into();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(key) = dedupe_key.filter(|k| !k.trim().is_empty()) {
            journal.push_keyed(severity, trimmed.to_string(), Some(key));
        } else {
            journal.push(severity, trimmed.to_string());
        }
        match severity {
            IssueSeverity::Off => {}
            IssueSeverity::Critical => app_runtime::critical!("{app_id} | {trimmed}"),
            IssueSeverity::Error => tracing::error!("{app_id} | {trimmed}"),
            IssueSeverity::Warning => tracing::warn!("{app_id} | {trimmed}"),
        }
    }
}

pub fn issue_error_title(app_display_name: &str) -> String {
    format!("ERREUR {}", app_display_name.trim())
}

/// Ligne unique affichée quand une alerte disparaît (bandeau vert harmonisé).
pub fn resolved_alert_line(app_display_name: &str) -> String {
    format!(
        "RESOLU : alerte {}",
        app_display_name.trim()
    )
}

pub fn issue_resolved_title(app_display_name: &str) -> String {
    resolved_alert_line(app_display_name)
}

/// Message texte top après disparition des erreurs (flash puis auto-dismiss).
pub fn show_resolved_banner(
    ctx: &egui::Context,
    app_display_name: &str,
    title: &str,
    detail: &str,
) {
    let dismiss_key = if detail.trim().is_empty() {
        title.to_string()
    } else {
        format!("{title} · {detail}")
    };
    with_dismiss_registry(ctx, app_display_name, |reg| {
        if reg.is_dismissed_content("resolved", &dismiss_key) {
            return;
        }
        egui::TopBottomPanel::top(egui::Id::new("stack_issue_resolved_banner"))
            .resizable(false)
            .show_separator_line(false)
            .frame(crate::egui_theme::stack_top_panel_frame(ctx))
            .exact_height(crate::banner::issue_banner_strip_outer_height())
            .show(ctx, |ui| {
                crate::egui_theme::paint_top_stack_panel_bg(ui);
                crate::banner::prepare_issue_top_panel(ui);
                crate::banner::draw_resolved_banner_strip(
                    ui,
                    title,
                    detail,
                    Some((reg, app_display_name, dismiss_key.as_str())),
                );
                crate::egui_theme::fill_top_stack_remainder(ui);
            });
    });
}

#[cfg(test)]
fn format_board_issues(board: &StackIssueBoard) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for line in board
        .criticals()
        .iter()
        .chain(board.errors())
        .chain(board.warnings())
    {
        let t = line.trim();
        if !t.is_empty() {
            parts.push(t);
        }
    }
    parts.join(" · ")
}

#[derive(Debug)]
struct ResolvedFlash {
    text: String,
    until: Instant,
}

/// Mémorise chaque ligne de bandeau et affiche un vert « RESOLU » par ligne qui disparaît.
#[derive(Debug, Default)]
pub struct IssueBannerController {
    /// Clé stable (événement catalogue, sinon le texte) → premier affichage.
    active_since: HashMap<String, Instant>,
    last_text: HashMap<String, String>,
    resolved: Vec<ResolvedFlash>,
}

impl IssueBannerController {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        app_display_name: &str,
        board: &StackIssueBoard,
    ) {
        self.show_with_detail(ctx, app_display_name, board, DEFAULT_RESOLVED_BANNER_DETAIL);
    }

    pub fn show_with_detail(
        &mut self,
        ctx: &egui::Context,
        app_display_name: &str,
        board: &StackIssueBoard,
        resolved_detail: &str,
    ) {
        let _ = resolved_detail;
        self.on_board(board);
        let resolved = self.resolved_texts();
        if !board.is_empty() || !resolved.is_empty() {
            board.show_top_with_resolved(
                ctx,
                app_display_name,
                &issue_error_title(app_display_name),
                DEFAULT_WARNING_BANNER_TITLE,
                &resolved,
            );
        }
        if let Some(until) = self.resolved.iter().map(|r| r.until).min() {
            let rem = until.saturating_duration_since(Instant::now());
            if rem > Duration::ZERO {
                ctx.request_repaint_after(rem);
            }
        }
    }

    fn on_board(&mut self, board: &StackIssueBoard) {
        let now = Instant::now();
        let current = board_line_keys(board);
        for (key, text) in &current {
            self.active_since.entry(key.clone()).or_insert(now);
            self.last_text.insert(key.clone(), text.clone());
        }
        let gone: Vec<String> = self
            .active_since
            .keys()
            .filter(|key| !current.contains_key(key.as_str()))
            .cloned()
            .collect();
        for key in gone {
            let since = self.active_since.remove(&key);
            let text = self.last_text.remove(&key).unwrap_or(key);
            let long_enough = since.is_some_and(|t| t.elapsed() >= MIN_ERROR_VISIBLE_BEFORE_RESOLVED);
            let resolved_on = catalog_event_for_banner(&text)
                .map(app_runtime::boot_alert_resolved_enabled)
                .unwrap_or(true);
            if long_enough && resolved_on {
                self.resolved.push(ResolvedFlash {
                    text,
                    until: now + Duration::from_secs_f64(DEFAULT_RESOLVED_BANNER_SECS),
                });
            }
        }
        self.resolved.retain(|flash| {
            now < flash.until && !current.values().any(|text| text == &flash.text)
        });
    }

    fn resolved_texts(&self) -> Vec<String> {
        let now = Instant::now();
        self.resolved
            .iter()
            .filter(|flash| now < flash.until)
            .map(|flash| flash.text.clone())
            .collect()
    }

    #[cfg(test)]
    fn showing_resolved(&self) -> bool {
        self.resolved.iter().any(|flash| Instant::now() < flash.until)
    }
}

/// Même alerte tant que seule une durée change (543s, 12.5s, 3 min, 1h 2m, 40 ms).
fn banner_line_key(text: &str) -> String {
    if let Some(event) = catalog_event_for_banner(text) {
        return event.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            let end = end_of_number(&chars, i);
            let rest: String = chars[end..].iter().collect();
            let decimal = chars[start..end].iter().any(|c| *c == '.' || *c == ',');
            if is_duration_suffix(&rest) || is_percent_suffix(&rest) || decimal {
                out.push('#');
                i = end;
            } else {
                for c in &chars[start..end] {
                    out.push(*c);
                }
                i = end;
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn end_of_number(chars: &[char], start: usize) -> usize {
    let mut i = start;
    while i < chars.len() && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i < chars.len() && (chars[i] == '.' || chars[i] == ',') {
        let mut j = i + 1;
        if j < chars.len() && chars[j].is_ascii_digit() {
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            return j;
        }
    }
    i
}

fn is_percent_suffix(rest: &str) -> bool {
    rest.trim_start().starts_with('%')
}

fn is_duration_suffix(rest: &str) -> bool {
    let rest = rest.trim_start();
    if rest.is_empty() {
        return false;
    }
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("ms")
        || lower.starts_with("sec")
        || lower.starts_with("min")
        || lower.starts_with("heure")
    {
        return true;
    }
    let bytes = rest.as_bytes();
    let unit = bytes[0].to_ascii_lowercase();
    if matches!(unit, b's' | b'm' | b'h' | b'j') {
        return bytes.get(1).is_none_or(|c| !c.is_ascii_alphabetic());
    }
    false
}

fn board_line_keys(board: &StackIssueBoard) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in board
        .criticals()
        .iter()
        .chain(board.errors())
        .chain(board.warnings())
    {
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        out.insert(banner_line_key(text), text.to_string());
    }
    out
}

/// Bandeau top : critique blanc sur noir, erreur rouge, avertissement orange.
pub fn show_app_issues(ctx: &egui::Context, app_display_name: &str, board: &StackIssueBoard) {
    if board.is_empty() {
        return;
    }
    board.show_top(
        ctx,
        app_display_name,
        &issue_error_title(app_display_name),
        DEFAULT_WARNING_BANNER_TITLE,
    );
}

/// Fragments connectivité (plusieurs sources) → bandeau classifié.
pub fn connectivity_issue_board(
    fragments: impl IntoIterator<Item = impl Into<String>>,
) -> StackIssueBoard {
    let mut board = StackIssueBoard::new();
    for fragment in fragments {
        let text = fragment.into();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.contains('·') {
            board.extend_fragments(crate::issues::split_banner_fragments(trimmed));
        } else {
            board.push_fragment(trimmed);
        }
    }
    board
}

/// Seuil par défaut : alerte si PUB ZMQ absente ou trop vieille alors que des symboles sont actifs.
pub const DEFAULT_FEED_ZMQ_STALL_MS: i64 = 45_000;

/// Publishers marché : hub KO mais lignes live → warning orange, pas erreur rouge bloquante.
pub fn feed_publisher_issue_board(
    hub_ok: bool,
    hub_banner_text: &str,
    live_row_count: usize,
) -> StackIssueBoard {
    let text = hub_banner_text.trim();
    if hub_ok || text.is_empty() {
        return StackIssueBoard::new();
    }
    if live_row_count > 0 {
        let mut board = StackIssueBoard::new();
        board.push_warning(format!(
            "CONNECTIVITÉ HUB — {text} (données feed locales actives)"
        ));
        return board;
    }
    connectivity_issue_board([text.to_string()])
}

/// Hub OK mais feed local muet — distingue connectivité exchange vs publisher métier.
pub fn append_feed_local_freshness_warnings(
    board: &mut StackIssueBoard,
    hub_ok: bool,
    tracked_symbols: usize,
    live_rows: usize,
    zmq_publish_idle_ms: Option<i64>,
    stall_ms: i64,
) {
    if tracked_symbols == 0 || live_rows > 0 {
        return;
    }
    let stall_ms = stall_ms.max(5_000);
    let message = match zmq_publish_idle_ms {
        None if hub_ok => Some(format!(
            "FEED LOCAL — hub OK mais 0/{tracked_symbols} symboles live (aucune publication ZMQ encore)"
        )),
        None => None,
        Some(idle) if idle >= stall_ms => Some(format!(
            "FEED LOCAL — hub {} — dernière PUB ZMQ il y a {idle} ms ({tracked_symbols} symboles, 0 live)",
            if hub_ok { "OK" } else { "KO" }
        )),
        _ => None,
    };
    if let Some(msg) = message {
        board.push_warning(msg);
    }
}

/// Hub + freshness ZMQ pour publishers snapshot / microstructure.
pub fn feed_publisher_issue_board_with_freshness(
    hub_ok: bool,
    hub_banner_text: &str,
    tracked_symbols: usize,
    live_row_count: usize,
    zmq_publish_idle_ms: Option<i64>,
    stall_ms: i64,
) -> StackIssueBoard {
    let mut board = feed_publisher_issue_board(hub_ok, hub_banner_text, live_row_count);
    append_feed_local_freshness_warnings(
        &mut board,
        hub_ok,
        tracked_symbols,
        live_row_count,
        zmq_publish_idle_ms,
        stall_ms,
    );
    board
}

/// Connectivité hub + erreur opérationnelle locale (sync REST, persistance, …).
pub fn operational_issue_board(connectivity_text: &str, operational_error: &str) -> StackIssueBoard {
    let mut board = connectivity_issue_board([connectivity_text]);
    let err = operational_error.trim();
    if !err.is_empty() {
        board.push_error(err);
    }
    board
}

/// Alias — même libellé que [`resolved_alert_line`].
pub fn default_resolved_detail(app_display_name: &str) -> String {
    resolved_alert_line(app_display_name)
}

/// Bandeau rouge / orange / vert **RÉSOLU** — pattern standard toutes apps egui.
pub fn show_harmonized_issue_banner(
    controller: &mut IssueBannerController,
    ctx: &egui::Context,
    app_display_name: &str,
    board: &StackIssueBoard,
) {
    let detail = default_resolved_detail(app_display_name);
    controller.show_with_detail(ctx, app_display_name, board, &detail);
}

/// Connectivité hub (texte ` · `) + cycle vert résolu.
pub fn harmonized_connectivity_banner(
    controller: &mut IssueBannerController,
    ctx: &egui::Context,
    app_display_name: &str,
    combined_text: &str,
) {
    let board = StackIssueBoard::from_combined_text(combined_text);
    show_harmonized_issue_banner(controller, ctx, app_display_name, &board);
}

/// Fragments connectivité + entrées du journal TTL.
pub fn build_issue_board(
    connectivity_text: &str,
    journal: &IssueJournal,
    max_banner_issues: usize,
) -> StackIssueBoard {
    StackIssueBoard::from_journal_and_text(connectivity_text, journal, max_banner_issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_error_title_formats_app_name() {
        assert_eq!(issue_error_title("MANUAL ORDERS"), "ERREUR MANUAL ORDERS");
    }

    #[test]
    fn build_issue_board_merges_journal() {
        let mut reporter = AppIssueReporter::with_defaults("TEST");
        reporter.report(IssueSeverity::Warning, "ORDER_BLOCKED | reason=x");
        let board = build_issue_board("", reporter.journal(), 4);
        assert_eq!(board.warnings().len(), 1);
    }

    #[test]
    fn issue_resolved_title_formats_app_name() {
        assert_eq!(
            issue_resolved_title("FEES"),
            "RESOLU : alerte FEES"
        );
    }

    #[test]
    fn issue_banner_controller_enters_resolved_after_errors_clear() {
        let mut ctrl = IssueBannerController::default();
        let mut board = StackIssueBoard::new();
        board.push_error("Binance indisponible");
        ctrl.on_board(&board);
        if let Some(since) = ctrl.active_since.get_mut("Binance indisponible") {
            *since = Instant::now() - MIN_ERROR_VISIBLE_BEFORE_RESOLVED - Duration::from_millis(1);
        }
        assert!(!ctrl.showing_resolved());

        board = StackIssueBoard::new();
        ctrl.on_board(&board);
        assert!(ctrl.showing_resolved());
        assert_eq!(ctrl.resolved_texts(), vec!["Binance indisponible".to_string()]);

        board.push_error("retour en erreur");
        ctrl.on_board(&board);
        assert!(ctrl.showing_resolved());
        assert_eq!(ctrl.resolved_texts(), vec!["Binance indisponible".to_string()]);
    }

    #[test]
    fn ticking_age_keeps_the_same_alert_open() {
        let mut ctrl = IssueBannerController::default();
        let mut board = StackIssueBoard::new();
        board.push_warning("open_orders.notional.v1 stale (534s > 30s)");
        ctrl.on_board(&board);
        for since in ctrl.active_since.values_mut() {
            *since = Instant::now() - MIN_ERROR_VISIBLE_BEFORE_RESOLVED - Duration::from_millis(1);
        }
        board = StackIssueBoard::new();
        board.push_warning("open_orders.notional.v1 stale (543s > 30s)");
        ctrl.on_board(&board);
        assert!(!ctrl.showing_resolved());
        assert_eq!(ctrl.active_since.len(), 1);

        board = StackIssueBoard::new();
        ctrl.on_board(&board);
        assert!(ctrl.showing_resolved());
        assert_eq!(ctrl.resolved_texts().len(), 1);
    }

    #[test]
    fn decimal_and_compound_ages_share_one_alert() {
        assert_eq!(
            banner_line_key("market_zmq_stale idle=12.5s"),
            banner_line_key("market_zmq_stale idle=9.8s")
        );
        assert_eq!(
            banner_line_key("cooldown actif 1.2s < 3.0s"),
            banner_line_key("cooldown actif 8.4s < 3.0s")
        );
        assert_eq!(
            banner_line_key("il y a 12 s"),
            banner_line_key("il y a 40 s")
        );
        assert_eq!(
            banner_line_key("dernière trame il y a 800 ms"),
            banner_line_key("dernière trame il y a 12000 ms")
        );
        assert_eq!(
            banner_line_key("attente 1h 2m 3s"),
            banner_line_key("attente 4h 10m 59s")
        );
        assert_ne!(
            banner_line_key("5 symboles live"),
            banner_line_key("6 symboles live")
        );
        assert_eq!(
            banner_line_key(
                "Book Live/Recon (total) — écart > 2.0% — Non réalisé 2.2% (Live 16.83 · Recon 17.2)"
            ),
            banner_line_key(
                "Book Live/Recon (total) — écart > 2.0% — Non réalisé 3.5% (Live 16.83 · Recon 17.42)"
            )
        );
    }

    #[test]
    fn resolved_flash_is_per_line_while_another_alert_stays() {
        let mut ctrl = IssueBannerController::default();
        let mut board = StackIssueBoard::new();
        board.push_error("Binance indisponible");
        board.push_warning("carnets en retard");
        ctrl.on_board(&board);
        for since in ctrl.active_since.values_mut() {
            *since = Instant::now() - MIN_ERROR_VISIBLE_BEFORE_RESOLVED - Duration::from_millis(1);
        }

        board = StackIssueBoard::new();
        board.push_warning("carnets en retard");
        ctrl.on_board(&board);
        assert!(ctrl.showing_resolved());
        assert_eq!(ctrl.resolved_texts(), vec!["Binance indisponible".to_string()]);
        assert!(!board.is_empty());
    }

    #[test]
    fn issue_banner_skips_resolved_flash_after_brief_error() {
        let mut ctrl = IssueBannerController::default();
        let mut board = StackIssueBoard::new();
        board.push_error("hub KO");
        ctrl.on_board(&board);
        board = StackIssueBoard::new();
        ctrl.on_board(&board);
        assert!(!ctrl.showing_resolved());
    }

    #[test]
    fn format_board_issues_includes_warnings() {
        let mut board = StackIssueBoard::new();
        board.push_error("ERREUR A");
        board.push_warning("AVERTISSEMENT B");
        assert_eq!(
            format_board_issues(&board),
            "ERREUR A · AVERTISSEMENT B"
        );
    }

}

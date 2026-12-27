//! Classification erreur / avertissement et journal TTL — partagé entre apps egui.

use crate::banner_dismiss::with_dismiss_registry;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Panneau top egui (id fixe ou viewport secondaire).
pub fn show_issue_panel(
    ctx: &egui::Context,
    panel_id: egui::Id,
    app_id: &str,
    critical_title: &str,
    criticals: &[String],
    error_title: &str,
    errors: &[String],
    warning_title: &str,
    warnings: &[String],
    resolved: &[String],
) {
    if criticals.is_empty() && errors.is_empty() && warnings.is_empty() && resolved.is_empty() {
        return;
    }
    with_dismiss_registry(ctx, app_id, |reg| {
        let critical_detail = criticals.join(" · ");
        let error_detail = errors.join(" · ");
        let warning_detail = warnings.join(" · ");
        let show_critical =
            !criticals.is_empty() && !reg.is_dismissed_content("critical", &critical_detail);
        let show_errors = !errors.is_empty() && !reg.is_dismissed_content("error", &error_detail);
        let show_warnings =
            !warnings.is_empty() && !reg.is_dismissed_content("warning", &warning_detail);
        let visible_resolved = resolved
            .iter()
            .filter(|line| !reg.is_dismissed_content("resolved", line))
            .count();
        if !show_critical && !show_errors && !show_warnings && visible_resolved == 0 {
            return;
        }
        let mut strips = 0u8;
        if show_critical {
            strips += 1;
        }
        if show_errors {
            strips += 1;
        }
        if show_warnings {
            strips += 1;
        }
        strips = strips.saturating_add(visible_resolved.min(255) as u8);
        let panel_h = crate::banner::issue_panel_exact_height(strips);
        egui::TopBottomPanel::top(panel_id)
            .resizable(false)
            .show_separator_line(false)
            .frame(crate::egui_theme::stack_top_panel_frame(ctx))
            .exact_height(panel_h)
            .show(ctx, |ui| {
            crate::egui_theme::paint_top_stack_panel_bg(ui);
            crate::banner::prepare_issue_top_panel(ui);
            crate::banner::draw_stacked_issue_banners(
                ui,
                ctx,
                app_id,
                critical_title,
                criticals,
                error_title,
                errors,
                warning_title,
                warnings,
                resolved,
                reg,
            );
            crate::egui_theme::fill_top_stack_remainder(ui);
        });
        if crate::banner::issue_strip_blink_enabled() {
            crate::banner::request_repaint_for_issue_blink(ctx);
        }
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSeverity {
    /// Bandeau blanc sur fond noir (clair et sombre).
    Critical,
    Error,
    Warning,
    /// Catalogue Alertes & seuils à `off` — pas de bandeau.
    Off,
}

#[derive(Debug, Clone)]
struct IssueRecord {
    at: Instant,
    severity: IssueSeverity,
    text: String,
    dedupe_key: String,
}

/// Journal circulaire de messages opérationnels (erreurs / avertissements).
#[derive(Debug, Default)]
pub struct IssueJournal {
    records: VecDeque<IssueRecord>,
    ttl: Duration,
    max_records: usize,
    dedupe_window: Duration,
}

impl IssueJournal {
    pub fn new(ttl: Duration, max_records: usize) -> Self {
        Self {
            records: VecDeque::new(),
            ttl,
            max_records,
            dedupe_window: Duration::from_secs(20),
        }
    }

    pub fn push(&mut self, severity: IssueSeverity, text: String) {
        self.push_keyed(severity, text, None);
    }

    /// `dedupe_key` regroupe les variantes (ex. age_sec changeant) en une seule entrée.
    pub fn push_keyed(&mut self, severity: IssueSeverity, text: String, dedupe_key: Option<&str>) {
        let text = text.trim();
        if text.is_empty() || severity == IssueSeverity::Off {
            return;
        }
        let key = dedupe_key.unwrap_or(text).trim();
        if key.is_empty() {
            return;
        }
        let now = Instant::now();
        if let Some(existing) = self.records.iter_mut().find(|r| {
            r.dedupe_key == key && now.duration_since(r.at) < self.dedupe_window
        }) {
            existing.text = text.to_string();
            existing.at = now;
            match severity {
                IssueSeverity::Critical => existing.severity = IssueSeverity::Critical,
                IssueSeverity::Error if existing.severity != IssueSeverity::Critical => {
                    existing.severity = IssueSeverity::Error;
                }
                _ => {}
            }
            return;
        }
        self.records.push_back(IssueRecord {
            at: now,
            severity,
            text: text.to_string(),
            dedupe_key: key.to_string(),
        });
        while self.records.len() > self.max_records {
            self.records.pop_front();
        }
    }

    pub fn clear_if(&mut self, pred: impl Fn(&str) -> bool) {
        self.records.retain(|r| !pred(&r.text));
    }

    pub fn prune(&mut self) {
        let now = Instant::now();
        self.records
            .retain(|r| now.duration_since(r.at) <= self.ttl);
    }

    pub fn active_records(&self) -> impl Iterator<Item = (IssueSeverity, &str)> {
        self.records.iter().filter_map(|r| {
            if r.at.elapsed() <= self.ttl {
                Some((r.severity, r.text.as_str()))
            } else {
                None
            }
        })
    }
}

/// Bandeau empilé erreur / avertissement (sans journal TTL).
#[derive(Debug, Default)]
pub struct StackIssueBoard {
    criticals: Vec<String>,
    errors: Vec<String>,
    warnings: Vec<String>,
}

impl StackIssueBoard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_fragments(fragments: impl IntoIterator<Item = String>) -> Self {
        let mut board = Self::new();
        board.extend_fragments(fragments);
        board
    }

    pub fn from_combined_text(text: &str) -> Self {
        let mut board = Self::new();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return board;
        }
        if trimmed.contains('·') {
            board.extend_fragments(split_banner_fragments(trimmed));
        } else {
            board.push_fragment(trimmed);
        }
        board
    }

    pub fn extend_fragments(&mut self, fragments: impl IntoIterator<Item = String>) {
        for fragment in fragments {
            self.push_fragment(fragment);
        }
    }

    pub fn push_fragment(&mut self, text: impl Into<String>) {
        append_classified_fragment(
            &mut self.criticals,
            &mut self.errors,
            &mut self.warnings,
            text.into(),
        );
    }

    pub fn push_error(&mut self, text: impl Into<String>) {
        deliver_banner_line(
            &mut self.criticals,
            &mut self.errors,
            &mut self.warnings,
            text.into(),
            IssueSeverity::Error,
        );
    }

    pub fn push_critical(&mut self, text: impl Into<String>) {
        deliver_banner_line(
            &mut self.criticals,
            &mut self.errors,
            &mut self.warnings,
            text.into(),
            IssueSeverity::Critical,
        );
    }

    pub fn push_warning(&mut self, text: impl Into<String>) {
        deliver_banner_line(
            &mut self.criticals,
            &mut self.errors,
            &mut self.warnings,
            text.into(),
            IssueSeverity::Warning,
        );
    }

    pub fn push_optional(&mut self, text: Option<String>) {
        if let Some(text) = text {
            self.push_fragment(text);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.criticals.is_empty() && self.errors.is_empty() && self.warnings.is_empty()
    }

    pub fn has_errors(&self) -> bool {
        !self.criticals.is_empty() || !self.errors.is_empty()
    }

    pub fn criticals(&self) -> &[String] {
        &self.criticals
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn from_journal_and_text(
        combined_text: &str,
        journal: &IssueJournal,
        max_per_severity: usize,
    ) -> Self {
        let mut board = Self::from_combined_text(combined_text);
        append_journal_to_board(journal, &mut board, max_per_severity);
        board
    }

    pub fn merge_journal(&mut self, journal: &IssueJournal, max_per_severity: usize) {
        append_journal_to_board(journal, self, max_per_severity);
    }

    /// Fusionne un autre bandeau (ex. connectivité hub) sans second panneau top egui.
    pub fn merge_board(&mut self, other: &StackIssueBoard) {
        for line in other.criticals() {
            self.push_fragment(line.clone());
        }
        for line in other.errors() {
            self.push_error(line.clone());
        }
        for line in other.warnings() {
            self.push_warning(line.clone());
        }
    }

    pub fn show_top(&self, ctx: &egui::Context, app_id: &str, error_title: &str, warning_title: &str) {
        self.show_top_with_resolved(ctx, app_id, error_title, warning_title, &[]);
    }

    pub fn show_top_with_resolved(
        &self,
        ctx: &egui::Context,
        app_id: &str,
        error_title: &str,
        warning_title: &str,
        resolved: &[String],
    ) {
        self.show_in_panel_with_resolved(
            ctx,
            egui::Id::new("stack_issue_banner"),
            app_id,
            error_title,
            warning_title,
            resolved,
        );
    }

    /// Bandeau issues pour fenêtres egui secondaires (viewport dupliqué, etc.).
    pub fn show_in_panel(
        &self,
        ctx: &egui::Context,
        panel_id: impl Into<egui::Id>,
        app_id: &str,
        error_title: &str,
        warning_title: &str,
    ) {
        self.show_in_panel_with_resolved(ctx, panel_id, app_id, error_title, warning_title, &[]);
    }

    pub fn show_in_panel_with_resolved(
        &self,
        ctx: &egui::Context,
        panel_id: impl Into<egui::Id>,
        app_id: &str,
        error_title: &str,
        warning_title: &str,
        resolved: &[String],
    ) {
        if self.is_empty() && resolved.is_empty() {
            return;
        }
        let criticals = self.criticals.clone();
        let mut errors = self.errors.clone();
        let mut warnings = self.warnings.clone();
        compact_issue_lists_for_display(&mut errors, &mut warnings);
        let critical_title = format!("CRITIQUE {app_id}");
        show_issue_panel(
            ctx,
            panel_id.into(),
            app_id,
            &critical_title,
            &criticals,
            error_title,
            &errors,
            warning_title,
            &warnings,
            resolved,
        );
    }
}

/// Retire les avertissements déjà couverts par une erreur et fusionne les fragments hub.
pub fn compact_issue_lists_for_display(errors: &mut Vec<String>, warnings: &mut Vec<String>) {
    if warnings.is_empty() && errors.len() <= 1 {
        return;
    }
    warnings.retain(|w| {
        let w = w.trim();
        if w.is_empty() {
            return false;
        }
        !errors
            .iter()
            .any(|e| issue_text_redundant_with(w, e.as_str()))
    });
    merge_connectivity_hub_fragments(errors, warnings);
}

fn issue_text_redundant_with(warning: &str, error: &str) -> bool {
    let w = warning.trim();
    let e = error.trim();
    if w.is_empty() || e.is_empty() {
        return false;
    }
    if e.contains(w) || w.contains(e) {
        return true;
    }
    let wu = w.to_uppercase();
    let eu = e.to_uppercase();
    if wu.contains("NO CREDENTIALS") && eu.contains("NO CREDENTIALS") {
        return true;
    }
    if wu.contains("CONNECTIVIT") && eu.contains("CONNECTIVIT") {
        return true;
    }
    false
}

fn is_connectivity_hub_fragment(text: &str) -> bool {
    let u = text.to_uppercase();
    u.contains("CONNECTIVIT")
        || u.contains("CONNECTIVITY HUB")
        || u.contains("BUDGET RÉSEAU")
        || u.contains("BUDGET RESEAU")
        || u.contains("NO CREDENTIALS")
        || u.contains("CREDENTIALS FOR PROBE")
}

fn is_venue_budget_fragment(text: &str) -> bool {
    let u = text.to_uppercase();
    u.contains("BUDGET RÉSEAU BINANCE")
        || u.contains("BUDGET RÉSEAU COINBASE")
        || u.contains("BUDGET RÉSEAU OKX")
        || u.contains("BUDGET RÉSEAU KRAKEN")
        || u.contains("BUDGET RESEAU BINANCE")
        || u.contains("BUDGET RESEAU COINBASE")
        || u.contains("BUDGET RESEAU OKX")
        || u.contains("BUDGET RESEAU KRAKEN")
}

fn merge_connectivity_hub_fragments(errors: &mut Vec<String>, warnings: &mut Vec<String>) {
    let total = errors.len() + warnings.len();
    if total < 2 {
        return;
    }
    let budget_count = errors
        .iter()
        .chain(warnings.iter())
        .filter(|s| is_venue_budget_fragment(s))
        .count();
    if budget_count > 1 {
        return;
    }
    let all_hub = errors.iter().all(|s| is_connectivity_hub_fragment(s))
        && warnings.iter().all(|s| is_connectivity_hub_fragment(s));
    if !all_hub {
        return;
    }
    let merged = errors
        .iter()
        .chain(warnings.iter())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    errors.clear();
    warnings.clear();
    if !merged.is_empty() {
        push_unique_line(errors, merged);
    }
}

/// Phrases de bandeau déjà cataloguées dans Alertes & seuils.
/// Le niveau (`off` / `warning` / `error` / `critical`) prime sur les mots-clés.
pub(crate) fn catalog_event_for_banner(text: &str) -> Option<&'static str> {
    let u = text.to_uppercase();
    const RULES: &[(&str, &str)] = &[
        ("RISK.PAIR_SUM_VS_TOTAL", "risk.pair_sum_vs_total"),
        ("CONNECTIVITY_HUB_UNAVAILABLE", "CONNECTIVITY_HUB_UNAVAILABLE"),
        ("CONNECTIVITY HUB OFF", "CONNECTIVITY_HUB_UNAVAILABLE"),
        ("CONNECTIVITY HUB EXPIR", "CONNECTIVITY_HUB_UNAVAILABLE"),
        ("CONNECTIVITY_SIGNED_DISCONNECTED", "CONNECTIVITY_SIGNED_DISCONNECTED"),
        ("CONNECTIVITY_DEGRADED", "CONNECTIVITY_DEGRADED"),
        ("CONNECTIVITÉ DÉGRADÉE", "CONNECTIVITY_DEGRADED"),
        ("CONNECTIVITE DEGRADEE", "CONNECTIVITY_DEGRADED"),
        ("CURRENCY_HUB_SCOPE_UNAVAILABLE", "CURRENCY_HUB_SCOPE_UNAVAILABLE"),
        ("STATICS CURRENCY OFF", "CURRENCY_HUB_SCOPE_UNAVAILABLE"),
        ("STATICS_CURRENCY OFF", "CURRENCY_HUB_SCOPE_UNAVAILABLE"),
        ("FX_STABLECOINS_UNAVAILABLE", "FX_STABLECOINS_UNAVAILABLE"),
        ("FX_SNAPSHOT_EMPTY", "FX_SNAPSHOT_EMPTY"),
        ("STATICS_UNAVAILABLE", "STATICS_UNAVAILABLE"),
        ("STATICS ARRÊTÉ", "STATICS_UNAVAILABLE"),
        ("STATICS ARRETE", "STATICS_UNAVAILABLE"),
        ("KLINES_CACHE_UNAVAILABLE", "KLINES_CACHE_UNAVAILABLE"),
        ("KLINES_CACHE OFF", "KLINES_CACHE_UNAVAILABLE"),
        ("NEWS_UNAVAILABLE", "NEWS_UNAVAILABLE"),
        ("NEWS ARRÊTÉ", "NEWS_UNAVAILABLE"),
        ("NEWS ARRETE", "NEWS_UNAVAILABLE"),
        ("NEWS OFF", "NEWS_UNAVAILABLE"),
        ("PORTFOLIO_BALANCE_FEED_DOWN", "PORTFOLIO_BALANCE_FEED_DOWN"),
        ("BALANCE OFF", "PORTFOLIO_BALANCE_FEED_DOWN"),
        ("PORTFOLIO_OPEN_LEDGER_DEGRADED", "PORTFOLIO_OPEN_LEDGER_DEGRADED"),
        ("PORTFOLIO_BALANCES_EMPTY", "PORTFOLIO_BALANCES_EMPTY"),
        (
            "PORTFOLIO_PRICING_TRADING_CONTROL_UNAVAILABLE",
            "PORTFOLIO_PRICING_TRADING_CONTROL_UNAVAILABLE",
        ),
        ("TRADING_CONTROL_ENSURE_FAILED", "TRADING_CONTROL_ENSURE_FAILED"),
        ("TRADING_CONTROL_SCOPE_UNAVAILABLE", "TRADING_CONTROL_SCOPE_UNAVAILABLE"),
        ("TRADING CONTROL OFF", "TRADING_CONTROL_SCOPE_UNAVAILABLE"),
        ("TRADING CONTROL EXPIR", "TRADING_CONTROL_SCOPE_UNAVAILABLE"),
        ("ORDERS_FILLS_FEED_DOWN", "ORDERS_FILLS_FEED_DOWN"),
        ("FILL_CHAIN_ZMQ_STALE", "FILL_CHAIN_ZMQ_STALE"),
        ("FILLS.V1", "ORDERS_FILLS_FEED_DOWN"),
        ("ORDERS_OPEN_NOTIONAL_FEED_DOWN", "ORDERS_OPEN_NOTIONAL_FEED_DOWN"),
        ("NOTIONNEL ORDRES OUVERTS", "ORDERS_OPEN_NOTIONAL_FEED_DOWN"),
        ("MARKET_SNAPSHOT_FEED_DOWN", "MARKET_SNAPSHOT_FEED_DOWN"),
        ("CROSS_CHOP", "CROSS_CHOP"),
        ("MARKET_SNAPSHOT_PUBLISHER OFF", "MARKET_SNAPSHOT_FEED_DOWN"),
        ("BOOK_BATCH_INCOMPLETE", "BOOK_BATCH_INCOMPLETE"),
        ("IMAGE BOOK INCOMPLÈTE", "BOOK_BATCH_INCOMPLETE"),
        ("IMAGE BOOK INCOMPLETE", "BOOK_BATCH_INCOMPLETE"),
        ("RISK_SNAPSHOT_UNAVAILABLE", "RISK_SNAPSHOT_UNAVAILABLE"),
        ("FLUX RISK PÉRIMÉ", "RISK_SNAPSHOT_UNAVAILABLE"),
        ("FLUX RISK PERIME", "RISK_SNAPSHOT_UNAVAILABLE"),
        ("RISK OFF", "RISK_SNAPSHOT_UNAVAILABLE"),
        ("GATEWAY_UNAVAILABLE", "GATEWAY_UNAVAILABLE"),
        ("ORDERBOOK_HARD_STALE", "ORDERBOOK_HARD_STALE"),
        ("ORDERBOOK_WS_ERROR", "ORDERBOOK_WS_ERROR"),
        ("ORDERBOOK_FEED_CRITICAL", "ORDERBOOK_FEED_CRITICAL"),
        ("ROUTER_FORWARD_FAILED", "ROUTER_FORWARD_FAILED"),
        ("ROUTER_DROP_NO_ROUTE", "ROUTER_DROP_NO_ROUTE"),
        ("ORDER_PUBLISH_FAILED", "ORDER_PUBLISH_FAILED"),
        ("INTENT_PUBLISH_FAILED", "INTENT_PUBLISH_FAILED"),
        ("AGGREGATOR_PUBLISH_FAILED", "AGGREGATOR_PUBLISH_FAILED"),
        ("ENGINE_THREAD_DEAD", "ENGINE_THREAD_DEAD"),
        ("PRIVATE_ORDER_EVENT_PUBLISH_FAIL", "PRIVATE_ORDER_EVENT_PUBLISH_FAIL"),
        ("ORCHESTRATION_REFRESH_APPLY_FAIL", "ORCHESTRATION_REFRESH_APPLY_FAIL"),
        ("CONFIG_PERSIST_APPLY_FAIL", "CONFIG_PERSIST_APPLY_FAIL"),
        ("RISK_DB_PERSIST_FAIL", "RISK_DB_PERSIST_FAIL"),
    ];
    RULES
        .iter()
        .find(|(needle, _)| u.contains(needle))
        .map(|(_, event)| *event)
}

fn severity_from_alert_level(level: app_runtime::AlertLevel) -> IssueSeverity {
    match level {
        app_runtime::AlertLevel::Off => IssueSeverity::Off,
        app_runtime::AlertLevel::Warning => IssueSeverity::Warning,
        app_runtime::AlertLevel::Error => IssueSeverity::Error,
        app_runtime::AlertLevel::Critical => IssueSeverity::Critical,
    }
}

fn catalog_banner_severity(text: &str) -> Option<IssueSeverity> {
    let event = catalog_event_for_banner(text)?;
    Some(severity_from_alert_level(app_runtime::boot_alert_level(event)))
}

fn deliver_banner_line(
    criticals: &mut Vec<String>,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
    text: String,
    fallback: IssueSeverity,
) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    match catalog_banner_severity(text).unwrap_or(fallback) {
        IssueSeverity::Off => {}
        IssueSeverity::Critical => push_unique_line(criticals, text.to_string()),
        IssueSeverity::Error => push_unique_line(errors, text.to_string()),
        IssueSeverity::Warning => push_unique_line(warnings, text.to_string()),
    }
}

pub fn classify_issue_severity(text: &str) -> IssueSeverity {
    if let Some(severity) = catalog_banner_severity(text) {
        return severity;
    }
    let u = text.to_uppercase();
    const WARN_ONLY: &[&str] = &[
        "WS_TRADING_OFF",
    ];
    if WARN_ONLY.iter().any(|k| u.contains(k)) {
        return IssueSeverity::Warning;
    }
    const ERROR_MARKERS: &[&str] = &[
        "CRITIQUE",
        "CRITICAL",
        "FAILED",
        "FAIL",
        "ERROR",
        "UNAVAILABLE",
        "BLOQU",
        "INDISPONIBLE",
        "429",
        "RATE LIMIT",
        "HARD_STALE",
        "ORDERBOOK_CROSSED",
        "ORDER_FAILED",
        "WS_UNAVAILABLE",
        "WS_TRADING",
        "ADD_ORDER",
        "REST_ERROR",
        "WS_ERROR",
        "WS_CONNECT_FAILED",
        "SUBSCRIBE_FAILED",
        "TOKIO_RUNTIME",
        "STATICS ARRÊTÉ",
        "STATICS CURRENCY OFF",
        "FX_STABLECOINS_UNAVAILABLE",
        "FX_SNAPSHOT_EMPTY",
        "INSTRUMENT_MAP",
        "CONNECTIVITY",
        "BUDGET RÉSEAU",
        "HTTP 429",
        "IGNORÉ",
        "IGNORED",
        "DOWN",
        "OFFLINE",
        " OFF —",
        " OFF (",
        "MANQUANT",
        "ZMQ REQUIS",
    ];
    if ERROR_MARKERS.iter().any(|k| u.contains(k)) {
        IssueSeverity::Error
    } else {
        IssueSeverity::Warning
    }
}

pub fn push_unique_line(lines: &mut Vec<String>, text: String) {
    let text = text.trim();
    if text.is_empty() || lines.iter().any(|l| l == text) {
        return;
    }
    lines.push(text.to_string());
}

pub fn append_classified_fragment(
    criticals: &mut Vec<String>,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
    text: String,
) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    deliver_banner_line(
        criticals,
        errors,
        warnings,
        text.to_string(),
        classify_issue_severity(text),
    );
}

pub fn split_banner_fragments(combined: &str) -> Vec<String> {
    combined
        .split('·')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn append_journal_to_board(
    journal: &IssueJournal,
    board: &mut StackIssueBoard,
    max_per_severity: usize,
) {
    for (severity, text) in journal.active_records() {
        match severity {
            IssueSeverity::Critical if board.criticals().len() < max_per_severity => {
                board.push_fragment(text.to_string());
            }
            IssueSeverity::Error if board.errors().len() < max_per_severity => {
                board.push_error(text.to_string());
            }
            IssueSeverity::Warning if board.warnings().len() < max_per_severity => {
                board.push_warning(text.to_string());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_transient_ws_wait_as_warning() {
        assert_eq!(
            classify_issue_severity("WS sans données — kraken ADA/EUR (attente carnet)"),
            IssueSeverity::Warning
        );
    }

    #[test]
    fn classify_connect_failed_as_error() {
        assert_eq!(
            classify_issue_severity("WS_CONNECT_FAILED symbol=ADA/EUR err=429"),
            IssueSeverity::Error
        );
    }

    #[test]
    fn journal_dedupes_and_upgrades_severity() {
        let mut j = IssueJournal::new(Duration::from_secs(60), 8);
        j.push(IssueSeverity::Warning, "foo".into());
        j.push(IssueSeverity::Error, "foo".into());
        assert_eq!(j.records.len(), 1);
        assert_eq!(
            j.active_records().next().unwrap().0,
            IssueSeverity::Error
        );
    }

    #[test]
    fn classify_statics_arrete_follows_catalog() {
        let expected = match app_runtime::boot_alert_level("STATICS_UNAVAILABLE") {
            app_runtime::AlertLevel::Off => IssueSeverity::Off,
            app_runtime::AlertLevel::Warning => IssueSeverity::Warning,
            app_runtime::AlertLevel::Error => IssueSeverity::Error,
            app_runtime::AlertLevel::Critical => IssueSeverity::Critical,
        };
        assert_eq!(
            classify_issue_severity("STATICS ARRÊTÉ — publication expirée"),
            expected
        );
        assert_eq!(
            classify_issue_severity("WS_CONNECT_FAILED symbol=ADA/EUR err=429"),
            IssueSeverity::Error
        );
    }

    #[test]
    fn classify_order_blocked_as_warning() {
        assert_eq!(
            classify_issue_severity(
                "ORDER_BLOCKED | stage=preflight | venue=kraken | symbol=ETHEUR | reason=min"
            ),
            IssueSeverity::Warning
        );
    }

    #[test]
    fn classify_order_failed_as_error() {
        assert_eq!(
            classify_issue_severity("ORDER_FAILED | venue=kraken | error=disconnected"),
            IssueSeverity::Error
        );
    }

    #[test]
    fn classify_service_off_banner_as_error() {
        assert_eq!(
            classify_issue_severity(
                "capital_flows OFF — pas de flux capitaux (ZMQ requis)"
            ),
            IssueSeverity::Error
        );
    }

    #[test]
    fn compact_merges_hub_connectivity_and_budget_into_one_error() {
        let mut errors = vec![
            "BUDGET RÉSEAU BINANCE — 2 requête(s) REST en échec sur 80 appels (fenêtre ~60 s) — audit toute la stack (pas seulement cette app)".to_string(),
        ];
        let mut warnings = vec![
            "CONNECTIVITÉ DÉGRADÉE — REST signé : no credentials".to_string(),
        ];
        compact_issue_lists_for_display(&mut errors, &mut warnings);
        assert!(warnings.is_empty());
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("BUDGET"));
        assert!(errors[0].contains("CONNECTIVIT"));
    }
}

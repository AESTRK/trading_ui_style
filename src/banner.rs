//! Bandeaux de statut empilés (réseau / alertes) — layout 2 lignes partagé entre apps egui.

use crate::banner_dismiss::{draw_banner_close_button, BannerDismissRegistry};
use crate::config_window::TOOLBAR_CONTROL_HEIGHT;
use crate::widgets::{draw_check_mark, draw_filled_dot, draw_pending_ring, draw_x_mark};
use crate::{Rgb, text_sizes};
use egui::{self, RichText, Sense, Vec2};
use std::time::Duration;

/// Icône de titre de bandeau — dessinée (pas de glyphe Unicode ■/✓).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerTitleMark {
    Error,
    Resolved,
    Warning,
    Neutral,
}

fn infer_banner_title_mark(banner: &FeedBanner, blink_alert: bool) -> BannerTitleMark {
    if banner.bg == crate::banner_resolved() {
        BannerTitleMark::Resolved
    } else if blink_alert {
        BannerTitleMark::Error
    } else {
        BannerTitleMark::Neutral
    }
}

fn draw_banner_title(ui: &mut egui::Ui, mark: BannerTitleMark, title: &str) {
    let icon = Vec2::splat(14.0);
    let (rect, _) = ui.allocate_exact_size(icon, Sense::hover());
    match mark {
        BannerTitleMark::Error => draw_x_mark(ui, rect, BANNER_TEXT),
        BannerTitleMark::Resolved => draw_check_mark(ui, rect, BANNER_TEXT),
        BannerTitleMark::Warning => draw_filled_dot(ui, rect, BANNER_TEXT),
        BannerTitleMark::Neutral => draw_pending_ring(ui, rect, BANNER_TEXT),
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(title)
            .color(BANNER_TEXT)
            .size(text_sizes().toolbar)
            .strong(),
    );
}

/// Titre + détail (tronqué) + actions — ligne pleine largeur, contenu centré verticalement.
fn draw_banner_title_detail_row(
    ui: &mut egui::Ui,
    title_mark: BannerTitleMark,
    title: &str,
    detail: &str,
    detail_hover_text: bool,
    trailing: impl FnOnce(&mut egui::Ui),
) {
    let row_h = ISSUE_BANNER_ROW_HEIGHT;
    allocate_banner_row(ui, row_h, |ui| {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        trailing(ui);
        let body_w = ui.available_width().max(0.0);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_max_width(body_w);
            ui.set_min_height(row_h);
            ui.set_max_height(row_h);
            draw_banner_title(ui, title_mark, title);
            ui.add_space(4.0);
            let detail_label = ui.add(
                egui::Label::new(
                    RichText::new(detail)
                        .color(BANNER_TEXT.gamma_multiply(0.92))
                        .size(text_sizes().status),
                )
                .truncate()
                .wrap_mode(egui::TextWrapMode::Truncate),
            );
            if detail_hover_text || detail.len() > 48 {
                detail_label.on_hover_text(detail);
            }
        });
    });
    });
}

/// Réserve une bande verticale fixe dans le bandeau (évite le chevauchement des lignes).
fn allocate_banner_row(ui: &mut egui::Ui, height: f32, content: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width().max(1.0);
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_height(height);
            ui.set_max_height(height);
            content(ui);
        },
    );
}

pub use crate::{
    banner_carnets_warn, banner_network_alert, banner_network_ok, banner_neutral, banner_resolved,
};

pub const BANNER_TEXT: egui::Color32 = egui::Color32::WHITE;

/// Hauteur ligne bandeau issue — alignée toolbar (`Config Manager`, …).
pub const ISSUE_BANNER_ROW_HEIGHT: f32 = TOOLBAR_CONTROL_HEIGHT;

/// Marge interne bandeaux issue (horizontal + léger padding vertical pour centrage visuel).
pub fn issue_strip_inner_margin() -> egui::Margin {
    egui::Margin::symmetric(10, 2)
}

/// Hauteur peinte d’une bande (contenu + padding).
pub fn issue_banner_strip_outer_height() -> f32 {
    ISSUE_BANNER_ROW_HEIGHT + issue_strip_inner_margin().sum().y
}

/// Hauteur panneau top issue (bandes + interligne + marge toolbar).
pub fn issue_panel_exact_height(visible_strip_count: u8) -> f32 {
    let n = visible_strip_count.max(1) as f32;
    n * issue_banner_strip_outer_height() + (n - 1.0).max(0.0) * 2.0
}

/// Hauteur panneau pour un seul `draw_feed_banner` avec métriques (2 lignes dans le bandeau bleu).
pub fn feed_status_panel_exact_height() -> f32 {
    let inner = egui::Margin::symmetric(10, 5).sum().y;
    inner + ISSUE_BANNER_ROW_HEIGHT + 4.0 + ISSUE_BANNER_ROW_HEIGHT
}

fn clamp_issue_strip_ui(ui: &mut egui::Ui) {
    ui.set_min_height(ISSUE_BANNER_ROW_HEIGHT);
    ui.set_max_height(ISSUE_BANNER_ROW_HEIGHT);
}

/// Bande colorée + contenu — `Frame` réserve la hauteur dans le layout parent.
fn draw_banner_frame(
    ui: &mut egui::Ui,
    fill: egui::Color32,
    inner_margin: egui::Margin,
    compact_single_row: bool,
    draw_body: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(fill)
        .inner_margin(inner_margin)
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            if compact_single_row {
                ui.spacing_mut().item_spacing.y = 0.0;
                clamp_issue_strip_ui(ui);
            } else {
                ui.spacing_mut().item_spacing.y = 4.0;
            }
            draw_body(ui);
        });
}

/// Prépare le panneau top issue (pas d’espace non peint entre widgets).
pub fn prepare_issue_top_panel(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
}

/// Période clignotement erreur / warning (alternance clair / assombri).
pub const BLINK_PERIOD_SEC: f64 = 0.55;

/// Bandeaux erreur / avertissement : alternance ~2 Hz (voir `GUI_ISSUE_STRIP_POLICY.md`).
pub const ISSUE_STRIP_BLINK: bool = true;

/// Désactiver sans recompile : `AL_UI_ISSUE_STRIP_BLINK=0`.
pub fn issue_strip_blink_enabled() -> bool {
    if let Ok(v) = std::env::var("AL_UI_ISSUE_STRIP_BLINK") {
        match v.trim().to_ascii_lowercase().as_str() {
            "0" | "false" | "off" | "no" => return false,
            "1" | "true" | "on" | "yes" => return true,
            _ => {}
        }
    }
    ISSUE_STRIP_BLINK
}

/// Appels `draw_feed_banner(..., blink_alert: …)` — respecte [`issue_strip_blink_enabled`].
pub fn feed_banner_blink_alert(would_blink: bool) -> bool {
    issue_strip_blink_enabled() && would_blink
}

/// Délai jusqu'à la prochaine transition de phase du clignotement.
pub fn duration_until_next_blink_at(time_sec: f64) -> Duration {
    let phase = time_sec / BLINK_PERIOD_SEC;
    let next_edge = (phase.floor() + 1.0) * BLINK_PERIOD_SEC;
    let dt = (next_edge - time_sec).clamp(0.01, BLINK_PERIOD_SEC);
    Duration::from_secs_f64(dt)
}

/// Planifie un repaint au prochain changement visuel du clignotement (~2 Hz, pas 30 Hz).
pub fn request_repaint_for_issue_blink(ctx: &egui::Context) {
    let t = ctx.input(|i| i.time);
    ctx.request_repaint_after(duration_until_next_blink_at(t));
}

pub fn rgb_color(rgb: Rgb) -> egui::Color32 {
    egui::Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

#[derive(Debug, Clone)]
pub struct WsDowntimeStats {
    pub disconnect_count: u64,
    pub cumulative_downtime_sec: f64,
    pub current_downtime_sec: f64,
    pub last_disconnect_ts: String,
}

#[derive(Debug, Clone)]
pub struct FeedBanner {
    pub bg: Rgb,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct BannerMetric {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct BannerButtonStyle {
    pub label: String,
    pub text_color: egui::Color32,
    pub fill: egui::Color32,
}

pub fn alert_bg(ctx: &egui::Context, base: Rgb) -> egui::Color32 {
    let base_c = rgb_color(base);
    if !issue_strip_blink_enabled() {
        return base_c;
    }
    let t = ctx.input(|i| i.time);
    if (t / BLINK_PERIOD_SEC) as i64 % 2 == 0 {
        base_c
    } else {
        base_c.gamma_multiply(0.38)
    }
}

pub fn warning_bg(ctx: &egui::Context, base: Rgb) -> egui::Color32 {
    let base_c = rgb_color(base);
    if !issue_strip_blink_enabled() {
        return base_c;
    }
    let t = ctx.input(|i| i.time);
    if (t / BLINK_PERIOD_SEC) as i64 % 2 == 0 {
        base_c
    } else {
        base_c.gamma_multiply(0.55)
    }
}

pub fn draw_ws_downtime_stats(ui: &mut egui::Ui, st: &WsDowntimeStats) {
    let text = BANNER_TEXT.gamma_multiply(0.92);
    let size = text_sizes().status;
    let last = if st.last_disconnect_ts.is_empty() {
        "—".to_string()
    } else {
        st.last_disconnect_ts.clone()
    };
    ui.label(
        RichText::new(format!("Dernière coupure: {last}"))
            .color(text)
            .size(size),
    );
    ui.label(
        RichText::new(format!(
            "Cumul coupures: {:.1}s",
            st.cumulative_downtime_sec
        ))
        .color(text)
        .size(size),
    );
    ui.label(
        RichText::new(format!(
            "Coupure en cours: {:.1}s",
            st.current_downtime_sec
        ))
        .color(text)
        .size(size),
    );
    ui.label(
        RichText::new(format!("Déconnexions: {}", st.disconnect_count))
            .color(text)
            .size(size),
    );
}

/// Bandeau principal sur 2 lignes. Retourne `true` si le bouton action a été cliqué.
pub fn draw_feed_banner(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    banner: &FeedBanner,
    metrics: &[BannerMetric],
    ws_stats: Option<&WsDowntimeStats>,
    action: Option<BannerButtonStyle>,
    blink_alert: bool,
    dismiss: Option<(&mut BannerDismissRegistry, &str, &str)>,
    title_mark: Option<BannerTitleMark>,
    detail_hover_text: bool,
) -> bool {
    let is_dismissed = dismiss
        .as_ref()
        .map(|(reg, _, kind)| reg.is_dismissed_content(kind, &banner.detail))
        .unwrap_or(false);
    if is_dismissed {
        return false;
    }
    let mut clicked = false;
    let blink_fill = feed_banner_blink_alert(blink_alert);
    let fill = if blink_fill {
        alert_bg(ctx, banner.bg)
    } else {
        rgb_color(banner.bg)
    };
    let compact_strip = metrics.is_empty() && ws_stats.is_none();
    let inner_margin = if compact_strip {
        issue_strip_inner_margin()
    } else {
        egui::Margin::symmetric(10, 5)
    };
    draw_banner_frame(ui, fill, inner_margin, compact_strip, |ui| {
        let mark = title_mark.unwrap_or_else(|| infer_banner_title_mark(banner, blink_fill));
        draw_banner_title_detail_row(
            ui,
            mark,
            &banner.title,
            &banner.detail,
            detail_hover_text,
            |ui| {
                if let Some((reg, app_id, kind)) = dismiss {
                    draw_banner_close_button(ui, reg, app_id, kind, &banner.detail, false);
                    ui.add_space(4.0);
                }
                if let Some(btn) = action {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(&btn.label)
                                    .color(btn.text_color)
                                    .size(text_sizes().toolbar),
                            )
                            .fill(btn.fill),
                        )
                        .clicked()
                    {
                        clicked = true;
                    }
                }
            },
        );
        if !metrics.is_empty() || ws_stats.is_some() {
            allocate_banner_row(ui, ISSUE_BANNER_ROW_HEIGHT, |ui| {
                ui.horizontal(|ui| {
                    for m in metrics {
                        ui.label(
                            RichText::new(format!("{} {}", m.label, m.value))
                                .color(BANNER_TEXT)
                                .size(text_sizes().status)
                                .monospace(),
                        );
                    }
                    if let Some(st) = ws_stats {
                        if !metrics.is_empty() {
                            ui.separator();
                        }
                        draw_ws_downtime_stats(ui, st);
                    }
                });
            });
        }
    });
    clicked
}

/// Bandeau vert « RESOLU : alerte … » (même gabarit que erreur / avertissement).
pub fn draw_resolved_banner_strip(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    dismiss: Option<(&mut BannerDismissRegistry, &str, &str)>,
) {
    draw_banner_frame(ui, rgb_color(crate::banner_resolved()), issue_strip_inner_margin(), true, |ui| {
        draw_banner_title_detail_row(
            ui,
            BannerTitleMark::Resolved,
            title,
            detail,
            true,
            |ui| {
                if let Some((reg, app_id, content)) = dismiss {
                    draw_banner_close_button(ui, reg, app_id, "resolved", content, false);
                }
            },
        );
    });
}

/// Texte résolu seul (sans fond vert) — préférer [`draw_resolved_banner_strip`].
pub fn draw_resolved_status_text(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    dismiss: Option<(&mut BannerDismissRegistry, &str, &str)>,
) {
    draw_resolved_banner_strip(ui, title, detail, dismiss);
}

pub fn draw_resolved_banner(
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    title: &str,
    detail: &str,
    dismiss: Option<(&mut BannerDismissRegistry, &str)>,
) {
    let headline = if title.contains("alerte") {
        title.to_string()
    } else {
        format!("RESOLU : alerte {title}")
    };
    let dismiss_key = if detail.trim().is_empty() {
        headline.clone()
    } else {
        format!("{headline} · {detail}")
    };
    draw_resolved_status_text(
        ui,
        &headline,
        detail,
        dismiss.map(|(reg, app_id)| (reg, app_id, dismiss_key.as_str())),
    );
}

/// Bandeaux empilés : critique (blanc sur noir), erreur (rouge), avertissement (ambre).
pub fn draw_stacked_issue_banners(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    app_id: &str,
    critical_title: &str,
    criticals: &[String],
    error_title: &str,
    errors: &[String],
    warning_title: &str,
    warnings: &[String],
    resolved: &[String],
    reg: &mut BannerDismissRegistry,
) {
    if !criticals.is_empty() {
        let detail = criticals.join(" · ");
        if !reg.is_dismissed_content("critical", &detail) {
            draw_critical_issue_strip(ui, critical_title, &detail, reg, app_id);
        }
    }
    if !errors.is_empty() {
        let detail = errors.join(" · ");
        if !reg.is_dismissed_content("error", &detail) {
            draw_feed_banner(
                ui,
                ctx,
                &FeedBanner {
                    bg: crate::banner_network_alert(),
                    title: error_title.to_string(),
                    detail,
                },
                &[],
                None,
                None,
                true,
                Some((reg, app_id, "error")),
                Some(BannerTitleMark::Error),
                false,
            );
        }
    }
    if !warnings.is_empty() {
        let detail = warnings.join(" · ");
        if !reg.is_dismissed_content("warning", &detail) {
            let fill = warning_bg(ctx, crate::banner_carnets_warn());
            draw_banner_frame(ui, fill, issue_strip_inner_margin(), true, |ui| {
                draw_banner_title_detail_row(
                    ui,
                    BannerTitleMark::Warning,
                    warning_title,
                    &detail,
                    false,
                    |ui| {
                        draw_banner_close_button(ui, reg, app_id, "warning", &detail, false);
                    },
                );
            });
        }
    }
    for line in resolved {
        let line = line.trim();
        if line.is_empty() || reg.is_dismissed_content("resolved", line) {
            continue;
        }
        draw_resolved_banner_strip(ui, "RESOLU", line, Some((reg, app_id, line)));
    }
}

/// Critique : texte blanc sur fond noir, identique en thème clair et sombre. Pas de clignotement.
fn draw_critical_issue_strip(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    reg: &mut BannerDismissRegistry,
    app_id: &str,
) {
    draw_banner_frame(
        ui,
        egui::Color32::BLACK,
        issue_strip_inner_margin(),
        true,
        |ui| {
            draw_banner_title_detail_row(
                ui,
                BannerTitleMark::Error,
                title,
                detail,
                false,
                |ui| {
                    draw_banner_close_button(ui, reg, app_id, "critical", detail, false);
                },
            );
        },
    );
}

/// Bandeau secondaire (ex. carnets silencieux, API absente) sous le bandeau réseau.
pub fn draw_secondary_banner(ui: &mut egui::Ui, banner: &FeedBanner, subline: Option<&str>) {
    egui::Frame::new()
        .fill(rgb_color(banner.bg))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    draw_banner_title(ui, BannerTitleMark::Neutral, &banner.title);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&banner.detail)
                                .color(BANNER_TEXT.gamma_multiply(0.92))
                                .size(text_sizes().status),
                        )
                        .wrap(),
                    );
                });
                if let Some(sub) = subline {
                    ui.label(
                        RichText::new(sub)
                            .color(BANNER_TEXT.gamma_multiply(0.88))
                            .size(text_sizes().status),
                    );
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blink_repaint_targets_phase_edges() {
        let d0 = duration_until_next_blink_at(0.0);
        assert!(d0.as_secs_f64() > 0.0 && d0.as_secs_f64() <= BLINK_PERIOD_SEC);
        let d_mid = duration_until_next_blink_at(0.2);
        assert!((d_mid.as_secs_f64() - 0.35).abs() < 0.02);
        let d_edge = duration_until_next_blink_at(0.55);
        assert!((d_edge.as_secs_f64() - BLINK_PERIOD_SEC).abs() < 0.02);
    }

    #[test]
    fn issue_panel_height_scales_with_strip_count() {
        let one = issue_banner_strip_outer_height();
        assert!((issue_panel_exact_height(1) - one).abs() < 0.01);
        assert!(issue_panel_exact_height(2) > issue_panel_exact_height(1));
    }
}

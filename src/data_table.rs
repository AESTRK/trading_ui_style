//! Tableau aligné avec tri par clic sur les en-têtes (flèche asc/desc).
//!
//! Utilisable par toutes les apps GUI AlphaLagoon (statics, publishers, etc.).

use egui::{Color32, FontId, Id, Rect, Response, ScrollArea, Sense, Ui, Vec2};

/// Événements émis par une ligne d'en-tête.
#[derive(Clone, Debug, Default)]
pub struct TableHeaderEvent {
    pub sort_key: Option<String>,
}

pub const DEFAULT_ROW_HEIGHT: f32 = 17.0;
pub const HEADER_BODY_GAP: f32 = 6.0;

/// Fond de ligne sélectionnée : bleu lisible.
/// `selection_bg` sombre est quasi invisible sur le fond noir ; `overlay_highlight` est ambre.
pub fn row_selection_fill(ui: &Ui) -> Color32 {
    let mode = crate::egui_theme::theme_mode_ctx(ui.ctx());
    let pal = crate::palette(mode);
    if mode == crate::ThemeMode::Dark {
        crate::egui_theme::color_alpha(pal.mid, 96)
    } else {
        crate::egui_theme::color(pal.selection_bg)
    }
}
const CELL_PADDING_X: f32 = 4.0;
const SORT_INDICATOR_WIDTH: f32 = 10.0;

pub fn column_spacing(ui: &Ui) -> f32 {
    ui.spacing().item_spacing.x.max(8.0)
}

pub fn padded_cell(cell: Rect) -> Rect {
    cell.shrink2(Vec2::new(CELL_PADDING_X, 0.0))
}

pub fn table_content_width(
    columns: &[String],
    column_width: impl Fn(&str) -> f32,
    ui: &Ui,
) -> f32 {
    let spacing = column_spacing(ui);
    columns
        .iter()
        .map(|key| column_width(key))
        .sum::<f32>()
        + spacing * columns.len().saturating_sub(1) as f32
}

pub fn cell_rect(
    row_rect: Rect,
    col_index: usize,
    columns: &[String],
    spacing: f32,
    column_width: impl Fn(&str) -> f32,
) -> Rect {
    let mut x = row_rect.min.x;
    for key in columns.iter().take(col_index) {
        x += column_width(key) + spacing;
    }
    let w = column_width(&columns[col_index]);
    Rect::from_min_size(egui::pos2(x, row_rect.min.y), Vec2::new(w, row_rect.height()))
}

/// Hauteur restante jusqu'au bas du panneau. `available_height()` sous-estime souvent
/// après toolbar / bandeaux, ce qui laisse une bande vide proportionnelle à la fenêtre.
pub fn remaining_height(ui: &Ui) -> f32 {
    let from_max = (ui.max_rect().bottom() - ui.cursor().min.y).max(0.0);
    let from_avail = ui.available_rect_before_wrap().height().max(0.0);
    from_max.max(from_avail)
}

/// Désactive l'espacement vertical entre les lignes du tableau.
pub fn with_zero_row_spacing<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let out = f(ui);
    ui.spacing_mut().item_spacing = spacing;
    out
}

fn draw_sort_triangle(ui: &Ui, area: Rect, ascending: bool, color: Color32) {
    crate::widgets::draw_triangle(ui, area, !ascending, color);
}

fn draw_header_cell_text(
    ui: &Ui,
    cell: Rect,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let painter = ui.painter().with_clip_rect(cell);
    if text.contains('\n') {
        let lines: Vec<&str> = text.lines().collect();
        let n = lines.len().max(1) as f32;
        let line_h = cell.height() / n;
        for (i, line) in lines.iter().enumerate() {
            let y = cell.min.y + line_h * (i as f32 + 0.5);
            painter.text(
                egui::pos2(cell.left() + CELL_PADDING_X, y),
                egui::Align2::LEFT_CENTER,
                *line,
                font.clone(),
                color,
            );
        }
        return;
    }
    painter.text(
        cell.left_center(),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
}

pub fn draw_cell_text(
    ui: &Ui,
    cell: Rect,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let text_cell = padded_cell(cell);
    ui.painter().with_clip_rect(text_cell).text(
        text_cell.left_center(),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        color,
    );
}

/// Tableau : en-tête fixe au scroll vertical, scroll horizontal partagé avec le corps.
pub fn show_sticky_header_table<R>(
    ui: &mut Ui,
    table_id: Id,
    draw_header: impl FnOnce(&mut Ui) -> TableHeaderEvent,
    draw_body: impl FnOnce(&mut Ui) -> R,
) -> (TableHeaderEvent, R) {
    let mut header_event = TableHeaderEvent::default();
    let mut body_out: Option<R> = None;
    let outer_height = remaining_height(ui).max(1.0);
    ui.set_min_height(outer_height);
    ScrollArea::horizontal()
        .id_salt(table_id.with("h_scroll"))
        .auto_shrink([false, false])
        .drag_to_scroll(true)
        .max_height(outer_height)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                header_event = with_zero_row_spacing(ui, draw_header);
                let body_height = remaining_height(ui).max(1.0);
                ui.set_min_height(body_height);
                body_out = Some(
                    ScrollArea::vertical()
                        .id_salt(table_id.with("v_scroll"))
                        .auto_shrink([false, false])
                        .drag_to_scroll(true)
                        .max_height(body_height)
                        .min_scrolled_height(body_height)
                        .show(ui, |ui| with_zero_row_spacing(ui, draw_body))
                        .inner,
                );
            });
        });
    (header_event, body_out.expect("sticky table body"))
}

/// Comme [`show_sticky_header_table`], mais le corps utilise `ScrollArea::show_rows` (listes longues).
pub fn show_sticky_header_table_rows<R>(
    ui: &mut Ui,
    table_id: Id,
    row_height: f32,
    row_count: usize,
    draw_header: impl FnOnce(&mut Ui) -> TableHeaderEvent,
    mut draw_rows: impl FnMut(&mut Ui, std::ops::Range<usize>) -> R,
) -> (TableHeaderEvent, R) {
    let mut header_event = TableHeaderEvent::default();
    let mut body_out: Option<R> = None;
    let outer_height = remaining_height(ui).max(row_height);
    ui.set_min_height(outer_height);
    ScrollArea::horizontal()
        .id_salt(table_id.with("h_scroll"))
        .auto_shrink([false, false])
        .drag_to_scroll(false)
        .max_height(outer_height)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                header_event = with_zero_row_spacing(ui, draw_header);
                let body_height = remaining_height(ui).max(row_height);
                ui.set_min_height(body_height);
                // `show_rows` lit `item_spacing.y` avant le callback : le zéro doit
                // être posé ici, sinon le bas du tableau reste vide dès que la
                // fenêtre grandit.
                body_out = Some(with_zero_row_spacing(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt(table_id.with("v_scroll"))
                        .auto_shrink([false, false])
                        .drag_to_scroll(true)
                        .max_height(body_height)
                        .min_scrolled_height(body_height)
                        .show_rows(ui, row_height, row_count, |ui, row_range| {
                            draw_rows(ui, row_range)
                        })
                        .inner
                }));
            });
        });
    (header_event, body_out.expect("sticky table rows body"))
}

/// Même que [`show_sticky_header_table_rows`], mais hauteur viewport fixe (catalogue egui :
/// `available_height()` ment après chrome — scrollbar / bande vide en bas).
pub fn show_sticky_header_table_rows_in_viewport<R>(
    ui: &mut Ui,
    table_id: Id,
    row_height: f32,
    row_count: usize,
    viewport_height: f32,
    draw_header: impl FnOnce(&mut Ui) -> TableHeaderEvent,
    draw_rows: impl FnMut(&mut Ui, std::ops::Range<usize>) -> R,
) -> (TableHeaderEvent, R) {
    show_sticky_header_table_rows_in_viewport_scrolled(
        ui,
        table_id,
        row_height,
        row_count,
        viewport_height,
        None,
        draw_header,
        draw_rows,
    )
}

/// Comme [`show_sticky_header_table_rows_in_viewport`], avec défilement vers une ligne.
pub fn show_sticky_header_table_rows_in_viewport_scrolled<R>(
    ui: &mut Ui,
    table_id: Id,
    row_height: f32,
    row_count: usize,
    viewport_height: f32,
    scroll_to_row: Option<usize>,
    draw_header: impl FnOnce(&mut Ui) -> TableHeaderEvent,
    mut draw_rows: impl FnMut(&mut Ui, std::ops::Range<usize>) -> R,
) -> (TableHeaderEvent, R) {
    let mut header_event = TableHeaderEvent::default();
    let mut body_out: Option<R> = None;
    let outer_height = viewport_height.max(remaining_height(ui)).max(row_height * 2.0);
    ui.set_min_height(outer_height);
    ScrollArea::horizontal()
        .id_salt(table_id.with("h_scroll"))
        .auto_shrink([false, false])
        .drag_to_scroll(false)
        .max_height(outer_height)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                header_event = with_zero_row_spacing(ui, draw_header);
                let body_height = remaining_height(ui).max(row_height);
                ui.set_min_height(body_height);
                // `show_rows` lit `item_spacing.y` avant le callback : le zéro doit
                // être posé ici, sinon le bas du tableau reste vide dès que la
                // fenêtre grandit.
                body_out = Some(with_zero_row_spacing(ui, |ui| {
                    if let Some(row) = scroll_to_row.filter(|r| *r < row_count) {
                        let scroll_id = ui.make_persistent_id(table_id.with("v_scroll"));
                        let mut state =
                            egui::scroll_area::State::load(ui.ctx(), scroll_id).unwrap_or_default();
                        let target = row as f32 * row_height - (body_height - row_height) * 0.5;
                        state.offset.y = target.max(0.0);
                        state.store(ui.ctx(), scroll_id);
                    }
                    ScrollArea::vertical()
                        .id_salt(table_id.with("v_scroll"))
                        .auto_shrink([false, false])
                        .drag_to_scroll(true)
                        .max_height(body_height)
                        .min_scrolled_height(body_height)
                        .show_rows(ui, row_height, row_count, |ui, row_range| {
                            draw_rows(ui, row_range)
                        })
                        .inner
                }));
            });
        });
    (header_event, body_out.expect("sticky table rows viewport body"))
}

/// En-tête triable : clic sur une colonne pour trier ; reclic inverse le sens (flèche).
pub fn draw_header_row(
    ui: &mut Ui,
    table_id: Id,
    columns: &[String],
    column_width: impl Fn(&str) -> f32 + Copy,
    column_label: impl Fn(&str) -> String + Copy,
    column_hint: impl Fn(&str) -> String + Copy,
    sort_column: &str,
    sort_reverse: bool,
    row_height: f32,
    header_font: FontId,
) -> TableHeaderEvent {
    let mut event = TableHeaderEvent::default();
    if columns.is_empty() {
        return event;
    }
    let spacing = column_spacing(ui);
    let row_w = table_content_width(columns, column_width, ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(row_w, row_height), Sense::hover());

    for (col_index, key) in columns.iter().enumerate() {
        let cell = cell_rect(rect, col_index, columns, spacing, column_width);
        let sort_id = table_id.with(("col_sort", key.as_str()));
        let label = column_label(key);
        let sorted = sort_column == key;
        let text_color = ui.visuals().strong_text_color();

        let inner = cell.shrink2(Vec2::new(CELL_PADDING_X, 0.0));
        let label_rect = Rect::from_min_max(
            inner.min,
            egui::pos2(
                (inner.max.x - SORT_INDICATOR_WIDTH).max(inner.min.x),
                inner.max.y,
            ),
        );
        let sort_rect = Rect::from_min_max(
            egui::pos2(label_rect.max.x, inner.min.y),
            inner.max,
        );

        let sort_response = ui
            .interact(cell, sort_id, Sense::click())
            .on_hover_text(column_hint(key));
        if sort_response.clicked() {
            event.sort_key = Some(key.clone());
        }

        draw_header_cell_text(ui, label_rect, &label, header_font.clone(), text_color);
        if sorted {
            draw_sort_triangle(ui, sort_rect, !sort_reverse, text_color);
        }
    }

    ui.add_space(HEADER_BODY_GAP);
    event
}

/// Ligne sélectionnable ; le contenu des cellules est dessiné via le callback (non interactif).
pub fn draw_selectable_row(
    ui: &mut Ui,
    row_id: Id,
    columns: &[String],
    column_width: impl Fn(&str) -> f32 + Copy,
    row_height: f32,
    selected: bool,
    striped: bool,
    row_highlight: Option<Color32>,
    row_index: usize,
    mut draw_cell: impl FnMut(&Ui, &str, Rect, Color32),
) -> Response {
    let spacing = column_spacing(ui);
    let row_w = table_content_width(columns, column_width, ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(row_w, row_height), Sense::hover());
    if selected {
        ui.painter()
            .rect_filled(rect, 0.0, row_selection_fill(ui));
    } else if let Some(fill) = row_highlight {
        ui.painter().rect_filled(rect, 2.0, fill);
    } else if striped && row_index % 2 == 1 {
        ui.painter()
            .rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
    }
    let text_color = ui.visuals().text_color();
    for (col_index, key) in columns.iter().enumerate() {
        let cell = cell_rect(rect, col_index, columns, spacing, column_width);
        draw_cell(ui, key, cell, text_color);
    }
    ui.interact(rect, row_id, Sense::click())
}

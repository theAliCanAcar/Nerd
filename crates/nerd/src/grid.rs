use eframe::egui::{
    self, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2,
};
use nerd_terminal::{Cell, Color, CursorShape, Snapshot};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::RangeInclusive;
use std::sync::Arc;

use crate::theme::Palette;

pub type CellPosition = (usize, usize);

#[derive(Clone, Copy)]
pub struct Selection {
    pub anchor: CellPosition,
    pub end: CellPosition,
}

impl Selection {
    pub fn range(self) -> RangeInclusive<CellPosition> {
        self.anchor.min(self.end)..=self.anchor.max(self.end)
    }
}

pub struct Geometry {
    pub rect: Rect,
    pub width: f32,
    pub height: f32,
    pub text_offset: f32,
    pub cols: u16,
    pub rows: u16,
    pub font: FontId,
}

impl Geometry {
    pub fn new(ui: &Ui, rect: Rect, font_size: f32) -> Self {
        let font = FontId::monospace(font_size);
        let (width, line_height) =
            ui.fonts_mut(|fonts| (fonts.glyph_width(&font, 'M'), fonts.row_height(&font)));
        let scale = ui.ctx().pixels_per_point();
        let width = (width * scale).round().max(1.0) / scale;
        let height = ((line_height + 3.0) * scale).round() / scale;
        let rect = rect.shrink2(egui::vec2(15.0, 12.0));
        Self {
            rect,
            width,
            height,
            text_offset: (height - line_height) / 2.0,
            cols: (rect.width() / width).floor().clamp(2.0, 512.0) as u16,
            rows: (rect.height() / height).floor().clamp(2.0, 256.0) as u16,
            font,
        }
    }

    pub fn cell(&self, position: Pos2) -> CellPosition {
        let relative = (position - self.rect.min).max(Vec2::ZERO);
        let row = (relative.y / self.height) as usize;
        let col = (relative.x / self.width) as usize;
        (
            row.min(self.rows as usize - 1),
            col.min(self.cols as usize - 1),
        )
    }

    fn bounds(&self, row: usize, col: usize, wide: bool) -> Rect {
        let pos = self.rect.min + egui::vec2(col as f32 * self.width, row as f32 * self.height);
        Rect::from_min_size(
            pos,
            egui::vec2(if wide { 2.0 } else { 1.0 } * self.width, self.height),
        )
    }
}

#[allow(clippy::too_many_arguments)] // Render inputs stay explicit at this call site.
pub fn paint(
    painter: &Painter,
    grid: &Geometry,
    snapshot: &Snapshot,
    palette: &Palette,
    selection: Option<Selection>,
    search_match: Option<(usize, usize, usize)>,
    focused: bool,
    cursor_shape: CursorShape,
) {
    let selected = selection.map(Selection::range);
    let clip = painter.clip_rect();
    let first_row = ((clip.top() - grid.rect.top()) / grid.height)
        .floor()
        .max(0.0) as usize;
    let last_row =
        (((clip.bottom() - grid.rect.top()) / grid.height).ceil() as usize).min(snapshot.rows);
    for row in first_row..last_row {
        let start = row * snapshot.cols;
        let end = (start + snapshot.cols).min(snapshot.cells.len());
        let mut span: Option<(usize, Color32)> = None;
        let fill = |painter: &Painter, from: usize, to: usize, color: Color32| {
            if from >= to {
                return;
            }
            let rect = Rect::from_min_size(
                grid.rect.min + egui::vec2(from as f32 * grid.width, row as f32 * grid.height),
                egui::vec2((to - from) as f32 * grid.width, grid.height),
            );
            painter.rect_filled(rect, 0.0, color);
        };
        for (col, cell) in snapshot.cells[start..end].iter().enumerate() {
            let (_, bg) = colors(cell, palette);
            let highlight = selected.as_ref().is_some_and(|range| {
                range.contains(&(row, col))
                    || (cell.spacer && col > 0 && range.contains(&(row, col - 1)))
                    || (cell.wide && range.contains(&(row, col + 1)))
            });
            let found =
                search_match.is_some_and(|(r, c, len)| row == r && (c..c + len).contains(&col));
            let bg = if highlight {
                palette.selection
            } else if found {
                palette.accent_surface
            } else {
                bg
            };
            if bg == palette.terminal {
                if let Some((from, color)) = span.take() {
                    fill(painter, from, col, color);
                }
                continue;
            }
            match span {
                Some((_, color)) if color == bg => {}
                Some((from, color)) => {
                    fill(painter, from, col, color);
                    span = Some((col, bg));
                }
                None => span = Some((col, bg)),
            }
        }
        if let Some((from, color)) = span {
            fill(painter, from, end - start, color);
        }

        let origin = grid.rect.min + egui::vec2(0.0, row as f32 * grid.height);
        for piece in row_pieces(painter, grid, snapshot, palette, row) {
            let pos = origin + egui::vec2(piece.x, grid.text_offset);
            painter.galley(pos, piece.galley.clone(), piece.color);
            if piece.bold {
                painter.galley(pos + egui::vec2(0.55, 0.0), piece.galley, piece.color);
            }
        }
        for (col, cell) in snapshot.cells[start..end].iter().enumerate() {
            if cell.hidden || cell.spacer || !(cell.underline || cell.strikeout) {
                continue;
            }
            let (fg, _) = colors(cell, palette);
            let rect = grid.bounds(row, col, cell.wide);
            if cell.underline {
                painter.hline(rect.x_range(), rect.bottom() - 2.0, Stroke::new(1.0, fg));
            }
            if cell.strikeout {
                painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, fg));
            }
        }
    }

    if let Some((row, col)) = snapshot.cursor.filter(|_| !snapshot.exited) {
        let cell = snapshot.cells.get(row * snapshot.cols + col);
        let rect = grid.bounds(row, col, cell.is_some_and(|c| c.wide));
        let accent = palette.accent;
        match (focused, cursor_shape) {
            (_, CursorShape::Hidden) => {}
            (false, _) | (_, CursorShape::HollowBlock) => {
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);
            }
            (_, CursorShape::Block) => {
                painter.rect_filled(rect, 0.0, accent);
                if let Some(cell) = cell.filter(|cell| !cell.hidden && !cell.spacer) {
                    draw_cell(painter, grid, rect, cell, palette.terminal);
                }
            }
            (_, CursorShape::Beam) => {
                painter.rect_filled(
                    Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                    0.0,
                    accent,
                );
            }
            (_, CursorShape::Underline) => {
                painter.rect_filled(
                    Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 2.0), rect.max),
                    0.0,
                    accent,
                );
            }
        }
    }
}

#[derive(Clone)]
struct GlyphRun {
    x: f32,
    galley: Arc<Galley>,
    color: Color32,
    bold: bool,
}

struct CachedRow {
    width_bits: u32,
    font_bits: u32,
    runs: Vec<GlyphRun>,
}

thread_local! {
    static ROW_CACHE: RefCell<HashMap<u64, CachedRow>> = RefCell::new(HashMap::new());
}

fn row_pieces(
    painter: &Painter,
    grid: &Geometry,
    snapshot: &Snapshot,
    palette: &Palette,
    row: usize,
) -> Vec<GlyphRun> {
    let start = row * snapshot.cols;
    let end = (start + snapshot.cols).min(snapshot.cells.len());
    let cells = &snapshot.cells[start..end];
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    palette.foreground.to_array().hash(&mut hasher);
    for cell in cells {
        cell.text.hash(&mut hasher);
        cell.bold.hash(&mut hasher);
        cell.italic.hash(&mut hasher);
        cell.hidden.hash(&mut hasher);
        cell.spacer.hash(&mut hasher);
        cell.wide.hash(&mut hasher);
        let (fg, _) = colors(cell, palette);
        fg.to_array().hash(&mut hasher);
    }
    let key = hasher.finish();
    let font_bits = grid.font.size.to_bits();
    let width_bits = grid.width.to_bits();
    let cached = ROW_CACHE.with(|cache| {
        cache.borrow().get(&key).and_then(|row| {
            (row.font_bits == font_bits && row.width_bits == width_bits).then(|| row.runs.clone())
        })
    });
    if let Some(runs) = cached {
        return runs;
    }
    let runs = build_row(painter, grid, cells, palette);
    ROW_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 512 {
            cache.clear();
        }
        cache.insert(
            key,
            CachedRow {
                width_bits,
                font_bits,
                runs: runs.clone(),
            },
        );
    });
    runs
}

fn build_row(
    painter: &Painter,
    grid: &Geometry,
    cells: &[Cell],
    palette: &Palette,
) -> Vec<GlyphRun> {
    let mut runs = Vec::new();
    let mut col = 0;
    while col < cells.len() {
        let cell = &cells[col];
        if cell.spacer || cell.hidden || cell.text.is_empty() || cell.text == " " {
            col += 1;
            continue;
        }
        let (fg, _) = colors(cell, palette);
        let start_col = col;
        let italic = cell.italic;
        let bold = cell.bold;
        let mut text = String::new();
        if cell.wide {
            text.push_str(&cell.text);
            col += 1;
        } else {
            while col < cells.len() {
                let next = &cells[col];
                if next.wide
                    || next.spacer
                    || next.hidden
                    || next.italic != italic
                    || next.bold != bold
                {
                    break;
                }
                let (next_fg, _) = colors(next, palette);
                if next_fg != fg || next.text.is_empty() {
                    break;
                }
                text.push_str(&next.text);
                col += 1;
            }
        }
        runs.push(GlyphRun {
            x: start_col as f32 * grid.width,
            galley: layout_run(painter, grid, &text, fg, italic),
            color: fg,
            bold,
        });
    }
    runs
}

fn layout_run(
    painter: &Painter,
    grid: &Geometry,
    text: &str,
    fg: Color32,
    italic: bool,
) -> Arc<Galley> {
    if italic {
        let mut job = egui::text::LayoutJob::default();
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: grid.font.clone(),
                color: fg,
                italics: true,
                ..Default::default()
            },
        );
        painter.layout_job(job)
    } else {
        painter.layout_no_wrap(text.to_owned(), grid.font.clone(), fg)
    }
}

pub fn agent_rect(grid: &Geometry, cursor: (usize, usize)) -> Rect {
    let origin = grid.rect.min
        + egui::vec2(
            (cursor.1 as f32 + 1.0) * grid.width + 8.0,
            cursor.0 as f32 * grid.height,
        );
    Rect::from_min_size(origin, egui::vec2(46.0, grid.height.max(18.0)))
}

pub fn paint_agent(painter: &Painter, rect: Rect, color: Color32, background: Color32) {
    painter.rect_filled(rect, 6.0, background);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, color.gamma_multiply(0.55)),
        StrokeKind::Inside,
    );
    crate::chrome::draw_glasses(painter, rect.center(), 0.55, color);
}

pub fn paint_stars(painter: &Painter, rect: Rect, color: Color32, background: Color32) {
    painter.rect_filled(rect, 6.0, background);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, color.gamma_multiply(0.55)),
        StrokeKind::Inside,
    );
    for (offset, radius) in [(-9.0, 3.1), (0.0, 4.0), (9.0, 3.1)] {
        painter.add(egui::Shape::convex_polygon(
            star_points(
                rect.center() + egui::vec2(offset, if offset == 0.0 { -1.2 } else { 1.4 }),
                radius,
            ),
            color,
            Stroke::NONE,
        ));
    }
}

fn star_points(center: Pos2, radius: f32) -> Vec<Pos2> {
    (0..10)
        .map(|step| {
            let angle = -std::f32::consts::FRAC_PI_2 + step as f32 * std::f32::consts::PI / 5.0;
            let length = if step % 2 == 0 { radius } else { radius * 0.42 };
            center + egui::vec2(angle.cos(), angle.sin()) * length
        })
        .collect()
}

pub fn plain_text(snapshot: &Snapshot) -> String {
    let mut output = String::new();
    let mut line = String::new();
    for row in snapshot.cells.chunks(snapshot.cols.max(1)) {
        line.clear();
        for cell in row.iter().filter(|cell| !cell.spacer) {
            if cell.hidden || cell.text.is_empty() {
                line.push(' ');
                if cell.wide {
                    line.push(' ');
                }
            } else {
                line.extend(cell.text.chars().filter(|ch| !ch.is_control()));
            }
        }
        output.push_str(line.trim_end_matches(' '));
        output.push('\n');
    }
    output.truncate(output.trim_end_matches('\n').len());
    output
}

fn colors(cell: &Cell, palette: &Palette) -> (Color32, Color32) {
    let mut fg = match cell.fg {
        Color::Indexed(i @ 0..=7) if cell.bold => palette.indexed(i + 8),
        color => resolve(color, palette.foreground, palette),
    };
    let mut bg = resolve(cell.bg, palette.terminal, palette);
    if cell.inverse {
        std::mem::swap(&mut fg, &mut bg);
    }
    if cell.dim {
        fg = fg.lerp_to_gamma(bg, 0.37);
    }
    (fg, bg)
}

fn resolve(color: Color, default: Color32, palette: &Palette) -> Color32 {
    match color {
        Color::Default => default,
        Color::Indexed(index) => palette.indexed(index),
        Color::Rgb([r, g, b]) => Color32::from_rgb(r, g, b),
    }
}

fn draw_cell(painter: &Painter, grid: &Geometry, rect: Rect, cell: &Cell, fg: Color32) {
    if !cell.text.is_empty() && cell.text != " " {
        let galley = if cell.italic {
            let mut job = egui::text::LayoutJob::default();
            job.append(
                &cell.text,
                0.0,
                egui::TextFormat {
                    font_id: grid.font.clone(),
                    color: fg,
                    italics: true,
                    ..Default::default()
                },
            );
            painter.layout_job(job)
        } else {
            painter.layout_no_wrap(cell.text.clone(), grid.font.clone(), fg)
        };
        let pos = rect.min + egui::vec2(0.0, grid.text_offset);
        painter.galley(pos, galley.clone(), fg);
        // The bundled monospace face is regular weight. A subpixel offset keeps bold legible.
        if cell.bold {
            painter.galley(pos + egui::vec2(0.55, 0.0), galley, fg);
        }
    }
    if cell.underline {
        painter.hline(rect.x_range(), rect.bottom() - 2.0, Stroke::new(1.0, fg));
    }
    if cell.strikeout {
        painter.hline(rect.x_range(), rect.center().y, Stroke::new(1.0, fg));
    }
}

pub fn word_selection(snapshot: &Snapshot, (row, col): CellPosition) -> Selection {
    let cols = snapshot.cols.max(1);
    let col = col.min(cols - 1);
    let start_word = is_word(cell_char(snapshot, row, col));
    let mut left = col;
    let mut right = col;
    while left > 0 && is_word(cell_char(snapshot, row, left - 1)) == start_word {
        left -= 1;
    }
    while right + 1 < cols && is_word(cell_char(snapshot, row, right + 1)) == start_word {
        right += 1;
    }
    Selection {
        anchor: (row, left),
        end: (row, right),
    }
}

pub fn line_selection(snapshot: &Snapshot, row: usize) -> Selection {
    let cols = snapshot.cols.max(1);
    let mut end = 0;
    for col in 0..cols {
        if !cell_char(snapshot, row, col).is_whitespace() {
            end = col;
        }
    }
    Selection {
        anchor: (row, 0),
        end: (row, end),
    }
}

pub fn screen_selection(snapshot: &Snapshot) -> Selection {
    Selection {
        anchor: (0, 0),
        end: (
            snapshot.rows.saturating_sub(1),
            snapshot.cols.saturating_sub(1),
        ),
    }
}

fn cell_char(snapshot: &Snapshot, row: usize, col: usize) -> char {
    snapshot
        .cells
        .get(row * snapshot.cols + col)
        .and_then(|cell| cell.text.chars().next())
        .filter(|ch| !ch.is_control())
        .unwrap_or(' ')
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '~' | '@')
}

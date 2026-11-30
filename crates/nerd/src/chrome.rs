use eframe::egui::{
    self, Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType,
    pos2, vec2,
};

use crate::theme::Palette;

#[derive(Clone, Copy)]
pub enum Icon {
    Terminal,
    Sidebar,
    Plus,
    Check,
    Close,
    Settings,
    Search,
    Command,
    Nerd,
    SplitRight,
    SplitDown,
}

fn ink(color: Color32) -> Stroke {
    Stroke::new(1.35, color)
}

fn gear(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    painter.circle_stroke(center, 2.2, ink(color));
    let tooth = Stroke::new(2.15, color);
    for step in 0..6 {
        let angle = step as f32 * std::f32::consts::TAU / 6.0 - std::f32::consts::FRAC_PI_2;
        let dir = vec2(angle.cos(), angle.sin());
        painter.line_segment([center + dir * 4.2, center + dir * 7.15], tooth);
    }
}

fn panes(painter: &egui::Painter, center: egui::Pos2, side_by_side: bool, color: Color32) {
    let stroke = ink(color);
    let pair = if side_by_side {
        [
            Rect::from_min_max(center + vec2(-7.0, -5.0), center + vec2(-1.15, 5.0)),
            Rect::from_min_max(center + vec2(1.15, -5.0), center + vec2(7.0, 5.0)),
        ]
    } else {
        [
            Rect::from_min_max(center + vec2(-6.0, -5.2), center + vec2(6.0, -1.05)),
            Rect::from_min_max(center + vec2(-6.0, 1.05), center + vec2(6.0, 5.2)),
        ]
    };
    for rect in pair {
        painter.rect_stroke(rect, 1.6, stroke, StrokeKind::Inside);
    }
}

pub fn draw_icon(ui: &Ui, center: egui::Pos2, icon: Icon, color: Color32) {
    let painter = ui.painter();
    let point = |x, y| center + vec2(x, y);
    let stroke = ink(color);
    let line = |a, b| painter.line_segment([a, b], stroke);
    match icon {
        Icon::Terminal => {
            painter.rect_stroke(
                Rect::from_center_size(center, vec2(14.0, 11.0)),
                2.2,
                stroke,
                StrokeKind::Inside,
            );
            line(point(-4.2, -1.6), point(-1.6, 0.2));
            line(point(-1.6, 0.2), point(-4.2, 2.0));
            line(point(-0.2, 2.0), point(3.6, 2.0));
        }
        Icon::Sidebar => {
            painter.rect_stroke(
                Rect::from_center_size(center, vec2(15.0, 12.0)),
                2.2,
                stroke,
                StrokeKind::Inside,
            );
            line(point(-2.4, -4.6), point(-2.4, 4.6));
        }
        Icon::Plus => {
            line(point(-4.6, 0.0), point(4.6, 0.0));
            line(point(0.0, -4.6), point(0.0, 4.6));
        }
        Icon::Check => {
            line(point(-4.2, 0.15), point(-1.15, 3.15));
            line(point(-1.15, 3.15), point(4.7, -2.85));
        }
        Icon::Close => {
            line(point(-3.3, -3.3), point(3.3, 3.3));
            line(point(3.3, -3.3), point(-3.3, 3.3));
        }
        Icon::Settings => gear(painter, center, color),
        Icon::Search => {
            let lens = point(-1.35, -1.35);
            painter.circle_stroke(lens, 3.55, stroke);
            let dir = vec2(1.0, 1.0).normalized();
            line(lens + dir * 3.15, lens + dir * 6.55);
        }
        Icon::Command => {
            let offset = 3.45;
            let radius = 2.05;
            painter.rect_stroke(
                Rect::from_center_size(center, vec2(offset * 2.0, offset * 2.0)),
                0.0,
                stroke,
                StrokeKind::Inside,
            );
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                painter.circle_stroke(center + vec2(x * offset, y * offset), radius, stroke);
            }
        }
        Icon::Nerd => draw_glasses(painter, center, 0.52, color),
        Icon::SplitRight => panes(painter, center, true, color),
        Icon::SplitDown => panes(painter, center, false, color),
    }
}

/// A compact icon button with a restrained hover surface.
pub fn mark(ui: &mut Ui, palette: &Palette, icon: Icon, title: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, title));
    if ui.is_rect_visible(rect) {
        let hot = response.hovered() || response.has_focus();
        if hot {
            ui.painter().rect_filled(rect, 9.0, palette.accent_surface);
        }
        draw_icon(
            ui,
            rect.center(),
            icon,
            if hot {
                palette.accent
            } else {
                palette.foreground
            },
        );
    }
    response.on_hover_text(title)
}

/// Paint the control using an ordinary egui click response for keyboard and accessibility input.
pub fn control(
    ui: &mut Ui,
    palette: &Palette,
    width: f32,
    icon: Icon,
    title: &str,
    selected: Option<bool>,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 38.0), Sense::click());
    response.widget_info(|| match selected {
        Some(active) => WidgetInfo::selected(WidgetType::SelectableLabel, true, active, title),
        None => WidgetInfo::labeled(WidgetType::Button, true, title),
    });
    if ui.is_rect_visible(rect) {
        let active = selected == Some(true);
        let active_mix =
            ui.ctx()
                .animate_bool_with_time(response.id.with("selection animation"), active, 0.16);
        let hover_mix = if response.hovered() || response.has_focus() {
            0.35
        } else {
            0.0
        };
        let surface_mix = active_mix.max(hover_mix);
        let color = palette.foreground.lerp_to_gamma(palette.accent, active_mix);
        if surface_mix > 0.001 {
            ui.painter().rect_filled(
                rect,
                10,
                palette
                    .chrome
                    .lerp_to_gamma(palette.accent_surface, surface_mix),
            );
        }
        if response.hovered() || response.has_focus() {
            let outline = if response.has_focus() {
                palette.accent
            } else {
                palette.border
            };
            ui.painter()
                .rect_stroke(rect, 10, Stroke::new(1.25, outline), StrokeKind::Inside);
        }
        let icon_center = if width <= 36.0 {
            rect.center()
        } else {
            pos2(rect.left() + 16.0, rect.center().y)
        };
        draw_icon(ui, icon_center, icon, color);
        if width > 36.0 {
            let mut job = egui::text::LayoutJob::simple_singleline(
                title.to_owned(),
                if active {
                    crate::theme::emphasis(13.0)
                } else {
                    FontId::proportional(13.0)
                },
                color,
            );
            job.wrap.max_width = width - if selected.is_some() { 52.0 } else { 35.0 };
            job.wrap.max_rows = 1;
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
            let text = pos2(rect.left() + 32.0, rect.center().y - galley.size().y * 0.5);
            ui.painter().galley(text, galley, color);
            if active_mix > 0.001 {
                draw_icon(
                    ui,
                    pos2(rect.right() - 12.0, rect.center().y),
                    Icon::Check,
                    color.gamma_multiply(active_mix),
                );
            }
        }
    }
    response.on_hover_text(title)
}

pub fn draw_glasses(painter: &egui::Painter, center: egui::Pos2, scale: f32, color: Color32) {
    let at = |x: f32, y: f32| center + vec2(x * scale, y * scale);
    let frame = Stroke::new(2.15 * scale, color);
    let lens = |x: f32| {
        let rect = Rect::from_min_size(at(x, -5.6), vec2(10.6 * scale, 8.6 * scale));
        painter.rect_filled(rect, 2.4 * scale, color.gamma_multiply(0.22));
        painter.rect_stroke(rect, 2.4 * scale, frame, StrokeKind::Inside);
        let shine = Rect::from_min_size(
            rect.left_top() + vec2(1.3 * scale, 1.3 * scale),
            vec2(rect.width() * 0.42, 1.15 * scale),
        );
        painter.rect_filled(shine, 1.0 * scale, color.gamma_multiply(0.95));
    };
    lens(-12.2);
    lens(1.6);
    painter.line_segment(
        [at(-1.6, -1.6), at(1.6, -1.6)],
        Stroke::new(2.3 * scale, color),
    );
}

pub fn brand(ui: &mut Ui) {
    let palette = crate::theme::current(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, "Nerd"));
    let painter = ui.painter();
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("brand hover"), response.hovered(), 0.2);
    painter.rect_filled(rect, 4, palette.terminal);
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, palette.border),
    );
    let logo = Rect::from_min_size(rect.left_top() + vec2(7.0, 9.0 - hover), vec2(38.0, 38.0));
    painter.rect_filled(
        logo,
        11.0,
        palette
            .accent_surface
            .lerp_to_gamma(palette.selection, hover * 0.3),
    );
    painter.rect_stroke(
        logo,
        11.0,
        Stroke::new(1.0, palette.accent.gamma_multiply(0.35 + hover * 0.45)),
        StrokeKind::Inside,
    );
    draw_glasses(painter, logo.center(), 0.88 + hover * 0.08, palette.accent);
    painter.text(
        rect.left_top() + vec2(56.0, 9.0),
        egui::Align2::LEFT_TOP,
        "Nerd",
        crate::theme::emphasis(16.0),
        palette.foreground,
    );
}

pub fn dialog_frame(palette: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.chrome)
        .inner_margin(18)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(14)
}

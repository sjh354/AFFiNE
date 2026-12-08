//! Lightweight pure-GPUI vector live previews for the Edgeless default property cards.

use blocksuite_editor::edgeless::{
    EdgelessColor, ShapePreset,
    defaults::{
        BrushProps, ConnectorProps, EdgelessTextProps, FontFamily, FontStyle,
        FontWeight as EdgelessFontWeight, FrameProps, MindmapProps, NoteProps, NoteShadow,
        PointStyle, ShapeProps, ShapeStyle, StrokeStyle, TextAlign,
    },
};
use blocksuite_playground_doc::read::{ConnectorMode, MindmapLayoutType, MindmapStyle};
use ui::{
    BoxShadow, Div, FontWeight, Hsla, ParentElement, PathBuilder, Styled, canvas, div, point,
    prelude::FluentBuilder, px,
};
use ui_tokens::ThemeMode;

use super::{edgeless_controls::playground_theme, edgeless_i18n::EdgelessStrings};
use crate::{DesktopFlexExt, DesktopPalette};

fn resolve_color(color: &EdgelessColor, mode: ThemeMode, fallback: Hsla) -> (Hsla, bool) {
    let value = color.to_color_value();
    if blocksuite_editor::edgeless::is_transparent_color(&value) {
        return (ui::transparent_black(), true);
    }
    let resolved = playground_theme(mode)
        .resolve_color_value(&value)
        .unwrap_or(fallback);
    (resolved, false)
}

fn ui_font_weight(weight: EdgelessFontWeight) -> FontWeight {
    match weight {
        EdgelessFontWeight::Light => FontWeight::LIGHT,
        EdgelessFontWeight::Regular => FontWeight::NORMAL,
        EdgelessFontWeight::Medium => FontWeight::MEDIUM,
        EdgelessFontWeight::SemiBold => FontWeight::SEMIBOLD,
        EdgelessFontWeight::Bold => FontWeight::BOLD,
    }
}

fn font_family_label(family: FontFamily) -> &'static str {
    match family {
        FontFamily::Inter => "Inter",
        FontFamily::Poppins => "Poppins",
        FontFamily::Satoshi => "Satoshi",
        FontFamily::Kalam => "Kalam",
        FontFamily::Lora => "Lora",
        FontFamily::BebasNeue => "BebasNeue",
        FontFamily::OrelegaOne => "OrelegaOne",
    }
}

fn preview_stage(palette: DesktopPalette, content: Div) -> Div {
    div()
        .w_full()
        .h(px(80.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_canvas)
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .child(content)
}

fn note_shadow(shadow: NoteShadow, mode: ThemeMode) -> Vec<BoxShadow> {
    let alpha = if mode == ThemeMode::Dark { 0.42 } else { 0.16 };
    let tint = ui::hsla(0.0, 0.0, 0.0, alpha);
    let make = |ox: f32, oy: f32, blur: f32, spread: f32| {
        vec![BoxShadow {
            color: tint,
            offset: point(px(ox), px(oy)),
            blur_radius: px(blur),
            spread_radius: px(spread),
            inset: false,
        }]
    };
    match shadow {
        NoteShadow::None => Vec::new(),
        NoteShadow::Box => make(0.0, 2.0, 6.0, 0.0),
        NoteShadow::Sticker => make(2.0, 3.0, 0.0, 0.0),
        NoteShadow::Paper => make(0.0, 1.0, 3.0, 0.0),
        NoteShadow::Float => make(0.0, 6.0, 14.0, -2.0),
        NoteShadow::Film => make(3.0, 4.0, 8.0, 1.0),
    }
}

fn align_flex(mut el: Div, horizontal: TextAlign) -> Div {
    el.style().justify_content = Some(match horizontal {
        TextAlign::Left => ui::JustifyContent::FlexStart,
        TextAlign::Center => ui::JustifyContent::Center,
        TextAlign::Right => ui::JustifyContent::FlexEnd,
    });
    el.style().align_items = Some(ui::AlignItems::Center);
    el
}

fn paint_dashed_segment(
    start: (f32, f32),
    end: (f32, f32),
    width: f32,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut ui::Window,
) {
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    let len = dx.hypot(dy);
    if len < 0.5 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let mut dist = 0.0;
    while dist < len {
        let seg_end = (dist + dash).min(len);
        let mut b = PathBuilder::stroke(px(width));
        b.move_to(point(px(start.0 + ux * dist), px(start.1 + uy * dist)));
        b.line_to(point(
            px(start.0 + ux * seg_end),
            px(start.1 + uy * seg_end),
        ));
        if let Ok(path) = b.build() {
            window.paint_path(path, color);
        }
        dist += dash + gap;
    }
}

fn paint_polyline(
    pts: &[(f32, f32)],
    closed: bool,
    width: f32,
    dashed: bool,
    color: Hsla,
    window: &mut ui::Window,
) {
    if pts.len() < 2 {
        return;
    }
    if dashed {
        for pair in pts.windows(2) {
            paint_dashed_segment(pair[0], pair[1], width, 6.0, 4.0, color, window);
        }
        if closed && let (Some(&last), Some(&first)) = (pts.last(), pts.first()) {
            paint_dashed_segment(last, first, width, 6.0, 4.0, color, window);
        }
        return;
    }
    let mut b = PathBuilder::stroke(px(width));
    b.move_to(point(px(pts[0].0), px(pts[0].1)));
    for &(x, y) in &pts[1..] {
        b.line_to(point(px(x), px(y)));
    }
    if closed {
        b.close();
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

pub(super) fn note_preview(
    note: &NoteProps,
    t: &EdgelessStrings,
    mode: ThemeMode,
    palette: DesktopPalette,
) -> Div {
    let (bg, transparent) = resolve_color(&note.background, mode, palette.bg_surface);
    let style = &note.edgeless.style;
    let radius = (style.border_radius as f32 * 0.45).clamp(0.0, 14.0);
    let border_w = (style.border_size as f32 * 0.35).clamp(1.0, 3.5);
    let border_style = style.border_style;
    let border_color = palette.text_secondary;
    let card_text = if transparent {
        palette.text_primary
    } else if bg.l > 0.55 {
        ui::hsla(0.0, 0.0, 0.12, 1.0)
    } else {
        ui::hsla(0.0, 0.0, 0.94, 1.0)
    };
    let mut card = div()
        .w(px(196.0))
        .h(px(52.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(radius))
        .bg(if transparent {
            ui::transparent_black()
        } else {
            bg
        })
        .shadow(note_shadow(style.shadow_type, mode).into())
        .relative()
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(card_text)
                .child(t.preview_note_title),
        )
        .child(
            div()
                .w(px(96.0))
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(card_text.opacity(0.35)),
        );
    if border_style == StrokeStyle::Solid {
        card = card.border(px(border_w)).border_color(border_color);
    } else if border_style == StrokeStyle::Dash {
        card = card.child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let x0 = f32::from(bounds.origin.x) + border_w * 0.5;
                    let y0 = f32::from(bounds.origin.y) + border_w * 0.5;
                    let x1 = x0 + f32::from(bounds.size.width) - border_w;
                    let y1 = y0 + f32::from(bounds.size.height) - border_w;
                    let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
                    paint_polyline(&pts, true, border_w, true, border_color, window);
                },
            )
            .absolute()
            .inset_0(),
        );
    } else if transparent {
        card = card.border_1().border_color(palette.border);
    }
    preview_stage(palette, card)
}

pub(super) fn text_preview(
    text: &EdgelessTextProps,
    t: &EdgelessStrings,
    mode: ThemeMode,
    palette: DesktopPalette,
) -> Div {
    let (fg, _) = resolve_color(&text.color, mode, palette.text_primary);
    let mut sample = div()
        .font_family(font_family_label(text.font_family))
        .text_size(px(16.0))
        .font_weight(ui_font_weight(text.font_weight))
        .text_color(fg)
        .child(t.preview_sample_text);
    if text.font_style == FontStyle::Italic {
        sample = sample.italic();
    }
    let aligned = align_flex(div().w(px(240.0)).flex(), text.text_align).child(sample);
    preview_stage(
        palette,
        div()
            .w_full()
            .px(px(16.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.0))
            .child(aligned)
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(palette.text_secondary)
                    .child(font_family_label(text.font_family)),
            ),
    )
}

pub(super) fn frame_preview(
    frame: &FrameProps,
    t: &EdgelessStrings,
    mode: ThemeMode,
    palette: DesktopPalette,
) -> Div {
    let (bg, transparent) = resolve_color(&frame.background, mode, ui::transparent_black());
    let frame_box = div()
        .w(px(196.0))
        .h(px(48.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(palette.text_secondary.opacity(0.6))
        .bg(if transparent {
            ui::transparent_black()
        } else {
            bg
        })
        .flex()
        .items_start()
        .p(px(6.0))
        .child(
            div()
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(4.0))
                .bg(palette.bg_surface)
                .border_1()
                .border_color(palette.border)
                .text_size(px(10.0))
                .text_color(palette.text_secondary)
                .child(t.preview_frame_label),
        );
    preview_stage(palette, frame_box)
}

pub(super) fn pen_preview(brush: &BrushProps, mode: ThemeMode, palette: DesktopPalette) -> Div {
    let (stroke_color, _) = resolve_color(&brush.color, mode, palette.text_primary);
    let width = (brush.line_width.get() as f32).clamp(2.0, 12.0);
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let x0 = f32::from(bounds.origin.x) + 28.0;
            let w = (f32::from(bounds.size.width) - 56.0).max(60.0);
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let mut b = PathBuilder::stroke(px(width));
            b.move_to(point(px(x0), px(cy + 10.0)));
            b.cubic_bezier_to(
                point(px(x0 + w * 0.5), px(cy)),
                point(px(x0 + w * 0.18), px(cy - 22.0)),
                point(px(x0 + w * 0.34), px(cy - 18.0)),
            );
            b.cubic_bezier_to(
                point(px(x0 + w), px(cy - 8.0)),
                point(px(x0 + w * 0.68), px(cy + 20.0)),
                point(px(x0 + w * 0.84), px(cy + 14.0)),
            );
            if let Ok(path) = b.build() {
                window.paint_path(path, stroke_color);
            }
        },
    )
    .size_full();
    preview_stage(palette, div().size_full().child(drawing))
}

pub(super) fn mindmap_preview(mindmap: &MindmapProps, palette: DesktopPalette) -> Div {
    let accent = match mindmap.style {
        MindmapStyle::One => ui::hsla(0.57, 0.85, 0.58, 1.0),
        MindmapStyle::Two => ui::hsla(0.36, 0.58, 0.48, 1.0),
        MindmapStyle::Three => ui::hsla(0.75, 0.68, 0.60, 1.0),
        MindmapStyle::Four => ui::hsla(0.08, 0.90, 0.58, 1.0),
    };
    let layout = mindmap.layout_type;
    let node_bg = palette.bg_surface;
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let (root_x, branches): (f32, &[(f32, f32)]) = match layout {
                MindmapLayoutType::Right => (
                    cx - 56.0,
                    &[
                        (cx + 46.0, cy - 20.0),
                        (cx + 46.0, cy),
                        (cx + 46.0, cy + 20.0),
                    ],
                ),
                MindmapLayoutType::Left => (
                    cx + 56.0,
                    &[
                        (cx - 46.0, cy - 20.0),
                        (cx - 46.0, cy),
                        (cx - 46.0, cy + 20.0),
                    ],
                ),
                MindmapLayoutType::Balance => (
                    cx,
                    &[
                        (cx - 66.0, cy - 12.0),
                        (cx + 66.0, cy - 12.0),
                        (cx + 66.0, cy + 14.0),
                    ],
                ),
            };
            for &(bx, by) in branches {
                let mid = (root_x + bx) * 0.5;
                let mut b = PathBuilder::stroke(px(1.75));
                b.move_to(point(px(root_x), px(cy)));
                b.cubic_bezier_to(
                    point(px(bx), px(by)),
                    point(px(mid), px(cy)),
                    point(px(mid), px(by)),
                );
                if let Ok(path) = b.build() {
                    window.paint_path(path, accent);
                }
                let pill = ui::Bounds::from_corners(
                    point(px(bx - 16.0), px(by - 6.0)),
                    point(px(bx + 16.0), px(by + 6.0)),
                );
                window.paint_quad(
                    ui::fill(pill, node_bg)
                        .corner_radii(px(4.0))
                        .border_widths(px(1.5))
                        .border_color(accent),
                );
            }
            let root = ui::Bounds::from_corners(
                point(px(root_x - 22.0), px(cy - 9.0)),
                point(px(root_x + 22.0), px(cy + 9.0)),
            );
            window.paint_quad(ui::fill(root, accent).corner_radii(px(5.0)));
        },
    )
    .size_full();
    preview_stage(palette, div().size_full().child(drawing))
}

fn shape_polygon(preset: ShapePreset, x: f32, y: f32, w: f32, h: f32) -> Vec<(f32, f32)> {
    match preset {
        ShapePreset::Rect => vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)],
        ShapePreset::Diamond => vec![
            (x + w * 0.5, y),
            (x + w, y + h * 0.5),
            (x + w * 0.5, y + h),
            (x, y + h * 0.5),
        ],
        ShapePreset::Triangle => vec![(x + w * 0.5, y), (x + w, y + h), (x, y + h)],
        ShapePreset::Ellipse => {
            let rx = w * 0.5;
            let ry = h * 0.5;
            let cx = x + rx;
            let cy = y + ry;
            (0..24)
                .map(|i| {
                    let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                    (cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect()
        }
        ShapePreset::RoundedRect => {
            let r = 10.0_f32.min(w * 0.25).min(h * 0.35);
            let mut pts = Vec::with_capacity(16);
            let corners = [
                (x + w - r, y + r, -std::f32::consts::FRAC_PI_2, 0.0),
                (x + w - r, y + h - r, 0.0, std::f32::consts::FRAC_PI_2),
                (
                    x + r,
                    y + h - r,
                    std::f32::consts::FRAC_PI_2,
                    std::f32::consts::PI,
                ),
                (
                    x + r,
                    y + r,
                    std::f32::consts::PI,
                    1.5 * std::f32::consts::PI,
                ),
            ];
            for (cx, cy, a0, a1) in corners {
                for step in 0..=3 {
                    let a = a0 + (a1 - a0) * (step as f32 / 3.0);
                    pts.push((cx + r * a.cos(), cy + r * a.sin()));
                }
            }
            pts
        }
    }
}

pub(super) fn shape_preview(
    preset: ShapePreset,
    shape: &ShapeProps,
    mode: ThemeMode,
    palette: DesktopPalette,
) -> Div {
    let (fill_color, fill_transparent) = if !shape.filled {
        (ui::transparent_black(), true)
    } else {
        resolve_color(&shape.fill_color, mode, palette.bg_surface)
    };
    let (stroke_color, stroke_transparent) =
        resolve_color(&shape.stroke_color, mode, palette.text_primary);
    let (text_color, _) = resolve_color(&shape.color, mode, palette.text_primary);
    let stroke_style = shape.stroke_style;
    let stroke_w = (shape.stroke_width as f32 * 0.45).clamp(1.25, 4.5);
    let scribbled = shape.shape_style == ShapeStyle::Scribbled;
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let (w, h) = (128.0_f32, 54.0_f32);
            let pts = shape_polygon(preset, cx - w * 0.5, cy - h * 0.5, w, h);
            if !fill_transparent && pts.len() >= 3 {
                let mut fb = PathBuilder::fill();
                fb.move_to(point(px(pts[0].0), px(pts[0].1)));
                for &(x, y) in &pts[1..] {
                    fb.line_to(point(px(x), px(y)));
                }
                fb.close();
                if let Ok(path) = fb.build() {
                    window.paint_path(path, fill_color);
                }
            }
            if stroke_style != StrokeStyle::None && !stroke_transparent {
                let dashed = stroke_style == StrokeStyle::Dash;
                paint_polyline(&pts, true, stroke_w, dashed, stroke_color, window);
                if scribbled {
                    let jitter: Vec<(f32, f32)> = pts
                        .iter()
                        .enumerate()
                        .map(|(i, &(x, y))| {
                            let d = if i % 2 == 0 { 1.4 } else { -1.2 };
                            (x + d, y - d * 0.8)
                        })
                        .collect();
                    paint_polyline(
                        &jitter,
                        true,
                        (stroke_w * 0.7).max(1.0),
                        dashed,
                        stroke_color.opacity(0.7),
                        window,
                    );
                }
            }
        },
    )
    .absolute()
    .inset_0();

    let preview_size = (shape.font_size as f32 * 0.65).clamp(11.0, 22.0);
    let label = div()
        .font_family(font_family_label(shape.font_family))
        .text_size(px(preview_size))
        .font_weight(ui_font_weight(shape.font_weight))
        .text_color(text_color)
        .when(shape.font_style == FontStyle::Italic, |el| el.italic())
        .child("Aa");
    let text_box = align_flex(
        div()
            .w(px(110.0))
            .h(px(46.0))
            .px(px(8.0))
            .py(px(4.0))
            .flex(),
        shape.text_align,
    )
    .child(label);

    preview_stage(
        palette,
        div()
            .size_full()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .child(drawing)
            .child(text_box),
    )
}

fn paint_endpoint(
    tip: (f32, f32),
    dir: (f32, f32),
    style: PointStyle,
    color: Hsla,
    window: &mut ui::Window,
) {
    let (dx, dy) = dir;
    let len = dx.hypot(dy).max(0.001);
    let ux = dx / len;
    let uy = dy / len;
    let px_v = -uy;
    let py_v = ux;
    let size = 7.0;
    match style {
        PointStyle::None => {}
        PointStyle::Arrow => {
            let a = (
                tip.0 - ux * size + px_v * 4.5,
                tip.1 - uy * size + py_v * 4.5,
            );
            let b = (
                tip.0 - ux * size - px_v * 4.5,
                tip.1 - uy * size - py_v * 4.5,
            );
            paint_polyline(&[a, tip, b], false, 2.0, false, color, window);
        }
        PointStyle::Triangle => {
            let a = (
                tip.0 - ux * size + px_v * 4.5,
                tip.1 - uy * size + py_v * 4.5,
            );
            let b = (
                tip.0 - ux * size - px_v * 4.5,
                tip.1 - uy * size - py_v * 4.5,
            );
            let mut fb = PathBuilder::fill();
            fb.move_to(point(px(tip.0), px(tip.1)));
            fb.line_to(point(px(a.0), px(a.1)));
            fb.line_to(point(px(b.0), px(b.1)));
            fb.close();
            if let Ok(path) = fb.build() {
                window.paint_path(path, color);
            }
        }
        PointStyle::Circle => {
            let r = 4.0;
            let pts: Vec<(f32, f32)> = (0..12)
                .map(|i| {
                    let a = (i as f32 / 12.0) * std::f32::consts::TAU;
                    (tip.0 + r * a.cos(), tip.1 + r * a.sin())
                })
                .collect();
            let mut fb = PathBuilder::fill();
            fb.move_to(point(px(pts[0].0), px(pts[0].1)));
            for &(x, y) in &pts[1..] {
                fb.line_to(point(px(x), px(y)));
            }
            fb.close();
            if let Ok(path) = fb.build() {
                window.paint_path(path, color);
            }
        }
        PointStyle::Diamond => {
            let mid = (tip.0 - ux * 5.0, tip.1 - uy * 5.0);
            let back = (tip.0 - ux * 10.0, tip.1 - uy * 10.0);
            let left = (mid.0 + px_v * 4.5, mid.1 + py_v * 4.5);
            let right = (mid.0 - px_v * 4.5, mid.1 - py_v * 4.5);
            let mut fb = PathBuilder::fill();
            fb.move_to(point(px(tip.0), px(tip.1)));
            fb.line_to(point(px(left.0), px(left.1)));
            fb.line_to(point(px(back.0), px(back.1)));
            fb.line_to(point(px(right.0), px(right.1)));
            fb.close();
            if let Ok(path) = fb.build() {
                window.paint_path(path, color);
            }
        }
    }
}

pub(super) fn connector_preview(
    conn: &ConnectorProps,
    t: &EdgelessStrings,
    mode: ThemeMode,
    palette: DesktopPalette,
) -> Div {
    let (stroke_color, _) = resolve_color(&conn.stroke, mode, palette.text_secondary);
    let (label_color, _) = resolve_color(&conn.label_style.color, mode, palette.text_primary);
    let width = (conn.stroke_width.get() as f32 * 0.5).clamp(1.5, 5.0);
    let dashed = conn.stroke_style == StrokeStyle::Dash;
    let rough = conn.rough;
    let conn_mode = conn.mode;
    let front = conn.front_endpoint_style;
    let rear = conn.rear_endpoint_style;

    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let x0 = f32::from(bounds.origin.x) + 44.0;
            let x1 = f32::from(bounds.origin.x) + f32::from(bounds.size.width) - 44.0;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let y0 = cy + 14.0;
            let y1 = cy - 14.0;
            let pts: Vec<(f32, f32)> = match conn_mode {
                ConnectorMode::Straight => vec![(x0, y0), (x1, y1)],
                ConnectorMode::Orthogonal => {
                    let xm = (x0 + x1) * 0.5;
                    vec![(x0, y0), (xm, y0), (xm, y1), (x1, y1)]
                }
                ConnectorMode::Curve => (0..=16)
                    .map(|i| {
                        let s = i as f32 / 16.0;
                        let u = 1.0 - s;
                        let c1x = x0 + (x1 - x0) * 0.45;
                        let c2x = x0 + (x1 - x0) * 0.55;
                        let px_i = u * u * u * x0
                            + 3.0 * u * u * s * c1x
                            + 3.0 * u * s * s * c2x
                            + s * s * s * x1;
                        let py_i = u * u * u * y0
                            + 3.0 * u * u * s * y0
                            + 3.0 * u * s * s * y1
                            + s * s * s * y1;
                        (px_i, py_i)
                    })
                    .collect(),
            };
            paint_polyline(&pts, false, width, dashed, stroke_color, window);
            if rough {
                let jitter: Vec<(f32, f32)> = pts
                    .iter()
                    .enumerate()
                    .map(|(i, &(x, y))| (x, y + if i % 2 == 0 { 1.3 } else { -1.3 }))
                    .collect();
                paint_polyline(
                    &jitter,
                    false,
                    (width * 0.7).max(1.0),
                    dashed,
                    stroke_color.opacity(0.65),
                    window,
                );
            }
            if pts.len() >= 2 {
                let start_dir = (pts[0].0 - pts[1].0, pts[0].1 - pts[1].1);
                let n = pts.len();
                let end_dir = (pts[n - 1].0 - pts[n - 2].0, pts[n - 1].1 - pts[n - 2].1);
                paint_endpoint(pts[0], start_dir, front, stroke_color, window);
                paint_endpoint(pts[n - 1], end_dir, rear, stroke_color, window);
            }
        },
    )
    .absolute()
    .inset_0();

    let size_ratio = ((conn.label_style.font_size as f32 - 16.0) / 48.0).clamp(0.0, 1.0);
    let preview_size = 10.0 + size_ratio * 8.0;
    let label = div()
        .font_family(font_family_label(conn.label_style.font_family))
        .text_size(px(preview_size))
        .font_weight(ui_font_weight(conn.label_style.font_weight))
        .text_color(label_color)
        .when(conn.label_style.font_style == FontStyle::Italic, |el| {
            el.italic()
        })
        .child(t.connector_label);
    let badge = align_flex(
        div()
            .w(px(112.0))
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .bg(palette.bg_surface)
            .border_1()
            .border_color(palette.border)
            .overflow_hidden()
            .flex(),
        conn.label_style.text_align,
    )
    .child(label);

    preview_stage(
        palette,
        div()
            .size_full()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .child(drawing)
            .child(badge),
    )
}

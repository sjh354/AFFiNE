//! Edgeless default property settings section (Note, Text, Frame, Pen, Mind Map, Shapes, Connector).

use blocksuite_editor::edgeless::{
    EdgelessDefaults, NOTE_BACKGROUND_PALETTES,
    defaults::{
        BrushProps, ConnectorProps, EdgelessTextProps, FrameProps, LineWidth, MindmapProps,
        NoteProps, NoteShadow, StrokeStyle,
    },
};
use blocksuite_playground_doc::read::{MindmapLayoutType, MindmapStyle};
use ui::{
    App, Div, Entity, FontWeight, InteractiveElement, ParentElement, Styled, WeakEntity, Window,
    div, px,
};
use ui_tokens::ThemeMode;

use super::{
    edgeless_controls::{
        CardFocusAnchor, FRAME_FILL_PALETTES, STROKE_SHORT_PALETTES, TEXT_FONTS, choice_pills,
        font_style_opts, font_weight_opts, group_card, line_width_pills, reset_button,
        setting_row_line, swatch_strip, text_align_opts,
    },
    edgeless_i18n::EdgelessStrings,
    edgeless_preview::{frame_preview, mindmap_preview, note_preview, pen_preview, text_preview},
    edgeless_shapes::{build_connector_card, build_shapes_card},
    update_editor_setting,
};
use crate::{
    DesktopFlexExt, DesktopPalette,
    settings_modal::{MODAL_ID, controls::FocusStops},
    workbench::DesktopShellView,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn edgeless_section(
    shell: &Entity<DesktopShellView>,
    defaults: &EdgelessDefaults,
    t: &EdgelessStrings,
    mode: ThemeMode,
    stacked: bool,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let weak = shell.downgrade();
    let baseline = EdgelessDefaults::default();
    let any_dirty = defaults.note != baseline.note
        || defaults.edgeless_text != baseline.edgeless_text
        || defaults.frame != baseline.frame
        || defaults.brush != baseline.brush
        || defaults.mindmap != baseline.mindmap
        || defaults.shape_rect != baseline.shape_rect
        || defaults.shape_ellipse != baseline.shape_ellipse
        || defaults.shape_diamond != baseline.shape_diamond
        || defaults.shape_triangle != baseline.shape_triangle
        || defaults.shape_rounded_rect != baseline.shape_rounded_rect
        || defaults.connector != baseline.connector;

    let note_anchor = CardFocusAnchor::default();
    let reset_all_shell = weak.clone();
    let reset_all_btn = reset_button(
        "eg-reset-all",
        ui::snap_id!("desktop.settings.editor.edgeless_defaults.reset_all"),
        t.reset_all,
        any_dirty,
        note_anchor.clone(),
        palette,
        stops,
        window,
        app,
        move |app| {
            update_editor_setting(&reset_all_shell, app, |state| {
                let base = EdgelessDefaults::default();
                let d = &mut state.editor_settings.edgeless_defaults;
                d.note = NoteProps::default();
                d.edgeless_text = EdgelessTextProps::default();
                d.frame = FrameProps::default();
                d.brush = BrushProps::default();
                d.mindmap = MindmapProps::default();
                d.shape_rect = base.shape_rect;
                d.shape_ellipse = base.shape_ellipse;
                d.shape_diamond = base.shape_diamond;
                d.shape_triangle = base.shape_triangle;
                d.shape_rounded_rect = base.shape_rounded_rect;
                d.connector = ConnectorProps::default();
            });
        },
    );

    let note_card = build_note_card(
        &weak,
        defaults,
        &baseline,
        t,
        mode,
        stacked,
        palette,
        note_anchor,
        stops,
        window,
        app,
    );
    let text_card = build_text_card(
        &weak, defaults, &baseline, t, mode, stacked, palette, stops, window, app,
    );
    let frame_card = build_frame_card(
        &weak, defaults, &baseline, t, mode, stacked, palette, stops, window, app,
    );
    let pen_card = build_pen_card(
        &weak, defaults, &baseline, t, mode, stacked, palette, stops, window, app,
    );
    let mindmap_card = build_mindmap_card(
        &weak, defaults, &baseline, t, mode, stacked, palette, stops, window, app,
    );
    let shapes_card = build_shapes_card(
        &weak, defaults, &baseline, t, mode, stacked, palette, stops, window, app,
    );
    let connector_card = build_connector_card(
        &weak, defaults, &baseline, t, mode, stacked, palette, stops, window, app,
    );

    div().child(
        div()
            .id("eg-defaults")
            .snapshot(
                ui::snap_id!("desktop.settings.editor.edgeless_defaults"),
                Some(MODAL_ID),
            )
            .flex()
            .flex_col()
            .gap(px(12.0))
            .border_t_1()
            .border_color(palette.border)
            .pt(px(20.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .line_height(px(22.0))
                            .text_color(palette.text_secondary)
                            .font_weight(FontWeight::MEDIUM)
                            .child(t.section_title),
                    )
                    .child(reset_all_btn),
            )
            .child(note_card)
            .child(text_card)
            .child(frame_card)
            .child(pen_card)
            .child(mindmap_card)
            .child(shapes_card)
            .child(connector_card),
    )
}

#[allow(clippy::too_many_arguments)]
fn build_note_card(
    weak: &WeakEntity<DesktopShellView>,
    defaults: &EdgelessDefaults,
    baseline: &EdgelessDefaults,
    t: &EdgelessStrings,
    mode: ThemeMode,
    stacked: bool,
    palette: DesktopPalette,
    anchor: CardFocusAnchor,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let reset_shell = weak.clone();
    let reset_btn = reset_button(
        "eg-note-reset",
        ui::snap_id!("desktop.settings.editor.edgeless_note.reset"),
        t.reset,
        defaults.note != baseline.note,
        anchor.clone(),
        palette,
        stops,
        window,
        app,
        move |app| {
            update_editor_setting(&reset_shell, app, |state| {
                state.editor_settings.edgeless_defaults.note = NoteProps::default();
            });
        },
    );
    let corner_opts = [
        ("0", t.corners[0], 0.0),
        ("8", t.corners[1], 8.0),
        ("16", t.corners[2], 16.0),
        ("24", t.corners[3], 24.0),
        ("32", t.corners[4], 32.0),
    ];
    let shadow_opts = [
        ("none", t.shadows[0], NoteShadow::None),
        ("box", t.shadows[1], NoteShadow::Box),
        ("sticker", t.shadows[2], NoteShadow::Sticker),
        ("paper", t.shadows[3], NoteShadow::Paper),
        ("float", t.shadows[4], NoteShadow::Float),
        ("film", t.shadows[5], NoteShadow::Film),
    ];
    let border_opts = [
        ("solid", t.border_solid, StrokeStyle::Solid),
        ("dash", t.border_dash, StrokeStyle::Dash),
        ("none", t.border_none, StrokeStyle::None),
    ];
    let style = &defaults.note.edgeless.style;
    let rows = vec![
        setting_row_line(
            t.note_background,
            swatch_strip(
                "eg-note-bg",
                ui::snap_id!("desktop.settings.editor.edgeless_note.bg"),
                &NOTE_BACKGROUND_PALETTES,
                &defaults.note.background,
                mode,
                palette,
                weak,
                Some(&anchor),
                stops,
                window,
                app,
                |d, c| d.note.background = c,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.note_corners,
            choice_pills(
                "eg-note-corners",
                ui::snap_id!("desktop.settings.editor.edgeless_note.corners"),
                &corner_opts,
                style.border_radius,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, radius| d.note.edgeless.style.border_radius = radius,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.note_shadow,
            choice_pills(
                "eg-note-shadow",
                ui::snap_id!("desktop.settings.editor.edgeless_note.shadow"),
                &shadow_opts,
                style.shadow_type,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, shadow| d.note.edgeless.style.shadow_type = shadow,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.note_border,
            choice_pills(
                "eg-note-border",
                ui::snap_id!("desktop.settings.editor.edgeless_note.border"),
                &border_opts,
                style.border_style,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, border| d.note.edgeless.style.border_style = border,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.note_border_thickness,
            line_width_pills(
                "eg-note-border-size",
                ui::snap_id!("desktop.settings.editor.edgeless_note.border_size"),
                style.border_size,
                style.border_style == StrokeStyle::None,
                palette,
                weak,
                stops,
                window,
                app,
                |d, width| d.note.edgeless.style.border_size = width,
            ),
            stacked,
            palette,
        ),
    ];
    let preview = note_preview(&defaults.note, t, mode, palette);
    group_card(t.note_title, reset_btn, preview, rows, palette)
}

#[allow(clippy::too_many_arguments)]
fn build_text_card(
    weak: &WeakEntity<DesktopShellView>,
    defaults: &EdgelessDefaults,
    baseline: &EdgelessDefaults,
    t: &EdgelessStrings,
    mode: ThemeMode,
    stacked: bool,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let anchor = CardFocusAnchor::default();
    let reset_shell = weak.clone();
    let reset_btn = reset_button(
        "eg-text-reset",
        ui::snap_id!("desktop.settings.editor.edgeless_text.reset"),
        t.reset,
        defaults.edgeless_text != baseline.edgeless_text,
        anchor.clone(),
        palette,
        stops,
        window,
        app,
        move |app| {
            update_editor_setting(&reset_shell, app, |state| {
                state.editor_settings.edgeless_defaults.edgeless_text =
                    EdgelessTextProps::default();
            });
        },
    );
    let style_opts = font_style_opts(t);
    let weight_opts = font_weight_opts(t);
    let align_opts = text_align_opts(t);
    let et = &defaults.edgeless_text;
    let rows = vec![
        setting_row_line(
            t.text_color,
            swatch_strip(
                "eg-text-color",
                ui::snap_id!("desktop.settings.editor.edgeless_text.color"),
                &STROKE_SHORT_PALETTES,
                &et.color,
                mode,
                palette,
                weak,
                Some(&anchor),
                stops,
                window,
                app,
                |d, c| d.edgeless_text.color = c,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.text_font_family,
            choice_pills(
                "eg-text-font-family",
                ui::snap_id!("desktop.settings.editor.edgeless_text.font_family"),
                &TEXT_FONTS,
                et.font_family,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, family| d.edgeless_text.font_family = family,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.text_font_style,
            choice_pills(
                "eg-text-font-style",
                ui::snap_id!("desktop.settings.editor.edgeless_text.font_style"),
                &style_opts,
                et.font_style,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, style| d.edgeless_text.font_style = style,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.text_font_weight,
            choice_pills(
                "eg-text-font-weight",
                ui::snap_id!("desktop.settings.editor.edgeless_text.font_weight"),
                &weight_opts,
                et.font_weight,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, weight| d.edgeless_text.font_weight = weight,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.text_alignment,
            choice_pills(
                "eg-text-align",
                ui::snap_id!("desktop.settings.editor.edgeless_text.align"),
                &align_opts,
                et.text_align,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, align| d.edgeless_text.text_align = align,
            ),
            stacked,
            palette,
        ),
    ];
    let preview = text_preview(et, t, mode, palette);
    group_card(t.text_title, reset_btn, preview, rows, palette)
}

#[allow(clippy::too_many_arguments)]
fn build_frame_card(
    weak: &WeakEntity<DesktopShellView>,
    defaults: &EdgelessDefaults,
    baseline: &EdgelessDefaults,
    t: &EdgelessStrings,
    mode: ThemeMode,
    stacked: bool,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let anchor = CardFocusAnchor::default();
    let reset_shell = weak.clone();
    let reset_btn = reset_button(
        "eg-frame-reset",
        ui::snap_id!("desktop.settings.editor.edgeless_frame.reset"),
        t.reset,
        defaults.frame != baseline.frame,
        anchor.clone(),
        palette,
        stops,
        window,
        app,
        move |app| {
            update_editor_setting(&reset_shell, app, |state| {
                state.editor_settings.edgeless_defaults.frame = FrameProps::default();
            });
        },
    );
    let rows = vec![setting_row_line(
        t.frame_background,
        swatch_strip(
            "eg-frame-bg",
            ui::snap_id!("desktop.settings.editor.edgeless_frame.bg"),
            &FRAME_FILL_PALETTES,
            &defaults.frame.background,
            mode,
            palette,
            weak,
            Some(&anchor),
            stops,
            window,
            app,
            |d, c| d.frame.background = c,
        ),
        stacked,
        palette,
    )];
    let preview = frame_preview(&defaults.frame, t, mode, palette);
    group_card(t.frame_title, reset_btn, preview, rows, palette)
}

#[allow(clippy::too_many_arguments)]
fn build_pen_card(
    weak: &WeakEntity<DesktopShellView>,
    defaults: &EdgelessDefaults,
    baseline: &EdgelessDefaults,
    t: &EdgelessStrings,
    mode: ThemeMode,
    stacked: bool,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let anchor = CardFocusAnchor::default();
    let reset_shell = weak.clone();
    let reset_btn = reset_button(
        "eg-pen-reset",
        ui::snap_id!("desktop.settings.editor.edgeless_pen.reset"),
        t.reset,
        defaults.brush != baseline.brush,
        anchor.clone(),
        palette,
        stops,
        window,
        app,
        move |app| {
            update_editor_setting(&reset_shell, app, |state| {
                state.editor_settings.edgeless_defaults.brush = BrushProps::default();
            });
        },
    );
    let rows = vec![
        setting_row_line(
            t.pen_color,
            swatch_strip(
                "eg-pen-color",
                ui::snap_id!("desktop.settings.editor.edgeless_pen.color"),
                &STROKE_SHORT_PALETTES,
                &defaults.brush.color,
                mode,
                palette,
                weak,
                Some(&anchor),
                stops,
                window,
                app,
                |d, c| d.brush.color = c,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.pen_thickness,
            line_width_pills(
                "eg-pen-width",
                ui::snap_id!("desktop.settings.editor.edgeless_pen.width"),
                defaults.brush.line_width.get(),
                false,
                palette,
                weak,
                stops,
                window,
                app,
                |d, width| {
                    if let Ok(lw) = LineWidth::try_from(width) {
                        d.brush.line_width = lw;
                    }
                },
            ),
            stacked,
            palette,
        ),
    ];
    let preview = pen_preview(&defaults.brush, mode, palette);
    group_card(t.pen_title, reset_btn, preview, rows, palette)
}

#[allow(clippy::too_many_arguments)]
fn build_mindmap_card(
    weak: &WeakEntity<DesktopShellView>,
    defaults: &EdgelessDefaults,
    baseline: &EdgelessDefaults,
    t: &EdgelessStrings,
    mode: ThemeMode,
    stacked: bool,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
) -> Div {
    let anchor = CardFocusAnchor::default();
    let reset_shell = weak.clone();
    let reset_btn = reset_button(
        "eg-mm-reset",
        ui::snap_id!("desktop.settings.editor.edgeless_mindmap.reset"),
        t.reset,
        defaults.mindmap != baseline.mindmap,
        anchor.clone(),
        palette,
        stops,
        window,
        app,
        move |app| {
            update_editor_setting(&reset_shell, app, |state| {
                state.editor_settings.edgeless_defaults.mindmap = MindmapProps::default();
            });
        },
    );
    let style_opts = [
        ("1", t.mindmap_styles[0], MindmapStyle::One),
        ("2", t.mindmap_styles[1], MindmapStyle::Two),
        ("3", t.mindmap_styles[2], MindmapStyle::Three),
        ("4", t.mindmap_styles[3], MindmapStyle::Four),
    ];
    let layout_opts = [
        ("left", t.layout_left, MindmapLayoutType::Left),
        ("radial", t.layout_radial, MindmapLayoutType::Balance),
        ("right", t.layout_right, MindmapLayoutType::Right),
    ];
    let rows = vec![
        setting_row_line(
            t.mindmap_style,
            choice_pills(
                "eg-mm-style",
                ui::snap_id!("desktop.settings.editor.edgeless_mindmap.style"),
                &style_opts,
                defaults.mindmap.style,
                false,
                palette,
                weak,
                Some(&anchor),
                stops,
                window,
                app,
                |d, style| d.mindmap.style = style,
            ),
            stacked,
            palette,
        ),
        setting_row_line(
            t.mindmap_layout,
            choice_pills(
                "eg-mm-layout",
                ui::snap_id!("desktop.settings.editor.edgeless_mindmap.layout"),
                &layout_opts,
                defaults.mindmap.layout_type,
                false,
                palette,
                weak,
                None,
                stops,
                window,
                app,
                |d, layout| d.mindmap.layout_type = layout,
            ),
            stacked,
            palette,
        ),
    ];
    let preview = mindmap_preview(&defaults.mindmap, mode, palette);
    group_card(t.mindmap_title, reset_btn, preview, rows, palette)
}

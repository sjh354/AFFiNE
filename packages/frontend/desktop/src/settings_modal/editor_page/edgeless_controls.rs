//! Reusable controls for the Edgeless default property settings section.

use std::rc::Rc;

use blocksuite_editor::{
    edgeless::{BRUSH_LINE_WIDTHS, EdgelessColor, EdgelessDefaults, PaletteSwatch},
    theme::PlaygroundTheme,
};
use ui::{
    App, Div, FontWeight, InteractiveElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, WeakEntity, Window, div, px,
};
use ui_tokens::ThemeMode;

use super::update_editor_setting;
use crate::{
    DesktopFlexExt, DesktopPalette,
    settings_modal::{
        MODAL_ID,
        controls::{FocusStops, focus_stop, focus_stop_named},
    },
    workbench::DesktopShellView,
};

fn swatch_to_edgeless_color(swatch: PaletteSwatch) -> EdgelessColor {
    if swatch.light.eq_ignore_ascii_case(swatch.dark) {
        EdgelessColor::single(swatch.light)
    } else {
        EdgelessColor::themed(swatch.dark, swatch.light)
    }
}

fn color_matches_swatch(color: &EdgelessColor, swatch: PaletteSwatch) -> bool {
    match color {
        EdgelessColor::Single(raw) | EdgelessColor::Normal { normal: raw } => {
            raw.eq_ignore_ascii_case(swatch.light) && raw.eq_ignore_ascii_case(swatch.dark)
        }
        EdgelessColor::Themed { dark, light } => {
            dark.eq_ignore_ascii_case(swatch.dark) && light.eq_ignore_ascii_case(swatch.light)
        }
    }
}

fn playground_theme(mode: ThemeMode) -> PlaygroundTheme {
    match mode {
        ThemeMode::Light => PlaygroundTheme::Light,
        ThemeMode::Dark => PlaygroundTheme::Dark,
    }
}

fn is_activate_key(event: &ui::KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "enter" | "space")
        && !event.keystroke.modifiers.modified()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn reset_button(
    id: &'static str,
    label: &'static str,
    dirty: bool,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    on_reset: impl Fn(&mut App) + 'static,
) -> Div {
    let mut btn = div()
        .id(id)
        .snapshot(ui::snap_id!("{id}"), Some(MODAL_ID))
        .snapshot_text(label)
        .h(px(24.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .border_1()
        .bg(palette.bg_surface)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .child(label);
    if dirty {
        let stop = focus_stop(id, stops, window, app);
        let focus = stop.handle.clone();
        let focused = focus.is_focused(window) && window.last_input_was_keyboard();
        let down_focus = focus.clone();
        let key_stop = stop.clone();
        let on_reset: Rc<dyn Fn(&mut App)> = Rc::new(on_reset);
        let key_reset = on_reset.clone();
        btn = btn
            .snapshot_focused(focus.is_focused(window))
            .track_focus(&focus)
            .border_color(if focused {
                palette.accent
            } else {
                palette.border
            })
            .text_color(palette.text_primary)
            .cursor_pointer()
            .hover(move |s| s.bg(palette.hover_overlay))
            .on_mouse_down(MouseButton::Left, move |_, window, app| {
                window.focus(&down_focus, app);
            })
            .on_click(move |_, _, app| on_reset(app))
            .on_key_down(move |event, window, app| {
                if !is_activate_key(event) {
                    return;
                }
                key_stop.reveal(window);
                key_reset(app);
                window.prevent_default();
                app.stop_propagation();
            })
            .child(stop.probe());
    } else {
        btn = btn
            .border_color(palette.border)
            .text_color(palette.text_secondary)
            .opacity(0.5);
    }
    div().child(btn)
}

pub(super) fn setting_row_line(
    label: &'static str,
    control: Div,
    stacked: bool,
    palette: DesktopPalette,
) -> Div {
    let row = div().flex().gap(px(10.0));
    (if stacked {
        row.flex_col().items_start()
    } else {
        row.items_center().justify_between()
    })
    .child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.text_primary)
            .flex_shrink(0.0)
            .child(label),
    )
    .child(control)
}

pub(super) fn group_card(
    title: &'static str,
    reset_btn: Div,
    rows: Vec<Div>,
    palette: DesktopPalette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(14.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.bg_surface)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pb(px(6.0))
                .border_b_1()
                .border_color(palette.border)
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text_primary)
                        .child(title),
                )
                .child(reset_btn),
        )
        .children(rows)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn swatch_strip(
    prefix: &'static str,
    palettes: &[PaletteSwatch],
    current: &EdgelessColor,
    mode: ThemeMode,
    palette: DesktopPalette,
    shell: &WeakEntity<DesktopShellView>,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    apply: impl Fn(&mut EdgelessDefaults, EdgelessColor) + Copy + 'static,
) -> Div {
    let theme = playground_theme(mode);
    let mut row = div().flex().flex_wrap().items_center().gap(px(6.0));
    for swatch in palettes {
        let selected = color_matches_swatch(current, *swatch);
        let id = format!("{prefix}.{}", swatch.key.to_ascii_lowercase());
        let id_owned: ui::SharedString = id.clone().into();
        let stop = focus_stop_named(ui::ElementId::Name(id_owned.clone()), stops, window, app);
        let focus = stop.handle.clone();
        let down_focus = focus.clone();
        let key_stop = stop.clone();
        let focused = focus.is_focused(window) && window.last_input_was_keyboard();
        let weak = shell.clone();
        let key_weak = shell.clone();
        let target_color = swatch_to_edgeless_color(*swatch);
        let key_color = target_color.clone();
        let fill = swatch.resolve_hsla(theme);
        let mut dot = div()
            .size(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(palette.border);
        if swatch.is_transparent() {
            dot = dot
                .bg(palette.bg_canvas)
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(10.0)).h(px(1.5)).bg(palette.text_secondary));
        } else {
            dot = dot.bg(fill);
        }
        let chip = div()
            .id(ui::ElementId::Name(id_owned))
            .snapshot(ui::snap_id!("{id}"), Some(MODAL_ID))
            .snapshot_focused(focus.is_focused(window))
            .snapshot_text(swatch.key)
            .track_focus(&focus)
            .size(px(24.0))
            .rounded(px(12.0))
            .flex()
            .items_center()
            .justify_center()
            .border_2()
            .border_color(if selected || focused {
                palette.accent
            } else {
                ui::transparent_black()
            })
            .cursor_pointer()
            .hover(move |s| s.bg(palette.hover_overlay))
            .on_mouse_down(MouseButton::Left, move |_, window, app| {
                window.focus(&down_focus, app);
            })
            .on_click(move |_, _, app| {
                let next = target_color.clone();
                update_editor_setting(&weak, app, move |state| {
                    apply(&mut state.editor_settings.edgeless_defaults, next);
                });
            })
            .on_key_down(move |event, window, app| {
                if !is_activate_key(event) {
                    return;
                }
                key_stop.reveal(window);
                let next = key_color.clone();
                update_editor_setting(&key_weak, app, move |state| {
                    apply(&mut state.editor_settings.edgeless_defaults, next);
                });
                window.prevent_default();
                app.stop_propagation();
            })
            .child(dot)
            .child(stop.probe());
        row = row.child(chip);
    }
    row
}

#[allow(clippy::too_many_arguments)]
pub(super) fn choice_pills<T: Copy + PartialEq + 'static>(
    prefix: &'static str,
    options: &[(&'static str, &'static str, T)],
    current: T,
    disabled: bool,
    palette: DesktopPalette,
    shell: &WeakEntity<DesktopShellView>,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    apply: impl Fn(&mut EdgelessDefaults, T) + Copy + 'static,
) -> Div {
    let mut row = div().flex().flex_wrap().items_center().gap(px(4.0));
    for &(key, label, value) in options {
        let selected = current == value;
        let id = format!("{prefix}.{key}");
        let id_owned: ui::SharedString = id.clone().into();
        let mut pill = div()
            .id(ui::ElementId::Name(id_owned.clone()))
            .snapshot(ui::snap_id!("{id}"), Some(MODAL_ID))
            .snapshot_text(label)
            .h(px(26.0))
            .px(px(9.0))
            .rounded(px(6.0))
            .border_1()
            .bg(if selected {
                palette.hover_color
            } else {
                palette.bg_canvas
            })
            .text_size(px(12.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if selected {
                palette.text_primary
            } else {
                palette.text_secondary
            })
            .flex()
            .items_center()
            .child(label);
        if disabled {
            pill = pill
                .border_color(if selected {
                    palette.accent
                } else {
                    palette.border
                })
                .opacity(0.45);
        } else {
            let stop = focus_stop_named(ui::ElementId::Name(id_owned), stops, window, app);
            let focus = stop.handle.clone();
            let down_focus = focus.clone();
            let key_stop = stop.clone();
            let focused = focus.is_focused(window) && window.last_input_was_keyboard();
            let weak = shell.clone();
            let key_weak = shell.clone();
            pill = pill
                .snapshot_focused(focus.is_focused(window))
                .track_focus(&focus)
                .border_color(if selected || focused {
                    palette.accent
                } else {
                    palette.border
                })
                .cursor_pointer()
                .hover(move |s| s.bg(palette.hover_overlay))
                .on_mouse_down(MouseButton::Left, move |_, window, app| {
                    window.focus(&down_focus, app);
                })
                .on_click(move |_, _, app| {
                    update_editor_setting(&weak, app, move |state| {
                        apply(&mut state.editor_settings.edgeless_defaults, value);
                    });
                })
                .on_key_down(move |event, window, app| {
                    if !is_activate_key(event) {
                        return;
                    }
                    key_stop.reveal(window);
                    update_editor_setting(&key_weak, app, move |state| {
                        apply(&mut state.editor_settings.edgeless_defaults, value);
                    });
                    window.prevent_default();
                    app.stop_propagation();
                })
                .child(stop.probe());
        }
        row = row.child(pill);
    }
    row
}

#[allow(clippy::too_many_arguments)]
pub(super) fn line_width_pills(
    prefix: &'static str,
    current: f64,
    disabled: bool,
    palette: DesktopPalette,
    shell: &WeakEntity<DesktopShellView>,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    apply: impl Fn(&mut EdgelessDefaults, f64) + Copy + 'static,
) -> Div {
    let options: [(&str, &str, f64); 6] = [
        ("2", "2px", BRUSH_LINE_WIDTHS[0]),
        ("4", "4px", BRUSH_LINE_WIDTHS[1]),
        ("6", "6px", BRUSH_LINE_WIDTHS[2]),
        ("8", "8px", BRUSH_LINE_WIDTHS[3]),
        ("10", "10px", BRUSH_LINE_WIDTHS[4]),
        ("12", "12px", BRUSH_LINE_WIDTHS[5]),
    ];
    choice_pills(
        prefix, &options, current, disabled, palette, shell, stops, window, app, apply,
    )
}

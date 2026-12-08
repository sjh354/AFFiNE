//! Reusable controls and shared palettes for the Edgeless default property settings section.

use std::{cell::RefCell, rc::Rc};

use blocksuite_editor::{
    edgeless::{
        BRUSH_LINE_WIDTHS, EdgelessColor, EdgelessDefaults, PaletteSwatch,
        defaults::{FontFamily, FontStyle, FontWeight as EdgelessFontWeight, TextAlign},
    },
    theme::PlaygroundTheme,
};
use ui::{
    App, Div, FontWeight, InteractiveElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, WeakEntity, Window, div, px,
};
use ui_tokens::ThemeMode;

use super::{edgeless_i18n::EdgelessStrings, update_editor_setting};
use crate::{
    DesktopFlexExt, DesktopPalette,
    settings_modal::{
        MODAL_ID,
        controls::{FocusStop, FocusStops, focus_stop},
    },
    workbench::DesktopShellView,
};

pub(super) const STROKE_SHORT_PALETTES: [PaletteSwatch; 9] = [
    PaletteSwatch::themed("Black", "#000000", "#ffffff"),
    PaletteSwatch::single("Grey", "#929292"),
    PaletteSwatch::single("Red", "#fb7081"),
    PaletteSwatch::single("Orange", "#ff8c38"),
    PaletteSwatch::single("Yellow", "#fcd34d"),
    PaletteSwatch::single("Green", "#3cbc36"),
    PaletteSwatch::single("Blue", "#84cfff"),
    PaletteSwatch::single("Purple", "#6e52df"),
    PaletteSwatch::single("Magenta", "#e96cab"),
];

pub(super) const FRAME_FILL_PALETTES: [PaletteSwatch; 10] = [
    PaletteSwatch::single("Transparent", "transparent"),
    PaletteSwatch::single("LightRed", "#fce5e6"),
    PaletteSwatch::single("LightOrange", "#ffebd5"),
    PaletteSwatch::single("LightYellow", "#fffbd5"),
    PaletteSwatch::single("LightGreen", "#f1fdf4"),
    PaletteSwatch::single("LightBlue", "#e6f5ff"),
    PaletteSwatch::themed("LightPurple", "#ede9ff", "#d7cdff"),
    PaletteSwatch::single("LightMagenta", "#ffecf6"),
    PaletteSwatch::single("LightGrey", "#e6e6e6"),
    PaletteSwatch::themed("White", "#ffffff", "#000000"),
];

pub(super) const SHAPE_FILL_PALETTES: [PaletteSwatch; 12] = [
    PaletteSwatch::single("Transparent", "transparent"),
    PaletteSwatch::single("Yellow", "#fcd34d"),
    PaletteSwatch::single("LightRed", "#fce5e6"),
    PaletteSwatch::single("LightOrange", "#ffebd5"),
    PaletteSwatch::single("LightYellow", "#fffbd5"),
    PaletteSwatch::single("LightGreen", "#f1fdf4"),
    PaletteSwatch::single("LightBlue", "#e6f5ff"),
    PaletteSwatch::themed("LightPurple", "#ede9ff", "#d7cdff"),
    PaletteSwatch::single("LightMagenta", "#ffecf6"),
    PaletteSwatch::single("LightGrey", "#e6e6e6"),
    PaletteSwatch::themed("White", "#ffffff", "#000000"),
    PaletteSwatch::themed("Black", "#000000", "#ffffff"),
];

pub(super) const SHAPE_TEXT_SHORT_PALETTES: [PaletteSwatch; 10] = [
    PaletteSwatch::single("Black", "#000000"),
    PaletteSwatch::single("White", "#ffffff"),
    PaletteSwatch::single("Grey", "#929292"),
    PaletteSwatch::single("Red", "#fb7081"),
    PaletteSwatch::single("Orange", "#ff8c38"),
    PaletteSwatch::single("Yellow", "#fcd34d"),
    PaletteSwatch::single("Green", "#3cbc36"),
    PaletteSwatch::single("Blue", "#84cfff"),
    PaletteSwatch::single("Purple", "#6e52df"),
    PaletteSwatch::single("Magenta", "#e96cab"),
];

pub(super) const TEXT_FONTS: [(&str, &str, FontFamily); 7] = [
    ("inter", "Inter", FontFamily::Inter),
    ("poppins", "Poppins", FontFamily::Poppins),
    ("satoshi", "Satoshi", FontFamily::Satoshi),
    ("kalam", "Kalam", FontFamily::Kalam),
    ("lora", "Lora", FontFamily::Lora),
    ("bebas_neue", "BebasNeue", FontFamily::BebasNeue),
    ("orelega_one", "OrelegaOne", FontFamily::OrelegaOne),
];

pub(super) const SHAPE_FONT_SIZES: [(&str, &str, f64); 6] = [
    ("16", "16px", 16.0),
    ("20", "20px", 20.0),
    ("24", "24px", 24.0),
    ("32", "32px", 32.0),
    ("40", "40px", 40.0),
    ("64", "64px", 64.0),
];

pub(super) fn font_style_opts(t: &EdgelessStrings) -> [(&'static str, &'static str, FontStyle); 2] {
    [
        ("normal", t.style_normal, FontStyle::Normal),
        ("italic", t.style_italic, FontStyle::Italic),
    ]
}

pub(super) fn font_weight_opts(
    t: &EdgelessStrings,
) -> [(&'static str, &'static str, EdgelessFontWeight); 5] {
    [
        ("300", t.weights[0], EdgelessFontWeight::Light),
        ("400", t.weights[1], EdgelessFontWeight::Regular),
        ("500", t.weights[2], EdgelessFontWeight::Medium),
        ("600", t.weights[3], EdgelessFontWeight::SemiBold),
        ("700", t.weights[4], EdgelessFontWeight::Bold),
    ]
}

pub(super) fn text_align_opts(t: &EdgelessStrings) -> [(&'static str, &'static str, TextAlign); 3] {
    [
        ("left", t.align_left, TextAlign::Left),
        ("center", t.align_center, TextAlign::Center),
        ("right", t.align_right, TextAlign::Right),
    ]
}

/// Captures the first focusable control of a settings card so activating its `Reset` button
/// (which becomes disabled on reset) moves focus cleanly into that card.
#[derive(Clone, Default)]
pub(super) struct CardFocusAnchor(Rc<RefCell<Option<FocusStop>>>);

impl CardFocusAnchor {
    pub(super) fn record(&self, stop: &FocusStop) {
        let mut slot = self.0.borrow_mut();
        if slot.is_none() {
            *slot = Some(stop.clone());
        }
    }

    pub(super) fn focus(&self, window: &mut Window, app: &mut App) {
        if let Some(target) = self.0.borrow().as_ref() {
            target.reveal(window);
            window.focus(&target.handle, app);
            window.refresh();
        }
    }
}

pub(super) fn color_matches_swatch(color: &EdgelessColor, swatch: PaletteSwatch) -> bool {
    *color == EdgelessColor::from(swatch.to_color_value())
}

pub(super) fn playground_theme(mode: ThemeMode) -> PlaygroundTheme {
    match mode {
        ThemeMode::Light => PlaygroundTheme::Light,
        ThemeMode::Dark => PlaygroundTheme::Dark,
    }
}

fn is_activate_key(event: &ui::KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "enter" | "space")
        && !event.keystroke.modifiers.modified()
}

fn radio_nav_index(key: &str, selected_idx: usize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match key {
        "left" | "up" => Some((selected_idx + len - 1) % len),
        "right" | "down" => Some((selected_idx + 1) % len),
        "home" => Some(0),
        "end" => Some(len - 1),
        _ => None,
    }
}

#[inline(always)]
fn child_snap(parent: &ui::SnapshotId, suffix: &str) -> ui::SnapshotId {
    ui::snap_id!("{}.{suffix}", ui::SharedString::from(parent.clone()))
}

#[inline(always)]
fn child_snap_lower(parent: &ui::SnapshotId, suffix: &str) -> ui::SnapshotId {
    ui::snap_id!(
        "{}.{}",
        ui::SharedString::from(parent.clone()),
        suffix.to_ascii_lowercase()
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn reset_button(
    id: &'static str,
    snap: ui::SnapshotId,
    label: &'static str,
    dirty: bool,
    fallback: CardFocusAnchor,
    palette: DesktopPalette,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    on_reset: impl Fn(&mut App) + 'static,
) -> Div {
    let mut btn = div()
        .id(id)
        .snapshot(snap, Some(MODAL_ID))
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
        let click_fallback = fallback.clone();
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
            .on_click(move |_, window, app| {
                on_reset(app);
                click_fallback.focus(window, app);
            })
            .on_key_down(move |event, window, app| {
                if !is_activate_key(event) {
                    return;
                }
                key_stop.reveal(window);
                key_reset(app);
                fallback.focus(window, app);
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
    preview: Div,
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
        .child(preview)
        .children(rows)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn swatch_strip(
    id: &'static str,
    snap: ui::SnapshotId,
    palettes: &[PaletteSwatch],
    current: &EdgelessColor,
    mode: ThemeMode,
    palette: DesktopPalette,
    shell: &WeakEntity<DesktopShellView>,
    anchor: Option<&CardFocusAnchor>,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    apply: impl Fn(&mut EdgelessDefaults, EdgelessColor) + Copy + 'static,
) -> Div {
    let theme = playground_theme(mode);
    let selected_idx = palettes
        .iter()
        .position(|s| color_matches_swatch(current, *s))
        .unwrap_or(0);
    let stop = focus_stop(id, stops, window, app);
    if let Some(a) = anchor {
        a.record(&stop);
    }
    let group_focus = stop.handle.clone();
    let group_focused = group_focus.is_focused(window);
    let keyboard_focus = group_focused && window.last_input_was_keyboard();
    let key_stop = stop.clone();
    let key_weak = shell.clone();
    let colors: Rc<Vec<EdgelessColor>> = Rc::new(
        palettes
            .iter()
            .map(|s| EdgelessColor::from(s.to_color_value()))
            .collect(),
    );
    let mut row = div()
        .id(id)
        .snapshot(snap.clone(), Some(MODAL_ID))
        .snapshot_focused(group_focused)
        .track_focus(&group_focus)
        .p(px(2.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if keyboard_focus {
            palette.accent
        } else {
            ui::transparent_black()
        })
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .on_key_down(move |event, window, app| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let Some(next_idx) =
                radio_nav_index(event.keystroke.key.as_str(), selected_idx, colors.len())
            else {
                return;
            };
            key_stop.reveal(window);
            let next = colors[next_idx].clone();
            update_editor_setting(&key_weak, app, move |state| {
                apply(&mut state.editor_settings.edgeless_defaults, next);
            });
            window.prevent_default();
            app.stop_propagation();
        })
        .child(stop.probe());
    for (idx, swatch) in palettes.iter().enumerate() {
        let selected = color_matches_swatch(current, *swatch);
        let down_focus = group_focus.clone();
        let weak = shell.clone();
        let target_color = EdgelessColor::from(swatch.to_color_value());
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
            .id((id, idx))
            .snapshot(child_snap_lower(&snap, swatch.key), Some(MODAL_ID))
            .snapshot_text(swatch.key)
            .size(px(24.0))
            .rounded(px(12.0))
            .flex()
            .items_center()
            .justify_center()
            .border_2()
            .border_color(if selected {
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
            .child(dot);
        row = row.child(chip);
    }
    div().child(row)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn choice_pills_with<T: Copy + PartialEq + 'static>(
    id: &'static str,
    snap: ui::SnapshotId,
    options: &[(&'static str, &'static str, T)],
    current: T,
    disabled: bool,
    palette: DesktopPalette,
    anchor: Option<&CardFocusAnchor>,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    on_select: impl Fn(T, &mut App) + 'static,
) -> Div {
    let on_select: Rc<dyn Fn(T, &mut App)> = Rc::new(on_select);
    let selected_idx = options
        .iter()
        .position(|(_, _, v)| *v == current)
        .unwrap_or(0);
    let mut row = div()
        .id(id)
        .snapshot(snap.clone(), Some(MODAL_ID))
        .p(px(2.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(ui::transparent_black())
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(4.0));
    let mut group_focus = None;
    if !disabled {
        let stop = focus_stop(id, stops, window, app);
        if let Some(a) = anchor {
            a.record(&stop);
        }
        let focus = stop.handle.clone();
        let focused = focus.is_focused(window);
        let keyboard_focus = focused && window.last_input_was_keyboard();
        let key_stop = stop.clone();
        let key_select = on_select.clone();
        let values: Rc<Vec<T>> = Rc::new(options.iter().map(|(_, _, v)| *v).collect());
        row = row
            .snapshot_focused(focused)
            .track_focus(&focus)
            .border_color(if keyboard_focus {
                palette.accent
            } else {
                ui::transparent_black()
            })
            .on_key_down(move |event, window, app| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(next_idx) =
                    radio_nav_index(event.keystroke.key.as_str(), selected_idx, values.len())
                else {
                    return;
                };
                key_stop.reveal(window);
                key_select(values[next_idx], app);
                window.prevent_default();
                app.stop_propagation();
            })
            .child(stop.probe());
        group_focus = Some(focus);
    }
    for (idx, &(key, label, value)) in options.iter().enumerate() {
        let selected = current == value;
        let mut pill = div()
            .id((id, idx))
            .snapshot(child_snap(&snap, key), Some(MODAL_ID))
            .snapshot_text(label)
            .h(px(26.0))
            .px(px(9.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(if selected {
                palette.accent
            } else {
                palette.border
            })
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
            pill = pill.opacity(0.45);
        } else {
            let down_focus = group_focus.clone();
            let click_select = on_select.clone();
            pill = pill
                .cursor_pointer()
                .hover(move |s| s.bg(palette.hover_overlay))
                .on_mouse_down(MouseButton::Left, move |_, window, app| {
                    if let Some(f) = &down_focus {
                        window.focus(f, app);
                    }
                })
                .on_click(move |_, _, app| click_select(value, app));
        }
        row = row.child(pill);
    }
    div().child(row)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn choice_pills<T: Copy + PartialEq + 'static>(
    id: &'static str,
    snap: ui::SnapshotId,
    options: &[(&'static str, &'static str, T)],
    current: T,
    disabled: bool,
    palette: DesktopPalette,
    shell: &WeakEntity<DesktopShellView>,
    anchor: Option<&CardFocusAnchor>,
    stops: &mut FocusStops,
    window: &mut Window,
    app: &mut App,
    apply: impl Fn(&mut EdgelessDefaults, T) + Copy + 'static,
) -> Div {
    let weak = shell.clone();
    choice_pills_with(
        id,
        snap,
        options,
        current,
        disabled,
        palette,
        anchor,
        stops,
        window,
        app,
        move |value, app| {
            update_editor_setting(&weak, app, move |state| {
                apply(&mut state.editor_settings.edgeless_defaults, value);
            });
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn line_width_pills(
    id: &'static str,
    snap: ui::SnapshotId,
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
        id, snap, &options, current, disabled, palette, shell, None, stops, window, app, apply,
    )
}

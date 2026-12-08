use std::collections::BTreeSet;

use affine_store::directory::DocMode;
use blocksuite_editor::edgeless::{
    EdgelessColor, EdgelessDefaults, EdgelessTool,
    defaults::{FontFamily, FontStyle, FontWeight, LineWidth, NoteShadow, StrokeStyle, TextAlign},
};
use blocksuite_playground_doc::read::{
    BlockContent, ConnectorMode, MindmapLayoutType, MindmapStyle, PageSnapshot,
};
use serde_json::{Value, json};
use ui::{
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput,
    ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, point, px,
};
use ui_tokens::ThemeMode;

use super::edgeless_i18n::{EN, edgeless_strings_for};
use crate::{
    DesktopAppState,
    settings_modal::{Page, tests::Session},
    workbench::{DesktopShellView, editor_prefs},
};

#[test]
fn edgeless_i18n_covers_9_languages_without_html_entities() {
    let source = include_str!("edgeless_i18n.rs");
    let entities = ["#", "amp;", "lt;", "gt;", "quot;", "apos;"].map(|tail| format!("&{tail}"));
    for entity in &entities {
        assert!(!source.contains(entity.as_str()), "found {entity}");
    }
    let translated = [
        ("en", false),
        ("zh-Hans", true),
        ("zh-Hant", true),
        ("ja", true),
        ("ko", true),
        ("fr", true),
        ("de", true),
        ("es", true),
        ("pt-BR", true),
    ];
    for (lang, expect_diff) in translated {
        let s = edgeless_strings_for(lang);
        assert!(!s.section_title.is_empty());
        assert!(!s.reset_all.is_empty());
        assert!(!s.note_title.is_empty());
        assert!(!s.text_title.is_empty());
        assert!(!s.frame_title.is_empty());
        assert!(!s.pen_title.is_empty());
        assert!(!s.mindmap_title.is_empty());
        assert!(s.corners.iter().all(|c| !c.is_empty()));
        assert!(s.shadows.iter().all(|c| !c.is_empty()));
        assert!(s.weights.iter().all(|c| !c.is_empty()));
        assert!(s.mindmap_styles.iter().all(|c| !c.is_empty()));
        if expect_diff {
            assert_ne!(s.reset_all, EN.reset_all, "untranslated reset_all: {lang}");
            assert_ne!(
                s.note_background, EN.note_background,
                "untranslated note_background: {lang}"
            );
            assert_ne!(
                s.mindmap_title, EN.mindmap_title,
                "untranslated mindmap_title: {lang}"
            );
            assert_ne!(s.corners[1], EN.corners[1], "untranslated corner: {lang}");
            assert_ne!(s.shadows[3], EN.shadows[3], "untranslated shadow: {lang}");
            assert_ne!(s.weights[4], EN.weights[4], "untranslated weight: {lang}");
        }
    }
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn edgeless_prefs_round_trip_and_corrupt_leaf_fallback() {
    let dir = std::env::temp_dir().join(format!("affine-edgeless-prefs-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("preferences.json");
    let _ = std::fs::remove_file(&path);

    let mut settings = crate::state::EditorSettings::default();
    editor_prefs::save_editor_settings_to(Some(&path), &settings);
    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read prefs")).expect("json");
    assert_eq!(raw["edgeless_defaults"], json!({}));

    settings.edgeless_defaults.note.background = EdgelessColor::themed("#004b7b", "#ceecff");
    settings.edgeless_defaults.note.edgeless.style.border_radius = 24.0;
    settings.edgeless_defaults.edgeless_text.font_family = FontFamily::Lora;
    settings.edgeless_defaults.edgeless_text.font_style = FontStyle::Italic;
    settings.edgeless_defaults.edgeless_text.font_weight = FontWeight::Bold;
    settings.edgeless_defaults.edgeless_text.text_align = TextAlign::Center;
    settings.edgeless_defaults.frame.background = EdgelessColor::themed("#d7cdff", "#ede9ff");
    settings.edgeless_defaults.brush.line_width = LineWidth::try_from(8.0).expect("width 8");
    settings.edgeless_defaults.mindmap.layout_type = MindmapLayoutType::Balance;
    settings.edgeless_defaults.mindmap.style = MindmapStyle::Three;

    editor_prefs::save_editor_settings_to(Some(&path), &settings);
    let loaded = editor_prefs::load_editor_settings_from(Some(&path));
    assert_eq!(loaded.edgeless_defaults, settings.edgeless_defaults);

    // Corrupt leaves fall back leaf-by-leaf while valid leaves survive.
    std::fs::write(
        &path,
        serde_json::to_string(&json!({
            "edgeless_defaults": {
                "affine:note": {
                    "background": { "dark": "#004b7b", "light": "#ceecff" },
                    "edgeless": { "style": { "borderRadius": 16, "shadowType": "invalid" } }
                },
                "brush": { "lineWidth": 999, "color": "#3cbc36" }
            }
        }))
        .expect("serialize"),
    )
    .expect("write corrupt prefs");
    let recovered = editor_prefs::load_editor_settings_from(Some(&path));
    assert_eq!(
        recovered.edgeless_defaults.note.background,
        EdgelessColor::themed("#004b7b", "#ceecff")
    );
    assert_eq!(
        recovered
            .edgeless_defaults
            .note
            .edgeless
            .style
            .border_radius,
        16.0
    );
    assert_eq!(
        recovered.edgeless_defaults.note.edgeless.style.shadow_type,
        NoteShadow::Box
    );
    assert_eq!(
        recovered.edgeless_defaults.brush.line_width,
        LineWidth::FOUR
    );
    assert_eq!(
        recovered.edgeless_defaults.brush.color,
        EdgelessColor::single("#3cbc36")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(not(target_family = "wasm"))]
fn scroll_settings(session: &Session, dy: f32) {
    let bounds = session.bounds("desktop.settings.scroll");
    let position = bounds.center();
    session
        .window
        .dispatch_input(PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::default(),
        }));
    session
        .window
        .dispatch_input(PlatformInput::Scroll(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        }));
    session.window.request_frame();
}

#[cfg(not(target_family = "wasm"))]
fn scroll_and_click(session: &Session, id: &str) {
    for _ in 0..8 {
        let visible = session.shell(|_, window, _| {
            let elements = &window.frame_snapshot().elements;
            let Some(scroll) = elements.get("desktop.settings.scroll") else {
                return false;
            };
            let Some(target) = elements.get(id) else {
                return false;
            };
            let top = scroll.bounds.y;
            let bottom = scroll.bounds.y + scroll.bounds.height;
            let cy = target.bounds.y + target.bounds.height * 0.5;
            cy > top + 4.0 && cy < bottom - 4.0
        });
        if visible {
            session.click(id);
            return;
        }
        scroll_settings(session, -260.0);
    }
    session.click(id);
}

#[cfg(not(target_family = "wasm"))]
fn collect_ids(snapshot: &PageSnapshot) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for node in snapshot.root.iter().flat_map(|r| r.walk()) {
        ids.insert(node.id.clone());
        if let BlockContent::Surface { elements, .. } = &node.content {
            ids.extend(elements.iter().map(|e| e.id.clone()));
        }
    }
    ids
}

#[cfg(not(target_family = "wasm"))]
fn element_props(snapshot: &PageSnapshot, id: &str) -> Option<Value> {
    for node in snapshot.root.iter().flat_map(|r| r.walk()) {
        if node.id == id {
            return Some(Value::Object(
                node.props
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ));
        }
        if let BlockContent::Surface { elements, .. } = &node.content
            && let Some(el) = elements.iter().find(|e| e.id == id)
        {
            return Some(Value::Object(
                el.props
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ));
        }
    }
    None
}

#[cfg(not(target_family = "wasm"))]
fn find_new_id(before: &BTreeSet<String>, snapshot: &PageSnapshot, model: &str) -> String {
    let after = collect_ids(snapshot);
    after
        .difference(before)
        .find(|id| {
            let Some(props) = element_props(snapshot, id) else {
                return false;
            };
            if props.get("type").and_then(Value::as_str) == Some(model) {
                return true;
            }
            snapshot
                .root
                .iter()
                .flat_map(|r| r.walk())
                .any(|n| n.id == **id && n.flavour == model)
        })
        .cloned()
        .unwrap_or_else(|| panic!("expected new {model} element"))
}

#[cfg(not(target_family = "wasm"))]
fn drag_canvas(session: &Session, from: (f32, f32), to: (f32, f32)) {
    let p0 = point(px(from.0), px(from.1));
    let p1 = point(px(to.0), px(to.1));
    session
        .window
        .dispatch_input(PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: p0,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        }));
    session
        .window
        .dispatch_input(PlatformInput::MouseMove(MouseMoveEvent {
            position: p1,
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        }));
    session
        .window
        .dispatch_input(PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: p1,
            modifiers: Modifiers::default(),
            click_count: 1,
        }));
    session.window.request_frame();
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn edgeless_settings_ui_persists_cold_reloads_and_drives_all_5_element_types() {
    let dir = std::env::temp_dir().join(format!("affine-edgeless-e2e-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let prefs_path = dir.join("preferences.json");
    let _ = std::fs::remove_file(&prefs_path);

    let session = Session::new(1280, 800, ThemeMode::Light);
    session.shell(|view, _, cx| {
        view.state.prefs_path = Some(prefs_path.clone());
        // Pre-populate non-exposed groups to verify Reset all preserves them.
        view.state
            .editor_settings
            .edgeless_defaults
            .shape_rect
            .fill_color = EdgelessColor::single("#123456");
        view.state.editor_settings.edgeless_defaults.connector.mode = ConnectorMode::Orthogonal;
        cx.notify();
    });
    session.window.request_frame();
    session.click(Page::Editor.id());

    // Ensure no placeholder controls and no forbidden snapshot prefix substrings exist.
    session.shell(|_, window, _| {
        for key in window.frame_snapshot().elements.keys() {
            assert!(
                !key.contains("edgeless_highlighter")
                    && !key.contains("edgeless_shape")
                    && !key.contains("edgeless_connector")
                    && !key.contains("edgeless.note.")
                    && !key.contains("edgeless.text.")
                    && !key.contains("edgeless.frame."),
                "unexpected control id: {key}"
            );
        }
    });

    // 1. Configure Note defaults.
    scroll_and_click(&session, "desktop.settings.editor.edgeless_note.bg.blue");
    scroll_and_click(&session, "desktop.settings.editor.edgeless_note.corners.24");
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_note.shadow.float",
    );
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_note.border.dash",
    );
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_note.border_size.8",
    );

    // 2. Configure Text defaults.
    scroll_and_click(&session, "desktop.settings.editor.edgeless_text.color.red");
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_text.font_family.lora",
    );
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_text.font_style.italic",
    );
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_text.font_weight.700",
    );
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_text.align.center",
    );

    // 3. Configure Frame defaults (dual-theme LightPurple).
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_frame.bg.lightpurple",
    );

    // 4. Configure Pen defaults.
    scroll_and_click(&session, "desktop.settings.editor.edgeless_pen.color.green");
    scroll_and_click(&session, "desktop.settings.editor.edgeless_pen.width.8");

    // 5. Configure Mind Map defaults.
    scroll_and_click(&session, "desktop.settings.editor.edgeless_mindmap.style.3");
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_mindmap.layout.radial",
    );

    let saved = session.shell(|view, _, _| view.state.editor_settings.edgeless_defaults.clone());
    assert_eq!(
        saved.note.background,
        EdgelessColor::themed("#004b7b", "#ceecff")
    );
    assert_eq!(saved.note.edgeless.style.border_radius, 24.0);
    assert_eq!(saved.note.edgeless.style.shadow_type, NoteShadow::Float);
    assert_eq!(saved.note.edgeless.style.border_style, StrokeStyle::Dash);
    assert_eq!(saved.note.edgeless.style.border_size, 8.0);
    assert_eq!(saved.edgeless_text.color, EdgelessColor::single("#fb7081"));
    assert_eq!(saved.edgeless_text.font_family, FontFamily::Lora);
    assert_eq!(saved.edgeless_text.font_style, FontStyle::Italic);
    assert_eq!(saved.edgeless_text.font_weight, FontWeight::Bold);
    assert_eq!(saved.edgeless_text.text_align, TextAlign::Center);
    assert_eq!(
        saved.frame.background,
        EdgelessColor::themed("#d7cdff", "#ede9ff")
    );
    assert_eq!(saved.brush.color, EdgelessColor::single("#3cbc36"));
    assert_eq!(saved.brush.line_width.get(), 8.0);
    assert_eq!(saved.mindmap.style, MindmapStyle::Three);
    assert_eq!(saved.mindmap.layout_type, MindmapLayoutType::Balance);

    // Cold reload into a fresh shell with an Edgeless document mounted.
    let mut reloaded_state = DesktopAppState::seed_showcase(ThemeMode::Light, "2026-12-08");
    reloaded_state.bind_prefs_path(prefs_path.clone());
    assert_eq!(reloaded_state.editor_settings.edgeless_defaults, saved);

    let cold = Session::new(1280, 800, ThemeMode::Light);
    let doc_id = cold.shell(|view, _, cx| {
        view.state.bind_prefs_path(prefs_path.clone());
        view.state.modal = None;
        let id = view.state.create_new_doc(DocMode::Edgeless);
        view.state.open_doc_in_active_pane(&id);
        cx.notify();
        id
    });
    let _ = doc_id;
    // Single frame mount must immediately carry persisted edgeless_defaults into PlaygroundView.
    cold.window.request_frame();

    let active_editor = |shell: &DesktopShellView| {
        shell
            .editor_host()
            .pane_entity(shell.state.split.active().id)
            .expect("mounted edgeless editor")
    };

    cold.shell(|view, _, cx| {
        let editor = active_editor(view);
        assert_eq!(editor.read(cx).edgeless_defaults(), &saved);
    });

    let canvas_origin = cold.shell(|_, window, _| {
        let rect = window
            .frame_snapshot()
            .elements
            .get("edgeless.viewport")
            .expect("edgeless.viewport")
            .bounds;
        (rect.x, rect.y)
    });

    let current_snap = || {
        cold.shell(|view, _, cx| {
            active_editor(view)
                .read(cx)
                .page_snapshot()
                .expect("snapshot")
                .clone()
        })
    };

    // Create Note
    let before = collect_ids(&current_snap());
    cold.shell(|view, window, cx| {
        active_editor(view).update(cx, |v, cx| {
            v.edgeless_select_tool(EdgelessTool::Note, window, cx);
        });
    });
    drag_canvas(
        &cold,
        (canvas_origin.0 + 180.0, canvas_origin.1 + 160.0),
        (canvas_origin.0 + 182.0, canvas_origin.1 + 162.0),
    );
    let snap = current_snap();
    let note_id = find_new_id(&before, &snap, "affine:note");
    let note_props = element_props(&snap, &note_id).expect("note props");
    assert_eq!(
        note_props["prop:background"],
        json!({ "dark": "#004b7b", "light": "#ceecff" })
    );
    assert_eq!(
        note_props
            .pointer("/prop:edgeless/style/borderRadius")
            .and_then(Value::as_f64),
        Some(24.0)
    );
    assert_eq!(
        note_props.pointer("/prop:edgeless/style/shadowType"),
        Some(&json!("--affine-note-shadow-float"))
    );
    assert_eq!(
        note_props.pointer("/prop:edgeless/style/borderStyle"),
        Some(&json!("dash"))
    );
    assert_eq!(
        note_props
            .pointer("/prop:edgeless/style/borderSize")
            .and_then(Value::as_f64),
        Some(8.0)
    );

    // Create EdgelessText
    let before = collect_ids(&snap);
    cold.shell(|view, window, cx| {
        active_editor(view).update(cx, |v, cx| {
            v.edgeless_select_tool(EdgelessTool::Text, window, cx);
        });
    });
    drag_canvas(
        &cold,
        (canvas_origin.0 + 360.0, canvas_origin.1 + 160.0),
        (canvas_origin.0 + 362.0, canvas_origin.1 + 162.0),
    );
    let snap = current_snap();
    let text_id = find_new_id(&before, &snap, "affine:edgeless-text");
    let text_props = element_props(&snap, &text_id).expect("edgeless-text props");
    assert_eq!(text_props["prop:color"], json!("#fb7081"));
    assert_eq!(
        text_props["prop:fontFamily"],
        json!("blocksuite:surface:Lora")
    );
    assert_eq!(text_props["prop:fontStyle"], json!("italic"));
    assert_eq!(text_props["prop:fontWeight"], json!("700"));
    assert_eq!(text_props["prop:textAlign"], json!("center"));

    // Create Frame
    let before = collect_ids(&snap);
    cold.shell(|view, window, cx| {
        active_editor(view).update(cx, |v, cx| {
            v.edgeless_select_tool(EdgelessTool::Frame, window, cx);
        });
    });
    drag_canvas(
        &cold,
        (canvas_origin.0 + 180.0, canvas_origin.1 + 300.0),
        (canvas_origin.0 + 340.0, canvas_origin.1 + 420.0),
    );
    let snap = current_snap();
    let frame_id = find_new_id(&before, &snap, "affine:frame");
    let frame_props = element_props(&snap, &frame_id).expect("frame props");
    assert_eq!(
        frame_props["prop:background"],
        json!({ "dark": "#d7cdff", "light": "#ede9ff" })
    );

    // Create Pen (Brush)
    let before = collect_ids(&snap);
    cold.shell(|view, window, cx| {
        active_editor(view).update(cx, |v, cx| {
            v.edgeless_select_tool(EdgelessTool::Brush, window, cx);
        });
    });
    drag_canvas(
        &cold,
        (canvas_origin.0 + 440.0, canvas_origin.1 + 300.0),
        (canvas_origin.0 + 540.0, canvas_origin.1 + 360.0),
    );
    let snap = current_snap();
    let brush_id = find_new_id(&before, &snap, "brush");
    let brush_props = element_props(&snap, &brush_id).expect("brush props");
    assert_eq!(brush_props["color"], json!("#3cbc36"));
    assert_eq!(brush_props["lineWidth"].as_f64(), Some(8.0));

    // Create Mind Map (clear previous Brush selection so its toolbar does not intercept the press)
    let before = collect_ids(&snap);
    cold.shell(|view, window, cx| {
        active_editor(view).update(cx, |v, cx| {
            v.edgeless_set_selection(std::iter::empty::<String>(), cx);
            let style = v.edgeless_defaults().mindmap.style;
            v.edgeless_select_tool(EdgelessTool::Mindmap(style), window, cx);
        });
    });
    cold.window.request_frame();
    drag_canvas(
        &cold,
        (canvas_origin.0 + 220.0, canvas_origin.1 + 520.0),
        (canvas_origin.0 + 222.0, canvas_origin.1 + 522.0),
    );
    let snap = current_snap();
    let mindmap_id = find_new_id(&before, &snap, "mindmap");
    let mindmap_props = element_props(&snap, &mindmap_id).expect("mindmap props");
    assert_eq!(mindmap_props["style"].as_f64(), Some(3.0));
    assert_eq!(mindmap_props["layoutType"].as_f64(), Some(2.0));

    // Verify per-group reset and Reset all preserve non-exposed groups (shape_rect, connector).
    scroll_settings(&session, 1600.0);
    scroll_and_click(&session, "desktop.settings.editor.edgeless_note.reset");
    session.shell(|view, _, _| {
        assert_eq!(
            view.state.editor_settings.edgeless_defaults.note,
            EdgelessDefaults::default().note
        );
        assert_eq!(
            view.state.editor_settings.edgeless_defaults.mindmap.style,
            MindmapStyle::Three
        );
    });
    scroll_settings(&session, 1600.0);
    scroll_and_click(
        &session,
        "desktop.settings.editor.edgeless_defaults.reset_all",
    );
    session.shell(|view, _, _| {
        let d = &view.state.editor_settings.edgeless_defaults;
        let base = EdgelessDefaults::default();
        assert_eq!(d.note, base.note);
        assert_eq!(d.edgeless_text, base.edgeless_text);
        assert_eq!(d.frame, base.frame);
        assert_eq!(d.brush, base.brush);
        assert_eq!(d.mindmap, base.mindmap);
        assert_eq!(
            d.shape_rect.fill_color,
            EdgelessColor::single("#123456"),
            "Reset all must preserve non-exposed shape defaults"
        );
        assert_eq!(
            d.connector.mode,
            ConnectorMode::Orthogonal,
            "Reset all must preserve non-exposed connector defaults"
        );
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn edgeless_controls_keyboard_activation_skips_disabled_and_passes_frame_audit() {
    let session = Session::new(1280, 800, ThemeMode::Light);
    session.click(Page::Editor.id());

    // Audit scrolled Edgeless settings frames for zero layout/clipping violations.
    for dy in [-560.0_f32, -640.0] {
        scroll_settings(&session, dy);
        session.shell(|_, window, _| {
            let violations: Vec<_> = ui::audit_frame_snapshot(window.frame_snapshot())
                .into_iter()
                .filter(|v| v.element_id.starts_with("desktop.settings."))
                .collect();
            assert_eq!(violations, Vec::new(), "frame audit failed at dy={dy}");
        });
    }

    // Tab traversal must skip disabled Reset buttons and disabled Note border_size pills.
    scroll_settings(&session, 1600.0);
    let mut visited = BTreeSet::new();
    for _ in 0..140 {
        assert!(session.press_key("tab"));
        let focused_id = session.shell(|_, window, _| {
            window
                .frame_snapshot()
                .elements
                .iter()
                .find(|(_, el)| el.focused)
                .map(|(id, _)| id.clone())
        });
        if let Some(id) = focused_id {
            assert!(
                id != "desktop.settings.editor.edgeless_defaults.reset_all"
                    && id != "desktop.settings.editor.edgeless_note.reset"
                    && !id.starts_with("desktop.settings.editor.edgeless_note.border_size."),
                "disabled control must not receive Tab focus: {id}"
            );
            if id == "desktop.settings.editor.edgeless_note.bg.blue" {
                assert!(session.press_key("enter"));
                session.shell(|view, _, _| {
                    assert_eq!(
                        view.state.editor_settings.edgeless_defaults.note.background,
                        EdgelessColor::themed("#004b7b", "#ceecff")
                    );
                });
                break;
            }
            visited.insert(id);
        }
    }
    assert!(
        session.shell(|view, _, _| {
            view.state.editor_settings.edgeless_defaults.note.background
                == EdgelessColor::themed("#004b7b", "#ceecff")
        }),
        "Enter on focused Note background swatch must apply color"
    );

    // Tab to Note Border Solid and activate with Space.
    for _ in 0..40 {
        assert!(session.press_key("tab"));
        let on_solid = session.shell(|_, window, _| {
            window
                .frame_snapshot()
                .elements
                .get("desktop.settings.editor.edgeless_note.border.solid")
                .is_some_and(|el| el.focused)
        });
        if on_solid {
            assert!(session.press_key("space"));
            break;
        }
    }
    session.shell(|view, _, _| {
        assert_eq!(
            view.state
                .editor_settings
                .edgeless_defaults
                .note
                .edgeless
                .style
                .border_style,
            StrokeStyle::Solid
        );
    });

    // Now Note Reset is dirty and focusable: Shift-Tab back to it and press Enter to reset Note.
    let mut reset_triggered = false;
    let mut seen_back = Vec::new();
    for _ in 0..40 {
        assert!(session.press_key("shift-tab"));
        let focused = session.shell(|_, window, _| {
            window
                .frame_snapshot()
                .elements
                .iter()
                .find(|(_, el)| el.focused)
                .map(|(id, _)| id.clone())
        });
        seen_back.push(focused.clone());
        if focused.as_deref() == Some("desktop.settings.editor.edgeless_note.reset") {
            assert!(session.press_key("enter"));
            reset_triggered = true;
            break;
        }
    }
    assert!(
        reset_triggered,
        "dirty Note reset button must be reachable via keyboard; seen={seen_back:?}"
    );
    session.shell(|view, _, _| {
        assert_eq!(
            view.state.editor_settings.edgeless_defaults.note,
            EdgelessDefaults::default().note
        );
    });
}

#[cfg(not(target_family = "wasm"))]
#[test]
#[ignore]
fn capture_edgeless_settings_screenshots() {
    let out_dir = std::env::var("EDGELESS_SETTINGS_SHOT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("edgeless-settings-shots"));
    std::fs::create_dir_all(&out_dir).expect("create shot dir");

    for (theme, tag) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let session = Session::new(1280, 800, theme);
        session.click(Page::Editor.id());
        scroll_settings(&session, -560.0);
        session.shell(|_, window, _| {
            window
                .render_to_image()
                .expect("render top")
                .save(out_dir.join(format!("edgeless-settings-top-{tag}.png")))
                .expect("save top");
        });
        scroll_settings(&session, -640.0);
        session.shell(|_, window, _| {
            window
                .render_to_image()
                .expect("render bottom")
                .save(out_dir.join(format!("edgeless-settings-bottom-{tag}.png")))
                .expect("save bottom");
        });
    }
}

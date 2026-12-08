//! Editor actions of contributions and the panel that an action anchors at the editor.

use std::rc::Rc;

use playground::PlaygroundView;
use playground::{HostAction, HostActionEvent, HostActionHandler, HostActionSurface, HostActions};
use ui::{
    AnyElement, AnyView, App, Bounds, Context, Entity, FocusHandle, KeyDownEvent, Pixels,
    WeakEntity, Window, div, prelude::*, px,
};

use super::{DocScope, EditorHandle, ShellEditors};
use crate::{DesktopShellView, split_view::PaneId};

/// The gap between the anchor and the panel, and the least distance of the panel from the
/// window edges.
const PANEL_GAP: f32 = 8.0;
const PANEL_MARGIN: f32 = 16.0;

/// An action on the editor surfaces of each document pane. The shell shows it where the
/// surface flags ask for it, and only on a page that the action can edit.
#[derive(Clone)]
pub struct EditorAction {
    /// `id` starts with [`super::CONTRIBUTED_ID_PREFIX`].
    pub action: HostAction,
    /// A button at the start of the formatting toolbar over selected text.
    pub format_toolbar: bool,
    /// A Slash menu row before the built-in rows.
    pub slash_menu: bool,
    /// An unmodified `Space` at the caret of an empty paragraph, when no input method composes.
    /// The first action that asks for it gets it.
    pub empty_paragraph: bool,
    /// Runs when the user starts the action. A returned view shows in a panel anchored at the
    /// selection until the user presses outside it or `Escape`, the pane shows another
    /// document, a modal of the shell opens, or [`PanelHandle::close`] runs. `Escape` and
    /// [`PanelHandle::close`] give the focus back to the editor.
    pub run: Rc<dyn Fn(&EditorActionEvent, &mut App) -> Option<AnyView>>,
}

/// An editor action that the user started.
pub struct EditorActionEvent {
    pub id: &'static str,
    pub surface: HostActionSurface,
    /// The editor of the page that the user started the action on.
    pub editor: EditorHandle,
    /// The selection or caret box in window coordinates.
    pub anchor: Bounds<Pixels>,
    /// Closes the panel of this start of the action.
    pub panel: PanelHandle,
}

/// Closes the anchored panel of one start of an editor action.
#[derive(Clone)]
pub struct PanelHandle {
    shell: WeakEntity<DesktopShellView>,
    id: u64,
}

impl PanelHandle {
    pub fn close(&self, cx: &mut App) {
        let id = self.id;
        let _ = self.shell.update(cx, |shell, cx| {
            let pane = (shell.contributions.panel.as_ref()).map(|panel| panel.pane_id);
            if shell.close_anchored_panel(id, cx) {
                // The next render, which has the window, focuses the editor.
                shell.contributions.refocus = pane;
            }
        });
    }

    pub fn is_open(&self, cx: &App) -> bool {
        self.shell.upgrade().is_some_and(|shell| {
            (shell.read(cx).contributions.panel.as_ref()).is_some_and(|panel| panel.id == self.id)
        })
    }
}

pub(crate) struct AnchoredPanel {
    id: u64,
    pub(super) pane_id: PaneId,
    pub(super) scope: DocScope,
    anchor: Bounds<Pixels>,
    view: AnyView,
    /// Holds the focus of the views inside the panel.
    focus: FocusHandle,
}

impl DesktopShellView {
    /// Record the editor that `pane_id` shows, and give it the editor actions once for each
    /// editor and each set of actions.
    pub(crate) fn connect_editor_actions(&mut self, pane_id: PaneId, cx: &mut Context<Self>) {
        let shown = self.live_pane(pane_id);
        let editor = shown.as_ref().and_then(|pane| pane.editor.upgrade());
        let mut live = self.contributions.live.borrow_mut();
        match shown {
            Some(pane) => live.panes.insert(pane_id, pane),
            None => live.panes.remove(&pane_id),
        };
        drop(live);
        self.close_stale_panel();
        let Some(editor) = editor else {
            return;
        };
        let editor_id = editor.entity_id();
        let contributions = &mut self.contributions;
        let bound = (editor_id, contributions.actions_revision);
        if contributions.actions.is_empty() || contributions.bound.get(&pane_id) == Some(&bound) {
            return;
        }
        contributions.bound.insert(pane_id, bound);
        let actions = &contributions.actions;
        let shown = |surface: fn(&EditorAction) -> bool| {
            (actions.iter().filter(|action| surface(action)))
                .map(|action| action.action)
                .collect::<Vec<_>>()
        };
        let host_actions = HostActions {
            format_toolbar: shown(|action| action.format_toolbar),
            slash_menu: shown(|action| action.slash_menu),
            empty_paragraph: shown(|action| action.empty_paragraph).first().copied(),
        };
        let shell = cx.weak_entity();
        let handler: HostActionHandler = Rc::new(move |event, cx| {
            run_editor_action(&shell, pane_id, event, cx);
        });
        editor.update(cx, |view, _| {
            view.set_host_actions(host_actions, Some(handler))
        });
    }

    /// Close the panel `id`. Returns whether it was open.
    pub(crate) fn close_anchored_panel(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let open = (self.contributions.panel.as_ref()).is_some_and(|panel| panel.id == id);
        if open {
            self.contributions.panel = None;
            cx.notify();
        }
        open
    }

    /// Close the panel when its pane no longer shows its document or a modal of the shell is
    /// open.
    pub(crate) fn close_stale_panel(&mut self) {
        let shown = (self.contributions.panel.as_ref()).is_some_and(|panel| {
            (self.contributions.live.borrow().panes.get(&panel.pane_id))
                .is_some_and(|pane| pane.scope == panel.scope)
        });
        if !shown || self.has_blocking_modal() {
            self.contributions.panel = None;
        }
    }

    /// Take an `Escape` for the open panel while the focus is outside it: close the panel and
    /// focus its editor again, which keeps its selection. An editor that composes keeps the
    /// key, and a focus inside the panel gets it first.
    pub(crate) fn take_panel_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(panel) = self.contributions.panel.as_ref() else {
            return false;
        };
        if panel.focus.contains_focused(window, cx) {
            return false;
        }
        let editor = self.editor_host.pane_entity(panel.pane_id);
        if editor.as_ref().is_some_and(|editor| {
            (editor.read(cx).editor_selection(cx)).is_some_and(|s| s.composing)
        }) {
            return false;
        }
        self.close_panel_to_editor(window, cx);
        true
    }

    /// Close the panel and focus its editor again.
    fn close_panel_to_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self.contributions.panel.take().map(|panel| panel.pane_id);
        if let Some(editor) = pane.and_then(|pane| self.editor_host.pane_entity(pane)) {
            focus_editor(&editor, window, cx);
        }
        cx.notify();
    }
}

/// Focus `editor` on the text selection or the block selection that it keeps.
fn focus_editor(editor: &Entity<PlaygroundView>, window: &mut Window, cx: &mut App) {
    editor.update(cx, |view, cx| match view.document_selection().cloned() {
        Some(selection) => view.select_document_range(selection, window, cx),
        None => view.focus_editor(window, cx),
    });
}

/// Run the editor action of `event` outside every shell update, so the action can read and
/// edit through its handle, then show the panel that it returns.
fn run_editor_action(
    shell: &WeakEntity<DesktopShellView>,
    pane_id: PaneId,
    event: HostActionEvent,
    cx: &mut App,
) {
    let Some(entity) = shell.upgrade() else {
        return;
    };
    let prepared = entity.update(cx, |view, _| {
        let contributions = &mut view.contributions;
        let action = (contributions.actions.iter()).find(|action| action.action.id == event.id)?;
        let run = action.run.clone();
        contributions.panel_ids += 1;
        let editors = ShellEditors::new(shell.clone(), contributions.live.clone());
        Some((run, editors, contributions.panel_ids))
    });
    let Some((run, editors, id)) = prepared else {
        return;
    };
    let Some(editor) = editors.pane(pane_id, cx) else {
        return;
    };
    if editor.scope().doc_id != event.page_id {
        return;
    }
    let started = EditorActionEvent {
        id: event.id,
        surface: event.surface,
        editor,
        anchor: event.anchor,
        panel: PanelHandle {
            shell: shell.clone(),
            id,
        },
    };
    let Some(view) = run(&started, cx) else {
        return;
    };
    entity.update(cx, |shell, cx| {
        shell.contributions.panel = Some(AnchoredPanel {
            id,
            pane_id,
            scope: started.editor.scope().clone(),
            anchor: started.anchor,
            view,
            focus: cx.focus_handle(),
        });
        cx.notify();
    });
}

/// The anchored panel of an editor action, inside the window: below the anchor, or above it
/// when the window has less room below than above, and toward the start edge when the anchor
/// is in the end half of the window.
pub(crate) fn render_anchored_panel(
    shell: &mut DesktopShellView,
    (vp_w, vp_h): (f32, f32),
    window: &mut Window,
    cx: &mut Context<DesktopShellView>,
) -> Option<AnyElement> {
    if let Some(pane) = shell.contributions.refocus.take()
        && let Some(editor) = shell.editor_host.pane_entity(pane)
    {
        focus_editor(&editor, window, cx);
    }
    let panel = shell.contributions.panel.as_ref()?;
    let id = panel.id;
    let anchor = panel.anchor;
    let anchor_top = f32::from(anchor.origin.y);
    let anchor_bottom = anchor_top + f32::from(anchor.size.height);
    let anchor_start = f32::from(anchor.origin.x);
    let anchor_end = anchor_start + f32::from(anchor.size.width);
    let clamp =
        |value: f32, size: f32| value.clamp(PANEL_MARGIN, (size - PANEL_MARGIN).max(PANEL_MARGIN));
    let el = div()
        .id("desktop.anchored_panel")
        .absolute()
        .occlude()
        .snapshot("desktop.anchored_panel", Some("desktop.shell.root"))
        .track_focus(&panel.focus)
        .on_mouse_down_out(cx.listener(move |shell, _, _, cx| {
            shell.close_anchored_panel(id, cx);
        }))
        // An `Escape` that no view inside the panel took closes it.
        .on_key_down(cx.listener(|shell, event: &KeyDownEvent, window, cx| {
            let keystroke = &event.keystroke;
            if keystroke.key == "escape" && keystroke.modifiers.number_of_modifiers() == 0 {
                shell.close_panel_to_editor(window, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        }))
        .child(panel.view.clone());
    let el = if anchor_start <= vp_w / 2.0 {
        el.left(px(clamp(anchor_start, vp_w)))
    } else {
        el.right(px(clamp(vp_w - anchor_end, vp_w)))
    };
    let el = if vp_h - anchor_bottom >= anchor_top {
        el.top(px(clamp(anchor_bottom + PANEL_GAP, vp_h)))
    } else {
        el.bottom(px(clamp(vp_h - anchor_top + PANEL_GAP, vp_h)))
    };
    Some(el.into_any_element())
}

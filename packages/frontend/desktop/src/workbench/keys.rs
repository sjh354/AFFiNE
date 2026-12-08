//! Header and workbench key-down routing for `DesktopShellView`.

use ui::{Context, Window};

use super::DesktopShellView;

impl DesktopShellView {
    pub(super) fn capture_header_key(
        &mut self,
        event: &ui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if self.cloud.dialog.is_some()
            || (key == "escape" && crate::cloud::handle_collab_escape(self, window, cx))
        {
            return;
        }
        if self.header_overlay.is_some() {
            self.capture_header_overlay_key(event, window, cx);
        } else if self.title_edit.is_some() {
            if matches!(key, "escape" | "enter") && !self.title_is_composing(cx) {
                self.finish_title_edit(key == "enter", cx);
                window.focus(&self.focus_handle, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        } else if self.state.peek_view.is_open() && self.state.peek_view.info_open {
            self.capture_peek_info_key(event, window, cx);
        } else {
            self.capture_modal_key(event, window, cx);
            if key == "escape" && !window.default_prevented() && self.state.peek_view.is_open() {
                let editor = self.editor_host.peek_entity().filter(|editor| {
                    editor.read(cx).active_doc_id() == self.state.peek_view.doc_id.as_deref()
                });
                if self.peek_focus.editor_scope.contains_focused(window, cx)
                    && editor
                        .as_ref()
                        .is_some_and(|editor| !editor.read(cx).editor_input_is_focused(window))
                {
                    return;
                }
                if !editor.is_some_and(|editor| {
                    editor.update(cx, |view, cx| {
                        view.dismiss_transient_on_escape(event, window, cx)
                    })
                }) {
                    self.state.peek_view.close();
                }
                window.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }
        }
    }

    pub(super) fn workbench_key(
        &mut self,
        event: &ui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cloud.dialog.is_some() || crate::cloud::has_collab_overlay(self) {
            return;
        }
        if self.header_overlay.is_some() {
            if event.keystroke.key == "escape" {
                self.close_header_overlay(window, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        } else if self.state.peek_view.is_open() && self.state.peek_view.info_open {
            if event.keystroke.key == "escape" {
                self.close_peek_info(window, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        } else if self.title_edit.is_none() {
            self.handle_key_down(event, window, cx);
        }
    }

    /// Synchronize mounted editors and create a document in `mode`, respecting active overlays.
    pub fn create_new_doc_in_mode(
        &mut self,
        mode: affine_store::directory::DocMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_blocking_modal()
            || crate::views_extra::has_active_trash_confirm(self, cx)
            || self.title_edit.is_some()
            || self.page_header_overlay.is_some()
            || self.editor_host.edgeless_capture_stage(cx).is_some()
            || self
                .editor_host
                .presentation_stage(&self.state, window, cx)
                .is_some()
        {
            return;
        }
        self.sync_editors(cx);
        if !self.state.create_new_doc(mode).is_empty() {
            cx.notify();
        }
    }

    /// Synchronize mounted editors and create a document in the workspace default mode.
    pub fn create_new_doc(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.create_new_doc_in_mode(
            crate::settings_modal::new_doc_default_mode(&self.state),
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use ui::{point, px};

    use crate::workbench::interaction_tests::Workbench;

    #[test]
    fn escape_closes_sidebar_menus_after_higher_dialogs_and_keeps_the_editor_selection() {
        use crate::sidebar::{Popup, TreeMenu, TreeTarget};

        let app = Workbench::new(1100, 780);
        let selection = |app: &Workbench| {
            app.shell(|view, _, cx| {
                let pane = view.state.split.active().id;
                let editor = view.editor_host.pane_entity(pane).expect("page editor");
                editor.read(cx).document_selection().cloned()
            })
        };
        for (menu, dialog) in [
            ("tree", None),
            ("workspace", None),
            ("tree", Some("settings")),
            ("tree", Some("search")),
        ] {
            app.focus_paragraph(true);
            let selected = selection(&app).filter(|s| !s.empty());
            assert!(selected.is_some(), "{menu} {dialog:?}");
            app.shell(|view, window, cx| {
                if menu == "tree" {
                    let id = view.state.store.visible_docs()[0].id.clone();
                    let target = TreeTarget::Doc {
                        id,
                        folder_id: None,
                        path: None,
                    };
                    let menu = TreeMenu::new(target, point(px(120.0), px(200.0)), &view.state);
                    view.state.sidebar.popup = Some(Popup::Tree(menu));
                } else {
                    view.state.sidebar.workspace_menu_open = true;
                }
                match dialog {
                    Some("settings") => view.open_settings(window, cx),
                    Some(_) => view.open_search(window, cx),
                    None => {}
                }
                cx.notify();
            });
            app.window.request_frame();
            let menu_open = |app: &Workbench| {
                app.shell(|view, _, _| {
                    view.state.sidebar.popup.is_some() || view.state.sidebar.workspace_menu_open
                })
            };
            if dialog.is_some() {
                app.key("escape");
                app.shell(|view, _, _| {
                    assert!(!view.state.quick_search.open && view.state.modal.is_none());
                });
                assert!(
                    menu_open(&app),
                    "{menu} {dialog:?}: the dialog closes first"
                );
            }
            app.key("escape");
            assert!(!menu_open(&app), "{menu} {dialog:?}");
            assert_eq!(selection(&app), selected, "{menu} {dialog:?}");
            app.shell(|view, _, _| assert!(view.state.sidebar.open));
        }
    }
}

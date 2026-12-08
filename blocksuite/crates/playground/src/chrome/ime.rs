use ui::Window;

use super::*;

/// The smallest keyboard inset (logical px) that is kept as the learned keyboard height.
/// Smaller insets are entry animation frames or accessory bars.
pub(crate) const MIN_REMEMBERED_KEYBOARD_HEIGHT: f32 = 160.0;

/// Cached per-frame software-keyboard and bottom safe-area insets (logical px).
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ImeInsetsState {
    pub(crate) last_keyboard: f32,
    pub(crate) last_bottom: f32,
    pub(crate) host_override: f32,
    /// Learned software keyboard height, index 0 for portrait and 1 for landscape.
    pub(crate) last_keyboard_height_by_orientation: [Option<f32>; 2],
    pub(crate) keyboard_hidden_by_toolbar: bool,
}

impl PlaygroundView {
    /// Clears dismissed/hidden keyboard flags and closes any docked keyboard tool panel,
    /// keeping the caret reveal flag ready for focus changes without requiring a `Window`.
    pub(crate) fn clear_keyboard_dismissed_state(&mut self) {
        self.keyboard_toolbar_dismissed = false;
        self.ime_insets.keyboard_hidden_by_toolbar = false;
        self.overlays.close_keyboard_toolbar_panel();
        self.editor.reveal = true;
    }

    /// Single recovery entry point when user interaction or editing actions return focus
    /// to editable content: clears dismissal state, closes any docked panel, requests the
    /// virtual keyboard when appropriate, and notifies native text-selection observers.
    pub(crate) fn restore_software_keyboard(&mut self, window: &mut Window) {
        self.clear_keyboard_dismissed_state();
        if self.wants_software_keyboard() {
            window.request_virtual_keyboard();
        }
        window.notify_text_selection_changed(&self.editor_focus);
    }

    /// Applies an explicit host-reported software keyboard height (logical px) in
    /// addition to `window.insets().ime.bottom`.
    pub fn set_host_ime_bottom(&mut self, height_px: f32) {
        self.ime_insets.host_override = height_px.max(0.0);
    }

    pub(crate) fn effective_ime_bottom(&self, window: &Window) -> f32 {
        f32::from(window.insets().ime.bottom)
            .max(self.ime_insets.host_override)
            .max(0.0)
    }

    pub(super) fn sync_ime_insets(&mut self, window: &Window) {
        let kb_inset = self.effective_ime_bottom(window);
        let eff_bottom = f32::from(window.insets().effective().bottom)
            .max(kb_inset)
            .max(0.0);
        if self.ime_insets.last_keyboard > 0.0 && kb_inset == 0.0 {
            if !self.ime_insets.keyboard_hidden_by_toolbar
                && self.overlays.keyboard_toolbar_active_panel().is_none()
            {
                self.keyboard_toolbar_dismissed = true;
                self.overlays.set_keyboard_toolbar_visible(false);
            }
        } else if kb_inset > 0.0 && self.ime_insets.last_keyboard == 0.0 {
            self.clear_keyboard_dismissed_state();
        } else if kb_inset > self.ime_insets.last_keyboard
            || eff_bottom > self.ime_insets.last_bottom
        {
            self.editor.reveal = true;
        }
        let viewport = window.viewport_size();
        let orientation = usize::from(viewport.width > viewport.height);
        let mut remembered = self.ime_insets.last_keyboard_height_by_orientation[orientation];
        if kb_inset >= MIN_REMEMBERED_KEYBOARD_HEIGHT
            && (kb_inset > self.ime_insets.last_keyboard || remembered.is_none())
            && self.wants_software_keyboard()
        {
            remembered = Some(kb_inset);
            self.ime_insets.last_keyboard_height_by_orientation[orientation] = remembered;
        }
        self.ime_insets.last_keyboard = kb_inset;
        self.ime_insets.last_bottom = eff_bottom;
        self.overlays
            .set_keyboard_toolbar_last_keyboard_height(remembered);
        self.overlays
            .set_keyboard_toolbar_safe_bottom(f32::from(window.insets().safe_area.bottom));
    }
}

#[cfg(test)]
mod tests {
    use super::MIN_REMEMBERED_KEYBOARD_HEIGHT;
    use crate::{
        FormFactor, PlaygroundMode, PlaygroundOptions, PlaygroundView,
        media_picker::PendingMediaPick,
        overlays::{ActiveSelection, KEYBOARD_TOOLBAR_HEIGHT, KeyboardToolbarAction, OverlayEvent},
        tests::{Session, open},
    };

    fn phone(width: u32, height: u32) -> Session {
        let session = open(
            width,
            height,
            PlaygroundOptions::for_form_factor(FormFactor::Phone),
        );
        session.frame();
        session
    }

    fn update<R>(
        session: &Session,
        f: impl FnOnce(&mut PlaygroundView, &mut ui::Window, &mut ui::Context<PlaygroundView>) -> R,
    ) -> R {
        session
            .app
            .update(|cx| session.window.update(cx, f).expect("update view"))
    }

    fn overlay(session: &Session, event: OverlayEvent) {
        update(session, |v, w, cx| v.dispatch_overlay(event, w, cx));
        session.frame();
    }

    fn select_body(session: &Session) {
        overlay(
            session,
            OverlayEvent::SetSelection(Some(ActiveSelection::caret("showcase-intro", 0))),
        );
    }

    /// Reports one keyboard inset frame and gives the learned heights after it.
    fn keyboard_frame(session: &Session, inset: f32) -> [Option<f32>; 2] {
        session.view(|v, cx| {
            v.set_host_ime_bottom(inset);
            cx.notify();
        });
        session.frame();
        session.view(|v, _| v.ime_insets.last_keyboard_height_by_orientation)
    }

    /// Opens the `More` panel and gives its height, which follows the learned keyboard height.
    fn more_panel_height(session: &Session, window_height: f32) -> f32 {
        overlay(
            session,
            OverlayEvent::KeyboardToolbar(KeyboardToolbarAction::ToggleMorePanel),
        );
        session.view(|v, _| {
            v.overlays().keyboard_toolbar_reserved_height(window_height) - KEYBOARD_TOOLBAR_HEIGHT
        })
    }

    #[test]
    fn learned_keyboard_height_skips_short_and_equal_frames_per_orientation() {
        let portrait = phone(390, 844);
        select_body(&portrait);
        let p = |h: f32| [Some(h), None];
        for (inset, expected, why) in [
            (100.0, [None, None], "entry frame below the minimum"),
            (
                MIN_REMEMBERED_KEYBOARD_HEIGHT,
                p(160.0),
                "first frame at the minimum",
            ),
            (300.0, p(300.0), "rising frame"),
            (200.0, p(300.0), "interactive dismiss frame"),
            (200.0, p(300.0), "equal pause frame"),
            (0.0, p(300.0), "closed keyboard"),
            (120.0, p(300.0), "short frame of the next show"),
            (250.0, p(250.0), "rising frame of the next show"),
            (250.0, p(250.0), "steady frame"),
        ] {
            assert_eq!(keyboard_frame(&portrait, inset), expected, "{why}");
        }
        assert_eq!(more_panel_height(&portrait, 844.0), 250.0);

        let landscape = phone(844, 390);
        select_body(&landscape);
        landscape.view(|v, _| {
            v.ime_insets.last_keyboard_height_by_orientation = p(300.0);
        });
        assert_eq!(
            keyboard_frame(&landscape, 180.0),
            [Some(300.0), Some(180.0)]
        );
        assert_eq!(
            more_panel_height(&landscape, 390.0),
            180.0,
            "the panel reads the slot of the current orientation"
        );
    }

    #[test]
    fn document_and_mode_changes_keep_learned_height_and_clear_keyboard_state() {
        let session = phone(390, 844);
        select_body(&session);
        keyboard_frame(&session, 300.0);
        session.view(|v, _| {
            v.ime_insets.keyboard_hidden_by_toolbar = true;
            v.reset_document_interaction();
            assert_eq!(
                v.ime_insets.last_keyboard_height_by_orientation,
                [Some(300.0), None]
            );
            assert_eq!(v.ime_insets.last_keyboard, 0.0);
            assert!(!v.ime_insets.keyboard_hidden_by_toolbar);
        });

        session.view(|v, cx| {
            v.keyboard_toolbar_dismissed = true;
            v.ime_insets.keyboard_hidden_by_toolbar = true;
            v.pending_media_pick = Some(PendingMediaPick {
                request_id: 1,
                page_id: None,
                anchor: ("showcase-intro".into(), false),
            });
            v.set_mode_immediate(PlaygroundMode::Edgeless, cx);
            assert!(!v.keyboard_toolbar_dismissed);
            assert!(!v.ime_insets.keyboard_hidden_by_toolbar);
            assert!(v.pending_media_pick.is_none());
        });
    }

    #[test]
    fn toolbar_hidden_keyboard_flag_clears_when_toolbar_leaves() {
        type Exit = fn(&Session);
        let exits: [(&str, Exit); 2] = [
            ("selection dropped", |s| {
                overlay(s, OverlayEvent::SetSelection(None));
            }),
            ("toolbar hidden on render", |s| {
                s.view(|v, cx| {
                    v.editor.selection = None;
                    cx.notify();
                });
                s.frame();
            }),
        ];
        for (why, exit) in exits {
            let session = phone(390, 844);
            select_body(&session);
            keyboard_frame(&session, 300.0);
            overlay(
                &session,
                OverlayEvent::KeyboardToolbar(KeyboardToolbarAction::Dismiss),
            );
            assert!(
                session.view(|v, _| v.ime_insets.keyboard_hidden_by_toolbar
                    && v.overlays().keyboard_toolbar_visible()),
                "{why}: Dismiss hides only the keyboard"
            );
            exit(&session);
            session.view(|v, _| {
                assert!(!v.overlays().keyboard_toolbar_visible(), "{why}");
                assert!(!v.ime_insets.keyboard_hidden_by_toolbar, "{why}");
            });
        }
    }
}

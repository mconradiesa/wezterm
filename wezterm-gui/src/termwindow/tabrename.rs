//! Renaming a tab by editing its title in place in the tab bar.
//!
//! While the title is being edited, keys that edit text are applied to
//! it and the tab bar shows the text with a cursor.  Enter, clicking
//! elsewhere or the window losing focus sets the title of the tab to
//! the edited text, while Escape leaves the title unchanged.
use crate::lineedit::{apply_line_edit_key, apply_line_edit_key_to_selection, LineEditOutcome};
use crate::tabbar::{TabBarItem, TabTitleEdit};
use crate::termwindow::box_model::ComputedElement;
use crate::termwindow::modal::Modal;
use crate::termwindow::{TermWindow, TermWindowNotif, UIItemType};
use config::keyassignment::{ClipboardPasteSource, KeyAssignment};
use mux::tab::TabId;
use mux::Mux;
use std::cell::{Cell, Ref, RefCell};
use termwiz::lineedit::LineEditBuffer;
use wezterm_term::{KeyCode, KeyModifiers};
use window::{Clipboard, MouseEvent, MouseEventKind as WMEK, WindowOps};

pub struct TabTitleEditor {
    tab_id: TabId,
    buffer: RefCell<LineEditBuffer>,
    /// Whether all of the text is selected, as it is when editing
    /// starts, so that typing replaces the existing title
    selected: Cell<bool>,
    /// The text that editing started with
    initial_text: String,
    /// Whether the tab had a title of its own when editing started,
    /// rather than showing the title of its active pane
    had_title: bool,
    /// Always empty, as the text being edited is drawn by the tab bar
    element: RefCell<Vec<ComputedElement>>,
}

impl TabTitleEditor {
    /// Starts editing `text`, the title currently shown for the tab.
    /// `had_title` is true if that is the title of the tab, rather than
    /// the title of its active pane.
    pub fn new(tab_id: TabId, text: String, had_title: bool) -> Self {
        Self {
            tab_id,
            buffer: RefCell::new(LineEditBuffer::new(&text, text.len())),
            selected: Cell::new(true),
            initial_text: text,
            had_title,
            element: RefCell::new(vec![]),
        }
    }

    /// Returns the current state of the edit, for rendering in the tab bar
    pub fn edit(&self) -> TabTitleEdit {
        let buffer = self.buffer.borrow();
        TabTitleEdit {
            tab_id: self.tab_id,
            text: buffer.get_line().to_string(),
            cursor: buffer.get_cursor(),
            selected: self.selected.get(),
        }
    }

    /// Ends editing, setting the title of the tab to the edited text
    pub fn commit(&self, term_window: &mut TermWindow) {
        let title = self.buffer.borrow().get_line().trim().to_string();
        term_window.cancel_modal();

        // Accepting the title of the active pane unchanged shouldn't
        // stop the tab from following changes to that title
        let unchanged = title == self.initial_text.trim();
        if !(unchanged && !self.had_title) {
            if let Some(tab) = Mux::get().get_tab(self.tab_id) {
                // An empty title makes the tab show the title of
                // its active pane again
                tab.set_title(&title);
            }
        }
        term_window.update_title();
    }

    /// Ends editing, leaving the title of the tab unchanged
    pub fn cancel(&self, term_window: &mut TermWindow) {
        term_window.cancel_modal();
        term_window.update_title();
    }

    fn insert_text(&self, text: &str, term_window: &mut TermWindow) {
        // A title is a single line
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let mut buffer = self.buffer.borrow_mut();
        if self.selected.replace(false) {
            // Replace the selected text
            buffer.clear();
        }
        buffer.insert_text(&text);
        drop(buffer);
        term_window.update_title();
    }

    /// Inserts the contents of the clipboard once it has been read
    fn paste(&self, source: ClipboardPasteSource, term_window: &TermWindow) {
        let window = match term_window.window.as_ref() {
            Some(window) => window.clone(),
            None => return,
        };
        let clipboard = match source {
            ClipboardPasteSource::Clipboard => Clipboard::Clipboard,
            ClipboardPasteSource::PrimarySelection => Clipboard::PrimarySelection,
        };
        let tab_id = self.tab_id;
        let future = window.get_clipboard(clipboard);
        promise::spawn::spawn(async move {
            if let Ok(text) = future.await {
                window.notify(TermWindowNotif::Apply(Box::new(move |term_window| {
                    // Editing may have ended while the clipboard was read
                    if let Some(modal) = term_window.get_modal() {
                        if let Some(editor) = modal.downcast_ref::<TabTitleEditor>() {
                            if editor.tab_id == tab_id {
                                editor.insert_text(&text, term_window);
                            }
                        }
                    }
                })));
            }
        })
        .detach();
    }

    /// Returns true if the mouse event is over the tab being edited
    fn is_over_tab(&self, event: &MouseEvent, term_window: &TermWindow) -> bool {
        let tab_idx = match Mux::get()
            .get_window(term_window.mux_window_id)
            .and_then(|window| window.get_tab_idx_for_id(self.tab_id))
        {
            Some(idx) => idx,
            None => return false,
        };
        term_window.ui_items.iter().any(|item| {
            matches!(item.item_type,
                UIItemType::TabBar(TabBarItem::Tab { tab_idx: idx, .. }) if idx == tab_idx)
                && item.hit_test(event.coords.x, event.coords.y)
        })
    }
}

impl Modal for TabTitleEditor {
    fn perform_assignment(&self, assignment: &KeyAssignment, term_window: &mut TermWindow) -> bool {
        match assignment {
            KeyAssignment::PasteFrom(source) => {
                self.paste(*source, term_window);
                true
            }
            _ => {
                // Any other action ends editing, and then
                // goes ahead as it would otherwise
                self.commit(term_window);
                false
            }
        }
    }

    fn mouse_event(&self, event: MouseEvent, term_window: &mut TermWindow) -> anyhow::Result<bool> {
        match event.kind {
            // Releasing the button that double clicked the
            // tab to start editing must not end editing
            WMEK::Move | WMEK::Release(_) => {}
            WMEK::Press(_) if self.is_over_tab(&event, term_window) => {
                // Clicking the tab ends the selection, leaving
                // the cursor at the end of the text
                if self.selected.replace(false) {
                    term_window.update_title();
                }
                return Ok(true);
            }
            WMEK::Press(_) | WMEK::VertWheel(_) | WMEK::HorzWheel(_) => {
                // Clicking elsewhere ends editing, and then
                // the click goes ahead as it would otherwise
                self.commit(term_window);
            }
        }
        Ok(false)
    }

    fn key_down(
        &self,
        key: KeyCode,
        mods: KeyModifiers,
        term_window: &mut TermWindow,
    ) -> anyhow::Result<bool> {
        let mods = mods.remove_positional_mods();
        match (&key, mods) {
            (KeyCode::Enter, KeyModifiers::NONE) => self.commit(term_window),
            (KeyCode::Escape, KeyModifiers::NONE) => self.cancel(term_window),
            _ => {
                let mut buffer = self.buffer.borrow_mut();
                let outcome = if self.selected.get() {
                    apply_line_edit_key_to_selection(&mut buffer, key, mods)
                } else {
                    apply_line_edit_key(&mut buffer, key, mods)
                };
                drop(buffer);
                if outcome == LineEditOutcome::NotHandled {
                    // Allow key assignments to be used
                    return Ok(false);
                }
                self.selected.set(false);
                term_window.update_title();
            }
        }
        Ok(true)
    }

    fn composed_text(&self, text: &str, term_window: &mut TermWindow) -> bool {
        self.insert_text(text, term_window);
        true
    }

    fn computed_element(
        &self,
        _term_window: &mut TermWindow,
    ) -> anyhow::Result<Ref<'_, [ComputedElement]>> {
        Ok(Ref::map(self.element.borrow(), |v| v.as_slice()))
    }

    fn reconfigure(&self, _term_window: &mut TermWindow) {}
}

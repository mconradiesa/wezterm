//! Key handling for single line text inputs that are drawn by the GUI,
//! such as the copy mode search pattern and inline tab renaming.
use termwiz::lineedit::{LineEditBuffer, Movement};
use wezterm_term::{KeyCode, KeyModifiers};

/// The effect of a key press on a [LineEditBuffer]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEditOutcome {
    /// The key is not an editing key and was ignored
    NotHandled,
    /// The cursor was moved, but the text was not changed
    Moved,
    /// The text was changed
    Edited,
}

/// Applies an editing key press to `line`.
///
/// `mods` should have had positional modifiers removed, so that left
/// and right modifier keys are treated alike.
pub fn apply_line_edit_key(
    line: &mut LineEditBuffer,
    key: KeyCode,
    mods: KeyModifiers,
) -> LineEditOutcome {
    match (key, mods) {
        (KeyCode::Char(c), KeyModifiers::NONE) | (KeyCode::Char(c), KeyModifiers::SHIFT) => {
            line.insert_char(c);
            LineEditOutcome::Edited
        }
        (KeyCode::Char('H'), KeyModifiers::CTRL) | (KeyCode::Backspace, KeyModifiers::NONE) => {
            line.kill_text(Movement::BackwardChar(1), Movement::BackwardChar(1));
            LineEditOutcome::Edited
        }
        (KeyCode::Delete, KeyModifiers::NONE) => {
            line.kill_text(Movement::ForwardChar(1), Movement::None);
            LineEditOutcome::Edited
        }
        (KeyCode::Backspace, KeyModifiers::ALT) | (KeyCode::Char('W'), KeyModifiers::CTRL) => {
            line.kill_text(Movement::BackwardWord(1), Movement::BackwardWord(1));
            LineEditOutcome::Edited
        }
        (KeyCode::Backspace, KeyModifiers::SUPER) => {
            line.kill_text(Movement::StartOfLine, Movement::StartOfLine);
            LineEditOutcome::Edited
        }
        (KeyCode::Char('K'), KeyModifiers::CTRL) => {
            line.kill_text(Movement::EndOfLine, Movement::EndOfLine);
            LineEditOutcome::Edited
        }
        (KeyCode::Char('B'), KeyModifiers::CTRL)
        | (KeyCode::ApplicationLeftArrow, KeyModifiers::NONE)
        | (KeyCode::LeftArrow, KeyModifiers::NONE) => {
            line.exec_movement(Movement::BackwardChar(1));
            LineEditOutcome::Moved
        }
        (KeyCode::Char('F'), KeyModifiers::CTRL)
        | (KeyCode::ApplicationRightArrow, KeyModifiers::NONE)
        | (KeyCode::RightArrow, KeyModifiers::NONE) => {
            line.exec_movement(Movement::ForwardChar(1));
            LineEditOutcome::Moved
        }
        (KeyCode::ApplicationLeftArrow, KeyModifiers::CTRL)
        | (KeyCode::LeftArrow, KeyModifiers::CTRL) => {
            line.exec_movement(Movement::BackwardWord(1));
            LineEditOutcome::Moved
        }
        (KeyCode::ApplicationRightArrow, KeyModifiers::CTRL)
        | (KeyCode::RightArrow, KeyModifiers::CTRL) => {
            line.exec_movement(Movement::ForwardWord(1));
            LineEditOutcome::Moved
        }
        (KeyCode::Char('A'), KeyModifiers::CTRL) | (KeyCode::Home, KeyModifiers::NONE) => {
            line.exec_movement(Movement::StartOfLine);
            LineEditOutcome::Moved
        }
        (KeyCode::Char('E'), KeyModifiers::CTRL) | (KeyCode::End, KeyModifiers::NONE) => {
            line.exec_movement(Movement::EndOfLine);
            LineEditOutcome::Moved
        }
        _ => LineEditOutcome::NotHandled,
    }
}

/// Applies an editing key press to `line` while all of its text is
/// selected, with the cursor at the end of the text.
///
/// Keys that insert text replace the selected text, and keys that delete
/// text delete all of it.  Keys that move the cursor leave it at the start
/// of the text if they move backwards, or at the end otherwise.
///
/// The selection ends unless `LineEditOutcome::NotHandled` is returned.
pub fn apply_line_edit_key_to_selection(
    line: &mut LineEditBuffer,
    key: KeyCode,
    mods: KeyModifiers,
) -> LineEditOutcome {
    // Determine the effect of the key by applying it to a copy of the line
    let text = line.get_line().to_string();
    let mut edited = LineEditBuffer::new(&text, text.len());
    let outcome = apply_line_edit_key(&mut edited, key, mods);
    match outcome {
        LineEditOutcome::NotHandled => {}
        LineEditOutcome::Edited => {
            // Text inserted with the cursor at the end is appended,
            // whereas any other edit is a deletion
            let inserted = edited.get_line().get(text.len()..).unwrap_or("");
            line.set_line_and_cursor(inserted, inserted.len());
        }
        LineEditOutcome::Moved => {
            let cursor = if edited.get_cursor() < text.len() {
                0
            } else {
                text.len()
            };
            line.set_line_and_cursor(&text, cursor);
        }
    }
    outcome
}

#[cfg(test)]
mod test {
    use super::*;

    /// Applies a sequence of key presses to `text`, with the cursor at
    /// `cursor`, returning the resulting text and cursor position
    fn edit(text: &str, cursor: usize, keys: &[(KeyCode, KeyModifiers)]) -> (String, usize) {
        let mut line = LineEditBuffer::new(text, cursor);
        for (key, mods) in keys {
            apply_line_edit_key(&mut line, key.clone(), *mods);
        }
        (line.get_line().to_string(), line.get_cursor())
    }

    #[test]
    fn typing_inserts_at_cursor() {
        let keys = [
            (KeyCode::Char('a'), KeyModifiers::NONE),
            (KeyCode::Char('B'), KeyModifiers::SHIFT),
        ];
        assert_eq!(edit("xy", 1, &keys), ("xaBy".to_string(), 3));
    }

    #[test]
    fn deleting() {
        let backspace = [(KeyCode::Backspace, KeyModifiers::NONE)];
        assert_eq!(edit("abc", 2, &backspace), ("ac".to_string(), 1));
        assert_eq!(edit("abc", 0, &backspace), ("abc".to_string(), 0));

        let delete = [(KeyCode::Delete, KeyModifiers::NONE)];
        assert_eq!(edit("abc", 1, &delete), ("ac".to_string(), 1));
        assert_eq!(edit("abc", 3, &delete), ("abc".to_string(), 3));

        let kill_word = [(KeyCode::Char('W'), KeyModifiers::CTRL)];
        assert_eq!(edit("one two", 7, &kill_word), ("one ".to_string(), 4));

        let kill_to_end = [(KeyCode::Char('K'), KeyModifiers::CTRL)];
        assert_eq!(edit("one two", 3, &kill_to_end), ("one".to_string(), 3));
    }

    #[test]
    fn moving_the_cursor() {
        let home = [(KeyCode::Home, KeyModifiers::NONE)];
        assert_eq!(edit("abc", 2, &home), ("abc".to_string(), 0));

        let end = [(KeyCode::End, KeyModifiers::NONE)];
        assert_eq!(edit("abc", 1, &end), ("abc".to_string(), 3));

        // Movement is by grapheme, not by byte
        let left = [(KeyCode::LeftArrow, KeyModifiers::NONE)];
        assert_eq!(edit("aé", 3, &left), ("aé".to_string(), 1));
    }

    /// As for `edit`, but with all of the text selected
    fn edit_selected(text: &str, key: KeyCode, mods: KeyModifiers) -> (String, usize) {
        let mut line = LineEditBuffer::new(text, text.len());
        apply_line_edit_key_to_selection(&mut line, key, mods);
        (line.get_line().to_string(), line.get_cursor())
    }

    #[test]
    fn typing_replaces_selection() {
        assert_eq!(
            edit_selected("abc", KeyCode::Char('x'), KeyModifiers::NONE),
            ("x".to_string(), 1)
        );
        assert_eq!(
            edit_selected("abc", KeyCode::Char('é'), KeyModifiers::SHIFT),
            ("é".to_string(), 2)
        );
    }

    #[test]
    fn deleting_removes_selection() {
        for (key, mods) in [
            (KeyCode::Backspace, KeyModifiers::NONE),
            (KeyCode::Delete, KeyModifiers::NONE),
            (KeyCode::Char('W'), KeyModifiers::CTRL),
            (KeyCode::Char('K'), KeyModifiers::CTRL),
        ] {
            assert_eq!(
                edit_selected("one two", key.clone(), mods),
                (String::new(), 0),
                "{key:?} {mods:?}"
            );
        }
    }

    #[test]
    fn moving_ends_selection() {
        for (key, mods, cursor) in [
            (KeyCode::LeftArrow, KeyModifiers::NONE, 0),
            (KeyCode::LeftArrow, KeyModifiers::CTRL, 0),
            (KeyCode::Home, KeyModifiers::NONE, 0),
            (KeyCode::RightArrow, KeyModifiers::NONE, 7),
            (KeyCode::End, KeyModifiers::NONE, 7),
        ] {
            assert_eq!(
                edit_selected("one two", key.clone(), mods),
                ("one two".to_string(), cursor),
                "{key:?} {mods:?}"
            );
        }
    }

    #[test]
    fn other_keys_keep_selection() {
        let mut line = LineEditBuffer::new("abc", 3);
        assert_eq!(
            apply_line_edit_key_to_selection(&mut line, KeyCode::Enter, KeyModifiers::NONE),
            LineEditOutcome::NotHandled
        );
        assert_eq!((line.get_line(), line.get_cursor()), ("abc", 3));
    }

    #[test]
    fn outcomes() {
        let mut line = LineEditBuffer::new("abc", 3);
        assert_eq!(
            apply_line_edit_key(&mut line, KeyCode::Char('d'), KeyModifiers::NONE),
            LineEditOutcome::Edited
        );
        assert_eq!(
            apply_line_edit_key(&mut line, KeyCode::LeftArrow, KeyModifiers::NONE),
            LineEditOutcome::Moved
        );
        assert_eq!(
            apply_line_edit_key(&mut line, KeyCode::Enter, KeyModifiers::NONE),
            LineEditOutcome::NotHandled
        );
        assert_eq!(
            apply_line_edit_key(&mut line, KeyCode::Char('t'), KeyModifiers::CTRL),
            LineEditOutcome::NotHandled
        );
    }
}

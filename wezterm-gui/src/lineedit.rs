//! Key handling for single line text inputs that are drawn by the GUI,
//! such as the copy mode search pattern.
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

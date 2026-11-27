# `RenameTab`

{{since('nightly')}}

Edits the title of the current tab in place in the tab bar.  Double
clicking a tab with the left mouse button does the same for that tab.

Editing starts with all of the text selected, so typing replaces the
title and `Backspace` clears it.  Moving the cursor or clicking the tab
ends the selection.

While editing, the following keys are available:

| Key                                  | Effect |
| ------------------------------------ | ------ |
| `Enter`                              | Set the title of the tab to the edited text |
| `Escape`                             | Stop editing, leaving the title unchanged |
| `LeftArrow`, `RightArrow`            | Move the cursor by one character |
| `CTRL-LeftArrow`, `CTRL-RightArrow`  | Move the cursor by one word |
| `Home`, `End`                        | Move the cursor to the start or end |
| `Backspace`, `Delete`                | Delete the character before or after the cursor |
| `CTRL-W`                             | Delete the word before the cursor |
| `CTRL-K`                             | Delete from the cursor to the end |

Pasting with [PasteFrom](PasteFrom.md) inserts the clipboard text at the
cursor.  Clicking elsewhere, using any other key assignment, or the window
losing focus also sets the title to the edited text.

Setting an empty title makes the tab show the title of its active pane
again, as with [tab:set_title('')](../MuxTab/set_title.md).

Tabs can only be renamed while the tab bar is shown.

```lua
config.keys = {
  { key = 'F2', action = wezterm.action.RenameTab },
}
```

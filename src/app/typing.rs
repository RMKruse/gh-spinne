//! What is typed to narrow a list, and which entry of the list is chosen.

use super::Key;
use super::scroll::Scroll;
use std::ops::Range;

#[derive(Default)]
pub struct Typing {
    pub text: String,
    /// The place of the chosen entry.
    pub at: usize,
    scroll: Scroll,
}

impl Typing {
    /// Moves within a list of `count` entries, or changes the text. Says whether the text has
    /// changed. Then the list is another one, and its first entry is chosen.
    pub fn key(&mut self, key: Key, count: usize) -> bool {
        match key {
            Key::Up => self.at = self.at.saturating_sub(1),
            Key::Down => self.at = (self.at + 1).min(count.saturating_sub(1)),
            Key::Backspace => _ = self.text.pop(),
            Key::Char(letter) => self.text.push(letter),
            _ => {}
        }
        let has_changed = matches!(key, Key::Backspace | Key::Char(_));
        if has_changed {
            (self.at, self.scroll) = (0, Scroll::default());
        }
        has_changed
    }

    /// The list has changed. The same entry stays chosen, if its new place is known.
    pub fn stay(&mut self, same: Option<usize>, count: usize) {
        self.at = same.unwrap_or(self.at).min(count.saturating_sub(1));
    }

    /// The entries in sight, with the chosen one among them.
    pub fn show(&mut self, count: usize, rows: usize) -> Range<usize> {
        self.scroll.show(count, rows, self.at..self.at + 1)
    }
}

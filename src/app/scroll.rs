//! Which part of a list is in sight.

use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scroll {
    pub top: usize,
}

impl Scroll {
    /// The lines to draw into this many rows, so that `wanted` is among them. If some below stay
    /// hidden, the last row is left free to say how many.
    pub fn show(&mut self, length: usize, rows: usize, wanted: Range<usize>) -> Range<usize> {
        if length <= rows || rows == 0 {
            self.top = 0;
            return 0..length.min(rows);
        }
        let room = (rows - 1).max(1);
        let last_top = length - rows;
        // The end counts more than the start if there is no room for both.
        self.top = self.top.min(wanted.start);
        if self.end(length, rows) < wanted.end {
            let top = wanted.end.saturating_sub(room);
            self.top = if top >= last_top { last_top } else { top };
        }
        self.top = self.top.min(last_top);
        self.top..self.end(length, rows)
    }

    /// The same without anything that has to be in sight.
    pub fn show_any(&mut self, length: usize, rows: usize) -> Range<usize> {
        self.top = self.top.min(length.saturating_sub(rows));
        self.show(length, rows, self.top..self.top)
    }

    fn end(self, length: usize, rows: usize) -> usize {
        if self.top + rows >= length {
            length
        } else {
            self.top + (rows - 1).max(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_list_is_shown_whole() {
        assert_eq!(Scroll { top: 3 }.show(5, 5, 4..5), 0..5);
    }

    #[test]
    fn a_long_list_leaves_a_row_for_what_is_hidden() {
        let mut scroll = Scroll::default();
        assert_eq!(scroll.show(20, 5, 0..1), 0..4);
        assert_eq!(scroll.show(20, 5, 4..5), 1..5);
        assert_eq!(scroll.show(20, 5, 3..4), 1..5);
        assert_eq!(scroll.show(20, 5, 0..1), 0..4);
        // At the end nothing is hidden below.
        assert_eq!(scroll.show(20, 5, 19..20), 15..20);
    }

    #[test]
    fn what_is_wanted_is_always_in_sight() {
        for length in 1..14 {
            for rows in 1..6 {
                for top in 0..14 {
                    for line in 0..length {
                        let mut scroll = Scroll { top };
                        let seen = scroll.show(length, rows, line.saturating_sub(1)..line + 1);
                        assert!(
                            seen.contains(&line),
                            "{line} of {length} in {rows}: {seen:?}"
                        );
                        let says_more = seen.end < length && rows > 1;
                        assert!(seen.len() + usize::from(says_more) <= rows);
                    }
                }
            }
        }
    }
}

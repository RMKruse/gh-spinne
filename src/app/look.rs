//! All colours and marks, and how text is made to fit. Nothing else knows about `NO_COLOR`.

use crate::tickets::{Hint, Reason, State, TextLink};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// What a colour is used for. Something else always says the same: a mark, a word or the side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Plain,
    Ready,
    InProgress,
    /// What a ticket waits for.
    Blocker,
    /// What a ticket frees.
    Freed,
    /// Containers and their sub-tickets.
    Belongs,
    Hint,
    Warning,
    /// Closed tickets, Text links and side remarks. Dim is an attribute and no colour.
    Quiet,
}

#[derive(Clone, Copy)]
pub struct Look {
    has_colours: bool,
}

/// Arrowhead, and the row on the left of the Flow while you choose on the right.
pub const ARROW: &str = "▸";
/// The ticket you came from.
pub const CAME_FROM: &str = "«";
pub const HINT: &str = "!";
pub const TEXT_LINK: &str = "~";
pub const NAMES_BLOCKER: &str = "?";
pub const NEW: &str = "new";
pub const MORE: &str = "▼";
/// Stands before or behind the number of tickets that lie beyond a neighbour.
pub const BEYOND: &str = "›";

pub const CHOSEN: Modifier = Modifier::REVERSED;

impl Look {
    pub fn new(has_colours: bool) -> Self {
        Look { has_colours }
    }

    /// Colours, unless `NO_COLOR` is set to anything.
    pub fn from_environment() -> Self {
        Look::new(std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()))
    }

    pub fn ink(self, ink: Ink) -> Style {
        let colour = match ink {
            Ink::Plain => return Style::new(),
            Ink::Quiet => return Style::new().add_modifier(Modifier::DIM),
            Ink::Ready => Color::Green,
            Ink::InProgress | Ink::Hint => Color::Yellow,
            Ink::Blocker => Color::Magenta,
            Ink::Freed => Color::Cyan,
            Ink::Belongs => Color::Blue,
            Ink::Warning => Color::Red,
        };
        if self.has_colours {
            Style::new().fg(colour)
        } else {
            Style::new()
        }
    }

    pub fn bold(self, ink: Ink) -> Style {
        self.ink(ink).add_modifier(Modifier::BOLD)
    }

    /// The mark of a state, in its colour.
    pub fn mark(self, state: State) -> Span<'static> {
        Span::styled(mark(state), self.ink(ink(state)))
    }

    /// The title of a ticket: dim once it is closed.
    pub fn title(self, state: State) -> Style {
        self.ink(if state.is_closed() {
            Ink::Quiet
        } else {
            Ink::Plain
        })
    }

    /// `~#12 +2`, or `?#12` if the text names a blocker GitHub does not know.
    pub fn text_link(self, text_link: &TextLink) -> Span<'static> {
        let (mark, ink) = if text_link.names_blocker {
            (NAMES_BLOCKER, Ink::Hint)
        } else {
            (TEXT_LINK, Ink::Quiet)
        };
        let others = match text_link.others {
            0 => String::new(),
            others => format!(" +{others}"),
        };
        Span::styled(
            format!("{mark}#{}{others}", text_link.number),
            self.ink(ink),
        )
    }

    /// The sentence of a hint, with the mark it has in the row.
    pub fn hint(self, hint: &Hint) -> Line<'static> {
        let sentence = hint.to_string();
        match hint {
            Hint::BlockerClosedAs(..) => Line::styled(sentence, self.ink(Ink::Quiet)),
            Hint::OnlyTextNamesBlocker(_) => {
                Line::styled(format!("{NAMES_BLOCKER} {sentence}"), self.ink(Ink::Hint))
            }
            _ => Line::styled(format!("{HINT} {sentence}"), self.ink(Ink::Hint)),
        }
    }
}

pub fn mark(state: State) -> &'static str {
    match state {
        State::Ready => "●",
        State::InProgress => "◐",
        State::Blocked => "○",
        State::Container => "▣",
        State::Closed(Reason::NotPlanned) => "✗",
        State::Closed(_) => "✓",
        State::PretendedClosed => "◇",
        // Nothing more is known, and its name already says that it is elsewhere.
        State::Unknown => " ",
    }
}

fn ink(state: State) -> Ink {
    match state {
        State::Ready => Ink::Ready,
        State::InProgress => Ink::InProgress,
        State::Blocked | State::Unknown => Ink::Plain,
        State::Container => Ink::Belongs,
        State::Closed(_) | State::PretendedClosed => Ink::Quiet,
    }
}

pub fn width(text: &str) -> usize {
    text.width()
}

/// The text without line breaks and other signs that would upset the picture.
pub fn clean(text: &str) -> String {
    let tabs = text.replace('\t', "    ");
    tabs.chars().filter(|c| !c.is_control()).collect()
}

/// The text in at most this many columns, with "…" at the end if something is missing.
pub fn shorten(text: &str, columns: usize) -> String {
    let text = clean(text);
    if text.width() <= columns {
        return text;
    }
    if columns == 0 {
        return String::new();
    }
    let mut short = String::new();
    let mut used = 1;
    for c in text.chars() {
        used += c.width().unwrap_or(0);
        if used > columns {
            break;
        }
        short.push(c);
    }
    let kept = short.trim_end().len();
    short.truncate(kept);
    short.push('…');
    short
}

/// The end of a name in at most this many columns, with "…" in front if something is missing.
pub fn shorten_start(name: &str, columns: usize) -> String {
    if name.width() <= columns {
        return name.into();
    }
    let mut start = name.char_indices().rev().nth(columns.saturating_sub(2));
    let start = start.take().map_or(0, |(at, _)| at);
    format!("…{}", &name[start..])
}

/// The last line of a list that goes on below.
pub fn more(hidden: usize) -> String {
    format!("{MORE} {hidden} more")
}

/// Breaks a text into lines of at most this many columns, at blanks where possible. Its own line
/// breaks and the blanks at the start of a line stay.
pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let mut lines = vec![];
    for line in text.lines() {
        let line = clean(line);
        let mut rest = line.trim_end();
        if rest.is_empty() {
            lines.push(String::new());
        }
        while rest.width() > columns {
            let (mut end, mut used) = (0, 0);
            for (at, c) in rest.char_indices() {
                used += c.width().unwrap_or(0);
                if used > columns {
                    break;
                }
                end = at + c.len_utf8();
            }
            // One sign that is wider than the whole line still has to go somewhere.
            end = end.max(rest.chars().next().map_or(0, char::len_utf8));
            let indent = rest.len() - rest.trim_start().len();
            let fits = rest[end..].starts_with(' ');
            let blank = rest[..end]
                .rfind(' ')
                .filter(|&blank| blank >= indent && blank > 0);
            let cut = if fits { end } else { blank.unwrap_or(end) };
            lines.push(rest[..cut].trim_end().to_owned());
            rest = rest[cut..].trim_start();
        }
        if !rest.is_empty() {
            lines.push(rest.to_owned());
        }
    }
    lines
}

/// Something on the left, a text that is shortened to fit, and something on the right edge.
pub fn row(
    left: Vec<Span<'static>>,
    text: Span<'_>,
    right: Vec<Span<'static>>,
    columns: usize,
) -> Line<'static> {
    let total = |spans: &[Span]| spans.iter().map(Span::width).sum::<usize>();
    let gap = usize::from(!right.is_empty());
    let room = columns.saturating_sub(total(&left) + total(&right) + gap);
    let short = shorten(&text.content, room);
    let blank = room + gap - short.width();
    let mut spans = left;
    spans.push(Span::styled(short, text.style));
    spans.push(Span::raw(" ".repeat(blank)));
    spans.extend(right);
    Line::from(spans)
}

/// A number as people write it: 1,110.
pub fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const STATES: [State; 8] = [
        State::Ready,
        State::InProgress,
        State::Blocked,
        State::Container,
        State::Closed(Reason::Completed),
        State::Closed(Reason::NotPlanned),
        State::PretendedClosed,
        State::Unknown,
    ];

    #[test]
    fn without_colours_no_two_marks_look_the_same() {
        let states = STATES.map(mark);
        let others = [
            CAME_FROM,
            HINT,
            TEXT_LINK,
            NAMES_BLOCKER,
            NEW,
            MORE,
            BEYOND,
            ARROW,
        ];
        let all: BTreeSet<&str> = states.into_iter().chain(others).collect();
        assert_eq!(all.len(), states.len() + others.len());
        assert!(all.iter().all(|mark| *mark == NEW || mark.width() == 1));
    }

    #[test]
    fn with_no_color_nothing_has_a_colour() {
        let look = Look::new(false);
        for state in STATES {
            assert_eq!(look.mark(state).style.fg, None);
        }
        for ink in [
            Ink::Blocker,
            Ink::Freed,
            Ink::Belongs,
            Ink::Hint,
            Ink::Warning,
        ] {
            assert_eq!(look.ink(ink).fg, None);
        }
    }

    #[test]
    fn the_colours_are_one_list() {
        let look = Look::new(true);
        let name = |style: Style| {
            let colour = style
                .fg
                .map_or("the terminal's own".into(), |c| c.to_string());
            let dim = style.add_modifier.contains(Modifier::DIM);
            format!("{colour}{}", if dim { ", dim" } else { "" })
        };
        let mut list: Vec<String> = STATES
            .iter()
            .map(|&state| format!("{state:?}: {}", name(look.mark(state).style)))
            .collect();
        for ink in [
            Ink::Blocker,
            Ink::Freed,
            Ink::Belongs,
            Ink::Hint,
            Ink::Warning,
            Ink::Quiet,
        ] {
            list.push(format!("{ink:?} (line or text): {}", name(look.ink(ink))));
        }
        insta::assert_snapshot!(list.join("\n"));
    }

    #[test]
    fn a_long_text_ends_in_dots() {
        assert_eq!(shorten("Write the reader", 16), "Write the reader");
        assert_eq!(shorten("Write the reader", 11), "Write the…");
        assert_eq!(shorten("日本語のチケット", 6), "日本…");
        assert_eq!(shorten("abc", 0), "");
        assert_eq!(shorten("a\tb\r\u{1b}[31m", 20), "a    b[31m");
    }

    #[test]
    fn a_long_name_keeps_its_end() {
        assert_eq!(shorten_start("other/repo#12", 13), "other/repo#12");
        assert_eq!(shorten_start("other/repo#12", 8), "…repo#12");
    }

    #[test]
    fn lines_break_at_blanks_and_long_words_anywhere() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(
            wrap("## Head\r\n\r\n- a list", 20),
            ["## Head", "", "- a list"]
        );
        assert_eq!(
            wrap("https://example.com/x", 8),
            ["https://", "example.", "com/x"]
        );
        assert_eq!(wrap("    code stays", 10), ["    code", "stays"]);
        assert_eq!(wrap("日本語", 1), ["日", "本", "語"]);
    }

    #[test]
    fn thousands_are_set_apart() {
        assert_eq!(
            [7, 1_110, 1_234_567].map(thousands),
            ["7", "1,110", "1,234,567"]
        );
    }
}

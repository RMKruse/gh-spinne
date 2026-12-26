//! The header and the bottom line, which are the same in both views.

use super::look::{self, Ink};
use super::{App, Over};
use crate::tickets::State;
use jiff::{Timestamp, ZonedDateTime};
use ratatui::text::{Line, Span};

/// How old the tickets are, and what became of the last refresh.
#[derive(Default)]
pub struct Status {
    /// In seconds.
    pub updated: Option<i64>,
    pub is_refreshing: bool,
    /// Why the last refresh failed. Stays until one succeeds.
    pub failed: Option<String>,
    /// Why the closed tickets are still missing.
    pub closed_failed: Option<String>,
}

/// The hint that stays when all others have gone.
const HELP: &str = "? help";

impl App {
    /// The repository, how many tickets are in each state, and what is pretended closed. What
    /// does not fit gets shorter in a fixed order.
    pub(super) fn header(&self, columns: usize) -> Line<'static> {
        let mut shorter = (0..3).map(|step| self.header_in(step));
        let fits = shorter.find(|line| line.width() <= columns);
        fits.unwrap_or_else(|| self.header_in(3))
    }

    fn header_in(&self, step: usize) -> Line<'static> {
        let look = self.look;
        let name = match self.repo.split_once('/') {
            Some((_, name)) if step >= 3 => name,
            _ => &self.repo,
        };
        let counts = self.tickets.counts();
        let mut spans = vec![Span::styled(name.to_owned(), look.bold(Ink::Plain))];
        for (state, count, word) in [
            (State::Ready, counts.ready, "Ready"),
            (State::InProgress, counts.in_progress, "In progress"),
            (State::Blocked, counts.blocked, "Blocked"),
        ] {
            spans.extend([Span::raw("   "), look.mark(state)]);
            let word = if step >= 2 {
                String::new()
            } else {
                format!(" {word}")
            };
            spans.push(Span::raw(format!(" {count}{word}")));
        }
        let pretended = self.tickets.pretended();
        if !pretended.is_empty() {
            let names: Vec<String> = pretended
                .iter()
                .map(|number| format!("#{number}"))
                .collect();
            let names = match names.len() {
                count if count > 1 && step >= 1 => format!("{count} tickets"),
                _ => names.join(" "),
            };
            spans.push(Span::styled(
                format!("   if closed: {names}"),
                look.bold(Ink::Hint),
            ));
        }
        Line::from(spans)
    }

    /// The repository, the age of its tickets, and a message or the most important keys.
    pub(super) fn bottom_line(&self, columns: usize, now: &ZonedDateTime) -> Line<'static> {
        let look = self.look;
        let repo = &self.repo;
        let ages = match (self.status.updated, self.first_load) {
            (Some(updated), None) => {
                let time = self.time(updated, now);
                [
                    format!("{repo} · updated {time}"),
                    format!("{repo} · {time}"),
                ]
            }
            _ => [format!("{repo} · loading"), repo.clone()],
        };
        let reason = self
            .status
            .failed
            .as_ref()
            .or(self.status.closed_failed.as_ref());
        // Before the open tickets are there, nothing is refreshed.
        let reason = reason.filter(|_| self.first_load.is_none());
        let failed = if reason.is_some() {
            " · refresh failed"
        } else {
            ""
        };
        let reason = reason.filter(|reason| !reason.is_empty());
        let reason = reason
            .map(|reason| format!(": {}", look::clean(reason)))
            .unwrap_or_default();
        let refreshing = self.status.is_refreshing && self.first_load.is_none();
        let refreshing = if refreshing { " · refreshing" } else { "" };
        let warning = look.ink(Ink::Warning);
        let line = |age: &str, reason: &str, refreshing: &str, right: String| {
            let left = vec![
                Span::raw(age.to_owned()),
                Span::styled(format!("{failed}{reason}"), warning),
                Span::raw(refreshing.to_owned()),
            ];
            let used: usize = left.iter().map(Span::width).sum::<usize>() + look::width(&right);
            let gap = columns.saturating_sub(used);
            let is_there = right.is_empty() || gap >= 2;
            let mut spans = left;
            spans.push(Span::raw(" ".repeat(gap)));
            spans.push(Span::raw(right));
            (used <= columns && is_there).then(|| Line::from(spans))
        };
        let rights: Vec<String> = match &self.message {
            Some(message) => vec![look::clean(message)],
            None => self.hints(),
        };
        let last = rights.last().cloned().unwrap_or_default();
        // First the hints go one by one, then the age gets shorter, then the reason goes.
        let mut tries = rights
            .iter()
            .map(|right| (&ages[0], reason.as_str(), refreshing, right));
        if let Some(line) = tries.find_map(|(age, reason, refreshing, right)| {
            line(age, reason, refreshing, right.clone())
        }) {
            return line;
        }
        for reason in [reason.as_str(), ""] {
            for refreshing in [refreshing, ""] {
                if let Some(line) = line(&ages[1], reason, refreshing, last.clone()) {
                    return line;
                }
            }
        }
        // Only the start of the message, or nothing at all.
        let used = look::width(&ages[1]) + look::width(failed) + 2;
        let rest = look::shorten(&last, columns.saturating_sub(used));
        let rest = if self.message.is_some() {
            rest
        } else {
            String::new()
        };
        line(&ages[1], "", "", rest).unwrap_or_else(|| {
            Line::from(vec![
                Span::raw(ages[1].clone()),
                Span::styled(failed, warning),
            ])
        })
    }

    /// When the tickets were refreshed, with the date if that was not today.
    fn time(&self, seconds: i64, now: &ZonedDateTime) -> String {
        let time = Timestamp::from_second(seconds).unwrap_or_default();
        let time = time.to_zoned_datetime(now.time_zone().clone());
        let form = if time.date() == now.date() {
            "%H:%M"
        } else {
            "%Y-%m-%d %H:%M"
        };
        time.strftime(form).to_string()
    }

    /// The key hints, first all of them and then fewer and fewer, down to the help.
    fn hints(&self) -> Vec<String> {
        let mut hints: Vec<&str> = match (&self.over, &self.web) {
            _ if self.first_load.is_some() => return vec!["q quit".into()],
            (Some(Over::Search(_)), _) => vec!["Enter open", "Esc close"],
            (Some(Over::Limit(_)), _) => vec!["Enter on or off", "Esc close"],
            (Some(Over::Help(_)), _) => vec!["Esc close", "q quit"],
            (None, Some(_)) => {
                vec![
                    "Enter centre",
                    "Backspace back",
                    "Esc Flow",
                    "/ find",
                    HELP,
                    "q quit",
                ]
            }
            (None, None) if self.flow.has_rows() => {
                let mut hints = vec![
                    "Enter Web",
                    "Space pretend closed",
                    "/ find",
                    HELP,
                    "q quit",
                ];
                if !self.tickets.pretended().is_empty() {
                    hints.insert(2, "u undo");
                }
                hints
            }
            (None, None) => {
                let mut hints = vec!["r refresh", HELP, "q quit"];
                if !self.tickets.all().is_empty() {
                    hints.insert(1, "/ find");
                }
                hints
            }
        };
        let mut all = vec![hints.join(" · ")];
        while hints.len() > 1 {
            // The last one goes first, but never the help.
            let last = hints.iter().rposition(|&hint| hint != HELP).unwrap_or(0);
            hints.remove(last);
            all.push(hints.join(" · "));
        }
        all
    }
}

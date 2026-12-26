//! What both views say about one chosen ticket.

use super::look::{self, Ink, Look};
use crate::tickets::{Name, Neighbour, Reason, State, Tickets, Waits};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

/// The mark, number and title of a ticket, whole.
pub fn title(
    look: Look,
    state: State,
    name: &Name,
    title: &str,
    columns: usize,
) -> Vec<Line<'static>> {
    let lines = look::wrap(&format!("{name} {title}"), columns.saturating_sub(2));
    let bold = look.title(state).add_modifier(Modifier::BOLD);
    let mut first = true;
    lines
        .into_iter()
        .map(|line| {
            let mark = if first {
                look.mark(state)
            } else {
                Span::raw(" ")
            };
            first = false;
            Line::from(vec![mark, Span::raw(" "), Span::styled(line, bold)])
        })
        .collect()
}

/// State, labels, milestone and Container of a known ticket.
pub fn facts(tickets: &Tickets, number: u64, columns: usize) -> Vec<Line<'static>> {
    let Some(ticket) = tickets.ticket(number) else {
        return vec![];
    };
    let state = tickets.state(number);
    let mut facts = vec![in_words(state).to_owned()];
    if state == State::Container {
        let subs = &ticket.sub_tickets;
        facts.push(format!(
            "{} of {} sub-tickets closed",
            subs.closed, subs.total
        ));
    }
    if !ticket.assignees.is_empty() {
        facts.push(format!("assigned to {}", ticket.assignees.join(", ")));
    }
    if !ticket.labels.is_empty() {
        facts.push(ticket.labels.join(", "));
    }
    facts.extend(ticket.milestone.clone());
    if let Some(container) = &ticket.container {
        let state = match container.name.elsewhere {
            None if tickets.ticket(container.name.number).is_some() => {
                tickets.state(container.name.number)
            }
            _ if container.standing.is_open() => State::Container,
            _ => State::Closed(Reason::Completed),
        };
        facts.push(format!("part of {} {}", look::mark(state), container.name));
    }
    plain(&facts.join(" · "), columns)
}

/// All that is known about a ticket without an entry of its own.
pub fn far_facts(neighbour: &Neighbour, columns: usize) -> Vec<Line<'static>> {
    let state = in_words(neighbour.state);
    let place = match &neighbour.name.elsewhere {
        Some(repo) => format!("in {repo}, o opens it in the browser"),
        None => "not loaded, Enter loads it".into(),
    };
    plain(&format!("{state} · {place}"), columns)
}

pub fn hints(tickets: &Tickets, look: Look, number: u64, columns: usize) -> Vec<Line<'static>> {
    let hints = tickets.hints(number);
    let lines = hints.iter().flat_map(|hint| {
        let line = look.hint(hint);
        let style = line.style;
        look::wrap(&line.to_string(), columns)
            .into_iter()
            .map(move |line| Line::styled(line, style))
    });
    lines.collect()
}

/// The ticket's own text, as it was written.
pub fn text(tickets: &Tickets, number: u64, columns: usize) -> Vec<Line<'static>> {
    let ticket = tickets.ticket(number);
    ticket.map_or(vec![], |ticket| plain(ticket.text.trim_end(), columns))
}

/// What the ticket waits for and what it frees.
pub fn links(tickets: &Tickets, look: Look, number: u64, columns: usize) -> Vec<Line<'static>> {
    let mut lines = vec![];
    let mut add = |text: String, ink| {
        let style = look.ink(ink);
        let wrapped = look::wrap(&text, columns).into_iter();
        lines.extend(wrapped.map(|line| Line::styled(line, style)));
    };
    let waits = tickets.waits_for(number);
    if !waits.on.is_empty() || waits.unreadable > 0 {
        add(format!("Waits for {}", names(&waits, None)), Ink::Blocker);
    }
    let frees = tickets.frees(number);
    let at_once: Vec<String> = frees
        .at_once
        .iter()
        .map(|freed| format!("#{freed}"))
        .collect();
    match (at_once.is_empty(), frees.later.len()) {
        (true, 0) => {}
        (true, later) => add(format!("Frees {later} later"), Ink::Freed),
        (false, 0) => add(format!("Frees {} at once", at_once.join(" ")), Ink::Freed),
        (false, later) => add(
            format!("Frees {} at once, {later} later", at_once.join(" ")),
            Ink::Freed,
        ),
    }
    lines
}

/// The names of blockers, without one that needs no mention.
pub fn names(waits: &Waits, without: Option<u64>) -> String {
    let without = without.map(Name::here);
    let others = waits
        .on
        .iter()
        .filter(|name| Some(*name) != without.as_ref());
    let mut names: Vec<String> = others.map(Name::to_string).collect();
    if waits.unreadable > 0 {
        names.push(format!("+{} you cannot see", waits.unreadable));
    }
    names.join(" ")
}

pub fn in_words(state: State) -> &'static str {
    match state {
        State::Ready => "Ready",
        State::InProgress => "In progress",
        State::Blocked => "Blocked",
        State::Container => "Container",
        State::Closed(Reason::Completed) => "Closed",
        State::Closed(Reason::NotPlanned) => "Closed as not planned",
        State::Closed(Reason::Duplicate) => "Closed as a duplicate",
        State::PretendedClosed => "Pretended closed",
        State::Unknown => "Open",
    }
}

pub fn plain(text: &str, columns: usize) -> Vec<Line<'static>> {
    look::wrap(text, columns)
        .into_iter()
        .map(Line::from)
        .collect()
}

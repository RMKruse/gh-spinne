//! Text links, read from a ticket's own text.

use std::collections::BTreeSet;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Every ticket the text links to.
    pub all: BTreeSet<u64>,
    /// Those it names as blockers.
    pub blockers: BTreeSet<u64>,
}

/// `repos` are the names of this repository, as `owner/repo`.
pub fn links(text: &str, repos: &[String]) -> Found {
    let mut found = Found::default();
    // Most texts link to nothing, and there can be thousands of them.
    if !text.contains('#') && !text.contains("/issues/") {
        return found;
    }
    let mut under_blocked_by = false;
    for line in without_code(text).lines() {
        if let Some(heading) = heading(line) {
            under_blocked_by = heading.eq_ignore_ascii_case("blocked by");
        }
        let numbers = links_in_line(line, repos);
        if (under_blocked_by && is_list_item(line)) || starts_with_blocked_by(line) {
            found.blockers.extend(&numbers);
        }
        found.all.extend(numbers);
    }
    found
}

fn heading(line: &str) -> Option<&str> {
    let line = line.trim();
    let title = line.trim_start_matches('#');
    let is_heading =
        (1..=6).contains(&(line.len() - title.len())) && title.starts_with(char::is_whitespace);
    is_heading.then(|| title.trim_matches(|c: char| c.is_whitespace() || "#:*_".contains(c)))
}

fn is_list_item(line: &str) -> bool {
    let line = line.trim_start();
    let after = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let after = if after.len() < line.len() {
        after.strip_prefix(['.', ')'])
    } else {
        line.strip_prefix(['-', '*', '+'])
    };
    after.is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

fn starts_with_blocked_by(line: &str) -> bool {
    const WORDS: &str = "blocked by";
    let line = line.trim_start().trim_start_matches(['*', '_']);
    let Some(start) = line.get(..WORDS.len()) else {
        return false;
    };
    start.eq_ignore_ascii_case(WORDS)
        && !line[WORDS.len()..].starts_with(|c: char| c.is_alphanumeric())
}

fn links_in_line(line: &str, repos: &[String]) -> Vec<u64> {
    const ADDRESS: &str = "https://github.com/";
    let mut numbers = vec![];
    for (at, _) in line.match_indices('#') {
        let before = &line[..at];
        let stands_alone = !before.ends_with(|c: char| c.is_alphanumeric() || "_/".contains(c));
        if (stands_alone || ends_with_repo(before, repos))
            && let Some(number) = number_at(&line[at + 1..])
        {
            numbers.push(number);
        }
    }
    for (at, _) in line.match_indices(ADDRESS) {
        let rest = &line[at + ADDRESS.len()..];
        let number = repos.iter().find_map(|repo| {
            let start = rest.get(..repo.len())?;
            let number = rest[repo.len()..].strip_prefix("/issues/")?;
            start
                .eq_ignore_ascii_case(repo)
                .then(|| number_at(number))?
        });
        numbers.extend(number);
    }
    numbers
}

/// Whether `owner/repo` stands at the end, as a name of its own and not as part of a longer one.
fn ends_with_repo(before: &str, repos: &[String]) -> bool {
    repos.iter().any(|repo| {
        let Some(start) = before.len().checked_sub(repo.len()) else {
            return false;
        };
        before
            .get(start..)
            .is_some_and(|end| end.eq_ignore_ascii_case(repo))
            && !before[..start].ends_with(|c: char| c.is_alphanumeric() || "_-./".contains(c))
    })
}

/// The number at the start, if no letter, digit or `_` is glued to it.
fn number_at(text: &str) -> Option<u64> {
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = &text[..text.len() - rest.len()];
    if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    digits.parse().ok()
}

/// The text with blanks in place of code blocks and code between backticks.
fn without_code(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    // Backticks only pair up within a paragraph, a heading or a list item.
    let mut passage = String::new();
    let mut fence: Option<(char, usize)> = None;
    let mut in_list = false;
    let mut after_blank = true;
    let mut in_indented_code = false;
    for line in text.lines() {
        let mark = fence_mark(line);
        if let Some((kind, length)) = fence {
            if mark.is_some_and(|(k, l, info)| k == kind && l >= length && info.is_empty()) {
                fence = None;
            }
            clean.push('\n');
            continue;
        }
        if let Some((kind, length, info)) = mark
            && !(kind == '`' && info.contains('`'))
        {
            fence = Some((kind, length));
            blank_out_spans(&mut passage, &mut clean);
            clean.push('\n');
            continue;
        }
        if line.trim().is_empty() {
            blank_out_spans(&mut passage, &mut clean);
            clean.push('\n');
            after_blank = true;
            continue;
        }
        let is_indented = line.starts_with("    ") || line.starts_with('\t');
        in_indented_code = is_indented && !in_list && (after_blank || in_indented_code);
        after_blank = false;
        if in_indented_code {
            clean.push('\n');
            continue;
        }
        let is_item = is_list_item(line);
        in_list = is_item || (in_list && line.starts_with("  ")) || (in_list && is_indented);
        if is_item || heading(line).is_some() {
            blank_out_spans(&mut passage, &mut clean);
        }
        passage.push_str(line);
        passage.push('\n');
        if heading(line).is_some() {
            blank_out_spans(&mut passage, &mut clean);
        }
    }
    blank_out_spans(&mut passage, &mut clean);
    clean
}

/// The kind and length of a line of ``` or ~~~, and what stands behind it.
fn fence_mark(line: &str) -> Option<(char, usize, &str)> {
    let line = line.trim_start_matches(|c: char| c.is_whitespace() || c == '>');
    let kind = line.chars().next().filter(|c| "`~".contains(*c))?;
    let info = line.trim_start_matches(kind);
    let length = line.len() - info.len();
    (length >= 3).then(|| (kind, length, info.trim()))
}

/// Moves a passage over, with blanks in place of everything between equally long runs of
/// backticks.
fn blank_out_spans(passage: &mut String, clean: &mut String) {
    let mut rest = passage.as_str();
    while let Some(start) = rest.find('`') {
        let (before, code) = rest.split_at(start);
        clean.push_str(before);
        let inner = code.trim_start_matches('`');
        let length = code.len() - inner.len();
        match closing_run(inner, length) {
            Some(end) => {
                let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
                clean.extend(inner[..end].chars().map(blank));
                clean.push(' ');
                rest = &inner[end + length..];
            }
            None => {
                clean.push_str(&code[..length]);
                rest = inner;
            }
        }
    }
    clean.push_str(rest);
    passage.clear();
}

/// Where the next run of exactly this many backticks starts.
fn closing_run(text: &str, length: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        let start = at + found;
        let run = text[start..].len() - text[start..].trim_start_matches('`').len();
        if run == length {
            return Some(start);
        }
        at = start + run;
    }
    None
}

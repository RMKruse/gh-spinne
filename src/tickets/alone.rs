//! `tickets` stays on its own, so that its rules can be checked by calculation alone.

use std::fs;
use std::path::Path;

/// Other modules, the terminal, files, processes, the network, threads and the clock.
const FORBIDDEN: [&str; 17] = [
    "crate::app",
    "crate::loading",
    "crate::problem",
    "crate::repo",
    "super::super",
    "ratatui",
    "crossterm",
    "jiff",
    "std::fs",
    "std::io",
    "std::env",
    "std::process",
    "std::net",
    "std::thread",
    "std::time",
    "Instant",
    "SystemTime",
];

/// The forbidden names in a source, however they are imported.
fn forbidden_in(source: &str) -> Vec<&'static str> {
    // `use std::{fs, io}` names them as well.
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.chars().filter(|c| !c.is_whitespace()))
        .collect();
    let grouped = ["usestd::{", "usecrate::{"]
        .into_iter()
        .any(|start| code.contains(start));
    let mut found: Vec<&str> = FORBIDDEN
        .into_iter()
        .filter(|name| code.contains(name))
        .collect();
    if grouped {
        found.push("a group of modules, which this check does not read");
    }
    found
}

#[test]
fn tickets_names_no_other_module_and_nothing_outside() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tickets");
    let mut read = 0;
    for file in fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.ends_with("alone.rs") {
            continue;
        }
        let found = forbidden_in(&fs::read_to_string(&path).unwrap());
        assert!(found.is_empty(), "{} names {found:?}", path.display());
        read += 1;
    }
    assert!(read > 5, "only {read} files read");
}

#[test]
fn the_check_finds_what_it_looks_for() {
    assert_eq!(
        forbidden_in("use std::fs;\nuse crate :: app;"),
        ["crate::app", "std::fs"]
    );
    assert_eq!(forbidden_in("use std::{fs, io};").len(), 1);
    assert_eq!(
        forbidden_in("// std::fs\nuse super::Tickets;"),
        [] as [&str; 0]
    );
}

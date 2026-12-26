//! The only checks that talk to GitHub. They run on GitHub, or by hand:
//!
//! - `cargo test real_query -- --ignored` runs the real query on this repository.
//! - `cargo test new_recording -- --ignored` takes a new recording of `vennabers`.

use super::call::{Answer, graphql};
use super::github::GitHub;
use super::{PATIENCE, Problem};
use std::fs;
use std::sync::{Arc, Mutex};

/// The recorded pages, as GitHub sent them.
pub const RECORDING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/vennabers");

fn real(repo: &'static str) -> impl Fn(&str) -> Result<Answer, Problem> {
    move |input| graphql(repo, input, PATIENCE)
}

#[test]
#[ignore = "talks to GitHub"]
fn the_real_query_reads_this_repository() {
    let github = GitHub::new("RMKruse/gh-spinne", real("RMKruse/gh-spinne"));
    let map = github.one(1).unwrap().expect("the Map");
    // Only what stays: the first tickets of the Map, all closed, and their dependencies.
    assert!(map.sub_tickets.total >= 15 && map.sub_tickets.closed >= 15);
    let closed = github.all_closed().unwrap().tickets;
    for number in 2..=16 {
        let ticket = closed
            .iter()
            .find(|ticket| ticket.number == number)
            .expect("a closed ticket");
        assert_eq!(ticket.container.as_ref().unwrap().name.to_string(), "#1");
        assert!(map.sub_tickets.order.contains(&ticket.id));
    }
    assert!(closed.iter().any(|ticket| !ticket.blocked_by.is_empty()));
    github.open(&|_, _| {}).unwrap();
    assert_eq!(github.one(999_999).unwrap(), None);
}

#[test]
#[ignore = "talks to GitHub and replaces the recording"]
fn take_a_new_recording_of_vennabers() {
    let pages = Arc::new(Mutex::new(vec![]));
    let github = {
        let (pages, real) = (pages.clone(), real("RMKruse/vennabers"));
        GitHub::new("RMKruse/vennabers", move |input| {
            let answer = real(input)?;
            pages.lock().unwrap().push(answer.output.clone());
            Ok(answer)
        })
    };
    github.open(&|_, _| {}).unwrap();
    github.closed_since("").unwrap();
    let _ = fs::remove_dir_all(RECORDING);
    fs::create_dir_all(RECORDING).unwrap();
    for (count, page) in pages.lock().unwrap().iter().enumerate() {
        fs::write(format!("{RECORDING}/page-{}.json", count + 1), page).unwrap();
    }
}

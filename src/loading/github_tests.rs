//! What GitHub sends, and what becomes of it.

use super::call::Answer;
use super::fake::{FakeGitHub, failed, too_expensive};
use super::github::GitHub;
use crate::problem::Problem;
use crate::tickets::made_up::{as_sent, closed, elsewhere, open};
use crate::tickets::{Limit, Reason, Standing, Ticket, Tickets};
use serde_json::json;
use std::sync::Mutex;

const REPO: &str = "owner/repo";

fn github(fake: &FakeGitHub) -> GitHub {
    let fake = fake.clone();
    GitHub::new(REPO, move |input| fake.answer(input))
}

/// Always gives the same answer.
fn answering(answer: Result<Answer, Problem>) -> GitHub {
    GitHub::new(REPO, move |_| answer.clone())
}

fn answer(output: &str, error: &str, code: i32) -> Result<Answer, Problem> {
    Ok(Answer {
        output: output.into(),
        error: error.into(),
        code: Some(code),
    })
}

fn numbers(tickets: &[Ticket]) -> Vec<u64> {
    let mut numbers: Vec<u64> = tickets.iter().map(|ticket| ticket.number).collect();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

fn many(count: u64, make: impl Fn(u64) -> crate::tickets::made_up::MadeUp) -> Vec<Ticket> {
    as_sent((1..=count).map(make).collect())
}

fn sizes(fake: &FakeGitHub) -> Vec<u64> {
    let asked = fake.asked.lock().unwrap();
    asked
        .iter()
        .map(|variables| variables["size"].as_u64().unwrap())
        .collect()
}

#[test]
fn a_page_becomes_the_tools_own_tickets() {
    let sent = as_sent(vec![
        open(1).title("The Container"),
        open(2)
            .sub_of(1)
            .title("A \"ticket\"")
            .text("Its text")
            .labels(&["bug", "help"])
            .milestone("v1")
            .assigned()
            .blocked_by(&[3])
            .blocked_elsewhere(elsewhere("other/repo", 9, Standing::Open))
            .unreadable_blockers(1),
        closed(3),
    ]);
    let github = github(&FakeGitHub::new(&sent));
    assert_eq!(github.open(&|_, _| {}).unwrap().tickets, sent[..2]);
    assert_eq!(github.all_closed().unwrap().tickets[0], sent[2]);
}

#[test]
fn one_page_is_enough_for_a_normal_repository() {
    let fake = FakeGitHub::new(&many(100, open));
    assert_eq!(github(&fake).open(&|_, _| {}).unwrap().tickets.len(), 100);
    assert_eq!(sizes(&fake), [100]);
}

#[test]
fn many_open_tickets_are_loaded_from_both_ends_with_progress() {
    let fake = FakeGitHub::new(&many(450, open));
    let progress = Mutex::new(vec![]);
    let loaded = github(&fake)
        .open(&|loaded, total| progress.lock().unwrap().push((loaded, total)))
        .unwrap();
    assert_eq!(numbers(&loaded.tickets), (1..=450).collect::<Vec<_>>());
    assert_eq!(
        *progress.lock().unwrap(),
        [(100, 450), (300, 450), (450, 450)]
    );
    let asked = fake.asked.lock().unwrap();
    let from_the_end = asked
        .iter()
        .filter(|v| v["order"]["direction"] == "DESC")
        .count();
    assert_eq!((asked.len(), from_the_end), (5, 2));
}

#[test]
fn closed_tickets_are_loaded_from_both_ends_at_once() {
    let fake = FakeGitHub::new(&many(350, closed));
    let loaded = github(&fake).all_closed().unwrap();
    assert_eq!(numbers(&loaded.tickets), (1..=350).collect::<Vec<_>>());
    assert!(!loaded.older_left_out);
}

#[test]
fn of_very_many_closed_tickets_only_the_most_recently_changed_are_loaded() {
    // The lower the number, the more recent the change.
    let fake = FakeGitHub::new(&many(5_150, |n| {
        closed(n).updated(&format!("2026-01-01T00:{:06}Z", 10_000 - n))
    }));
    let loaded = github(&fake).all_closed().unwrap();
    assert_eq!(numbers(&loaded.tickets), (1..=5_000).collect::<Vec<_>>());
    assert!(loaded.older_left_out);
    assert_eq!(loaded.seen, "2026-01-01T00:009999Z");
}

#[test]
fn a_refresh_asks_only_for_closed_tickets_that_changed() {
    let fake = FakeGitHub::new(&as_sent(vec![
        closed(1).updated("2026-12-01T00:00:00Z"),
        closed(2).updated("2026-12-02T00:00:00Z"),
        closed(3).updated("2026-12-03T00:00:00Z"),
        open(4).updated("2026-12-04T00:00:00Z"),
    ]));
    let changed = github(&fake).closed_since("2026-12-02T00:00:00Z").unwrap();
    assert_eq!(numbers(&changed), [2, 3]);
}

#[test]
fn a_page_with_holes_is_asked_for_again_with_50_then_25_tickets() {
    let mut fake = FakeGitHub::new(&many(60, open));
    fake.largest_page = 25;
    let loaded = github(&fake).open(&|_, _| {}).unwrap();
    assert_eq!(numbers(&loaded.tickets), (1..=60).collect::<Vec<_>>());
    assert_eq!(sizes(&fake)[..3], [100, 50, 25]);
    let asked = fake.asked.lock().unwrap();
    assert!(
        asked[..3]
            .iter()
            .all(|variables| variables["after"].is_null())
    );
}

#[test]
fn a_page_that_stays_too_expensive_is_a_failure() {
    let problem = answering(Ok(too_expensive())).open(&|_, _| {}).unwrap_err();
    assert_eq!(
        problem.short(),
        "gh: Resource limits for this query exceeded."
    );
}

#[test]
fn a_list_that_is_cut_off_is_completed() {
    let sent = as_sent(vec![open(1), open(2), open(3).blocked_by(&[1, 2])]);
    let mut whole = super::fake::node(&sent[2]);
    let second = whole["blockedBy"]["nodes"]
        .as_array_mut()
        .unwrap()
        .pop()
        .unwrap();
    whole["blockedBy"]["pageInfo"] = json!({"hasNextPage": true, "endCursor": "half"});
    let fake = FakeGitHub::with_nodes(REPO, vec![whole]);
    let github = GitHub::new(REPO, move |input| {
        if !input.contains("query Rest") {
            return fake.answer(input);
        }
        assert!(input.contains("half") && input.contains("I_3"));
        let rest = json!({"totalCount": 2, "pageInfo": {"hasNextPage": false, "endCursor": null},
            "nodes": [second]});
        answer(
            &json!({"data": {"node": {"blockedBy": rest, "blocking": null}}}).to_string(),
            "",
            0,
        )
    });
    assert_eq!(github.open(&|_, _| {}).unwrap().tickets[0], sent[2]);
}

#[test]
fn a_single_ticket_can_be_fetched() {
    let sent = as_sent(vec![closed(7), open(8).blocked_by(&[7])]);
    let github = github(&FakeGitHub::new(&sent));
    assert_eq!(github.one(7).unwrap().as_ref(), Some(&sent[0]));
    assert_eq!(github.one(9).unwrap(), None);
}

#[test]
fn a_renamed_repository_still_knows_its_own_tickets() {
    let mut sent = as_sent(vec![open(1), open(2).blocked_by(&[1])]);
    let mut nodes: Vec<_> = sent.iter().map(super::fake::node).collect();
    nodes[1]["blockedBy"]["nodes"][0]["repository"]["nameWithOwner"] = json!("new/name");
    let fake = FakeGitHub::with_nodes("new/name", vec![nodes.remove(1)]);
    let loaded = github(&fake).open(&|_, _| {}).unwrap();
    assert_eq!(loaded.repo, "new/name");
    assert_eq!(loaded.tickets, [sent.remove(1)]);
}

#[test]
fn what_you_may_not_read_does_not_spoil_a_page() {
    let sent = as_sent(vec![open(1).unreadable_blockers(1)]);
    let mut node = super::fake::node(&sent[0]);
    node["blockedBy"]["nodes"] = json!([null]);
    let data = json!({"repository": {"nameWithOwner": REPO, "hasIssuesEnabled": true, "issues": {
        "totalCount": 1, "pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": [node]}}});
    let error = json!({"type": "FORBIDDEN", "message": "Resource protected by SAML",
        "path": ["repository", "issues", "nodes", 0, "blockedBy", "nodes", 0]});
    let loaded = answering(Ok(failed(data, error))).open(&|_, _| {}).unwrap();
    assert_eq!(loaded.tickets, sent);
}

#[test]
fn every_failure_of_gh_has_its_text_and_code() {
    let no_repository = |error| Ok(failed(json!({"repository": null}), error));
    let off = |parent: &str| {
        let parent = match parent {
            "" => json!(null),
            name => json!({"nameWithOwner": name}),
        };
        let repository = json!({"nameWithOwner": REPO, "hasIssuesEnabled": false,
            "parent": parent, "issues": {"totalCount": 0, "nodes": [],
            "pageInfo": {"hasNextPage": false, "endCursor": null}}});
        answer(
            &json!({"data": {"repository": repository}}).to_string(),
            "",
            0,
        )
    };
    let table: Vec<(Result<Answer, Problem>, &str, u8)> = vec![
        (
            answer(
                "",
                "To get started with GitHub CLI, please run:  gh auth login\n",
                4,
            ),
            "Not logged in to GitHub.\nRun: gh auth login",
            4,
        ),
        (
            answer(
                r#"{"message":"Bad credentials"}"#,
                "gh: Bad credentials (HTTP 401)\n",
                1,
            ),
            "Not logged in to GitHub.\nRun: gh auth login",
            4,
        ),
        (
            answer(
                "",
                "error connecting to api.github.com\ncheck your internet connection\n",
                1,
            ),
            "No connection to GitHub, and no saved tickets of owner/repo.\n\
             Start again when you are online.",
            1,
        ),
        (
            answer(
                "",
                "Post \"https://api.github.com/graphql\": dial tcp: connection refused\n",
                1,
            ),
            "No connection to GitHub, and no saved tickets of owner/repo.\n\
             Start again when you are online.",
            1,
        ),
        (
            no_repository(json!({"type": "NOT_FOUND", "path": ["repository"],
                "message": "Could not resolve to a Repository with the name 'owner/repo'."})),
            "owner/repo does not exist, or your login cannot read it.\n\
             gh auth status shows which login is active.",
            1,
        ),
        (off(""), "Issues are switched off in owner/repo.", 1),
        (
            off("other/repo"),
            "Issues are switched off in owner/repo.\n\
             It is a fork of other/repo. To see the tickets there, run: \
             gh repo set-default other/repo",
            1,
        ),
        (
            Err(Problem::GhMissing),
            "gh was not found.\nInstall it from https://cli.github.com",
            1,
        ),
        (
            no_repository(json!({"type": "RATE_LIMITED", "message": "API rate limit exceeded"})),
            "Could not load the tickets of owner/repo:\ngh: API rate limit exceeded",
            1,
        ),
        (
            answer("<html>", "gh: HTTP 502\n", 1),
            "Could not load the tickets of owner/repo:\ngh: HTTP 502",
            1,
        ),
    ];
    for (answer, text, code) in table {
        let problem = answering(answer).open(&|_, _| {}).unwrap_err();
        assert_eq!((problem.long().as_str(), problem.exit_code()), (text, code));
    }
}

#[test]
fn a_reason_github_may_add_later_counts_as_completed() {
    let sent = as_sent(vec![closed(1)]);
    let mut node = super::fake::node(&sent[0]);
    node["stateReason"] = json!("SOMETHING_NEW");
    let loaded = github(&FakeGitHub::with_nodes(REPO, vec![node]))
        .all_closed()
        .unwrap();
    assert_eq!(
        loaded.tickets[0].standing,
        Standing::Closed(Reason::Completed)
    );
}

/// The expected list was calculated once by a separate script and compared by hand with the table
/// in https://github.com/RMKruse/gh-spinne/issues/5 and its correction in issue 6.
#[test]
fn the_recording_of_vennabers_is_read_and_put_in_order() {
    let fake = FakeGitHub::vennabers();
    let github = GitHub::new("RMKruse/vennabers", move |input| fake.answer(input));
    let mut tickets = Tickets::new("RMKruse/vennabers");
    tickets.take_open(github.open(&|_, _| {}).unwrap().tickets);
    let closed = github.all_closed().unwrap();
    tickets.take_all_closed(closed.tickets, closed.older_left_out, &closed.seen);
    assert_eq!(tickets.all().len(), 167);
    let counts = tickets.counts();
    assert_eq!(
        (counts.ready, counts.in_progress, counts.blocked),
        (7, 0, 20)
    );
    let mut lines = vec![];
    for group in tickets.start_list(&Limit::default()).groups {
        lines.push(
            group
                .container
                .map_or("-".into(), |heading| heading.name.to_string()),
        );
        for row in group.rows {
            lines.push(format!(
                "{} {} {}",
                row.number, row.frees.at_once, row.frees.later
            ));
        }
    }
    let expected = [
        "#169", "123 1 17", "164 1 15", "106 0 11", "172 0 1", "133 0 1", "-", "79 1 1", "#162",
        "109 1 0",
    ];
    assert_eq!(lines, expected);
}

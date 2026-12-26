//! When tickets are loaded, refreshed and saved.

use super::fake::FakeGitHub;
use super::saved::Saved;
use super::*;
use crate::tickets::ClosedTickets;
use crate::tickets::made_up::{as_sent, closed, open};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

const REPO: &str = "owner/repo";
const DAY: i64 = 24 * 60 * 60;

/// One start of the tool: takes in what arrives, as the main loop does.
struct Start {
    loading: Loading,
    news: Receiver<News>,
    tickets: Tickets,
}

fn place(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("gh-spinne-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn start(fake: &FakeGitHub, folder: &std::path::Path, now: i64) -> Start {
    start_with(fake, folder, now, Duration::from_secs(1_000))
}

fn start_with(fake: &FakeGitHub, folder: &std::path::Path, now: i64, every: Duration) -> Start {
    let (send, news) = channel();
    let github = {
        let fake = fake.clone();
        GitHub::new(REPO, move |input| fake.answer(input))
    };
    let (loading, saved) = Loading::start_with(
        Setup {
            repo: REPO.into(),
            github,
            saved: Saved::new(Some(folder.into()), REPO),
            send: Box::new(move |news| send.send(news).unwrap_or_default()),
            now: Box::new(move || now),
        },
        every,
    );
    let mut tickets = Tickets::new(REPO);
    if let Some(saved) = saved {
        tickets.take_saved(saved.tickets, saved.closed);
    }
    Start {
        loading,
        news,
        tickets,
    }
}

impl Start {
    /// Waits for the next piece of news that changes tickets, or for a failure.
    fn take(&mut self) -> &'static str {
        loop {
            let news = self
                .news
                .recv_timeout(Duration::from_secs(5))
                .expect("news");
            let name = match news {
                News::Open { open, times } => {
                    self.tickets.take_open(open.tickets);
                    self.loading.keep(&times, &self.tickets);
                    "open"
                }
                News::AllClosed { closed, times } => {
                    let AllClosed {
                        tickets,
                        older_left_out,
                        seen,
                    } = closed;
                    self.tickets.take_all_closed(tickets, older_left_out, &seen);
                    self.loading.keep(&times, &self.tickets);
                    "closed"
                }
                News::Refreshed {
                    open,
                    changed,
                    times,
                } => {
                    self.tickets.take_refresh(open.tickets, changed);
                    self.loading.keep(&times, &self.tickets);
                    "refreshed"
                }
                News::Failed(_) => "failed",
                _ => continue,
            };
            return name;
        }
    }

    fn take_two(&mut self) -> [&'static str; 2] {
        let mut two = [self.take(), self.take()];
        two.sort_unstable();
        two
    }

    fn numbers(&self) -> Vec<u64> {
        self.tickets
            .all()
            .iter()
            .map(|ticket| ticket.number)
            .collect()
    }
}

#[test]
fn the_first_start_loads_open_and_closed_tickets() {
    let fake = FakeGitHub::new(&as_sent(vec![open(1), closed(2)]));
    let mut first = start(&fake, &place("first"), 0);
    assert_eq!(first.numbers(), [] as [u64; 0]);
    assert_eq!(first.take_two(), ["closed", "open"]);
    assert_eq!(first.numbers(), [1, 2]);
    assert_eq!(first.tickets.closed(), ClosedTickets::All);
}

#[test]
fn a_later_start_has_its_tickets_at_once_and_refreshes() {
    let folder = place("later");
    let fake = FakeGitHub::new(&as_sent(vec![open(1), open(2), closed(3)]));
    start(&fake, &folder, 0).take_two();
    // Ticket 1 was closed, ticket 2 is gone, ticket 4 is new.
    fake.replace(&as_sent(vec![
        closed(1).updated("2026-12-20T00:00:00Z"),
        closed(3),
        open(4),
    ]));
    let mut later = start(&fake, &folder, DAY);
    assert_eq!(later.numbers(), [1, 2, 3]);
    assert_eq!(later.take(), "refreshed");
    assert_eq!(later.numbers(), [1, 3, 4]);
    assert!(!later.tickets.ticket(1).unwrap().standing.is_open());
}

#[test]
fn a_full_load_follows_only_if_the_last_one_is_more_than_7_days_old() {
    let folder = place("full");
    let fake = FakeGitHub::new(&as_sent(vec![open(1), closed(2), closed(3)]));
    start(&fake, &folder, 0).take_two();
    fake.replace(&as_sent(vec![open(1), closed(3)]));
    let mut after_7_days = start(&fake, &folder, 7 * DAY);
    after_7_days.take();
    assert_eq!(
        after_7_days.numbers(),
        [1, 2, 3],
        "a refresh does not notice that a closed ticket is gone"
    );
    let mut later = start(&fake, &folder, 7 * DAY + 1);
    assert_eq!(later.take_two(), ["closed", "refreshed"]);
    assert_eq!(later.numbers(), [1, 3]);
}

#[test]
fn closed_tickets_that_never_arrived_are_loaded_at_the_next_start() {
    let folder = place("interrupted");
    let sent = as_sent(vec![open(1), closed(2)]);
    let fake = FakeGitHub::new(&sent);
    let mut tickets = Tickets::new(REPO);
    tickets.take_open(vec![sent[0].clone()]);
    let times = Times {
        refreshed_at: Some(0),
        full_at: None,
        seen: None,
    };
    let saved = Saved::new(Some(folder.clone()), REPO);
    saved
        .write(&times, tickets.closed(), tickets.all())
        .unwrap();
    let mut next = start(&fake, &folder, 10);
    assert_eq!(next.numbers(), [1]);
    assert_eq!(next.tickets.closed(), ClosedTickets::StillLoading);
    assert_eq!(next.take_two(), ["closed", "refreshed"]);
    assert_eq!(next.numbers(), [1, 2]);
}

#[test]
fn it_refreshes_on_its_own_but_not_with_more_than_1000_open_tickets() {
    let every = Duration::from_millis(40);
    let few = FakeGitHub::new(&as_sent(vec![open(1)]));
    let mut small = start_with(&few, &place("small"), 0, every);
    small.take_two();
    assert_eq!(small.take(), "refreshed");
    assert_eq!(small.take(), "refreshed");

    let many = FakeGitHub::new(&as_sent((1..=1_001).map(open).collect()));
    let mut large = start_with(&many, &place("large"), 0, every);
    large.take_two();
    assert!(large.news.recv_timeout(every * 8).is_err());
    large.loading.refresh();
    assert_eq!(large.take(), "refreshed");
}

#[test]
fn a_lost_repository_takes_its_saved_tickets_with_it() {
    let folder = place("lost");
    let fake = FakeGitHub::new(&as_sent(vec![open(1)]));
    start(&fake, &folder, 0).take_two();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    let (send, news) = channel();
    let (_loading, _) = Loading::start_with(
        Setup {
            repo: REPO.into(),
            github: GitHub::new(REPO, |_| Err(Problem::RepoNotFound { repo: REPO.into() })),
            saved: Saved::new(Some(folder.clone()), REPO),
            send: Box::new(move |news| send.send(news).unwrap_or_default()),
            now: Box::new(|| 0),
        },
        Duration::from_secs(1_000),
    );
    assert!(news.iter().any(|news| matches!(news, News::Failed(_))));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}

#[test]
fn a_single_ticket_arrives_or_is_none() {
    let fake = FakeGitHub::new(&as_sent(vec![closed(7)]));
    let start = start(&fake, &place("single"), 0);
    start.loading.fetch(7);
    start.loading.fetch(8);
    let (mut found, mut missing) = (false, false);
    while !(found && missing) {
        match start
            .news
            .recv_timeout(Duration::from_secs(5))
            .expect("news")
        {
            News::One(ticket) => found = ticket.number == 7,
            News::NoTicket(number) => missing = number == 8,
            _ => {}
        }
    }
}

#[test]
fn a_failure_of_the_closed_tickets_is_told_apart() {
    let fake = FakeGitHub::new(&as_sent(vec![open(1), closed(2)]));
    let (send, news) = channel();
    let (_loading, _) = Loading::start_with(
        Setup {
            repo: REPO.into(),
            github: GitHub::new(REPO, move |input| {
                if input.contains("CLOSED") {
                    return Err(Problem::NoNetwork { repo: REPO.into() });
                }
                fake.answer(input)
            }),
            saved: Saved::new(None, REPO),
            send: Box::new(move |news| send.send(news).unwrap_or_default()),
            now: Box::new(|| 0),
        },
        Duration::from_secs(1_000),
    );
    let (mut has_open, mut has_failed) = (false, false);
    while !(has_open && has_failed) {
        match news.recv_timeout(Duration::from_secs(5)).expect("news") {
            News::Open { .. } => has_open = true,
            News::ClosedFailed(_) => has_failed = true,
            News::Failed(problem) => panic!("{problem:?}"),
            _ => {}
        }
    }
}

#[test]
fn nothing_is_saved_before_all_open_tickets_are_there() {
    let folder = place("closed-only");
    let fake = FakeGitHub::new(&as_sent(vec![open(1), closed(2)]));
    let (send, news) = channel();
    let (loading, _) = Loading::start_with(
        Setup {
            repo: REPO.into(),
            github: GitHub::new(REPO, move |input| {
                if input.contains("OPEN") {
                    return Err(Problem::NoNetwork { repo: REPO.into() });
                }
                fake.answer(input)
            }),
            saved: Saved::new(Some(folder.clone()), REPO),
            send: Box::new(move |news| send.send(news).unwrap_or_default()),
            now: Box::new(|| 50),
        },
        Duration::from_secs(1_000),
    );
    let mut tickets = Tickets::new(REPO);
    loop {
        if let News::AllClosed { closed, times } =
            news.recv_timeout(Duration::from_secs(5)).expect("news")
        {
            tickets.take_all_closed(closed.tickets, closed.older_left_out, &closed.seen);
            loading.keep(&times, &tickets);
            break;
        }
    }
    assert!(
        Saved::new(Some(folder.clone()), REPO)
            .read(SystemTime::now())
            .is_none()
    );
    // With the open ones, the file is complete.
    tickets.take_open(as_sent(vec![open(1)]));
    let times = Times {
        refreshed_at: Some(50),
        full_at: None,
        seen: None,
    };
    loading.keep(&times, &tickets);
    let saved = Saved::new(Some(folder), REPO)
        .read(SystemTime::now())
        .expect("a file");
    assert_eq!((saved.times.full_at, saved.tickets.len()), (Some(50), 2));
}

#[test]
fn many_saved_tickets_stop_the_refresh_on_its_own_too() {
    let folder = place("many-saved");
    let mut tickets = Tickets::new(REPO);
    tickets.take_open(as_sent((1..=1_001).map(open).collect()));
    let times = Times {
        refreshed_at: Some(1),
        full_at: Some(1),
        seen: None,
    };
    let saved = Saved::new(Some(folder.clone()), REPO);
    saved
        .write(&times, ClosedTickets::All, tickets.all())
        .unwrap();
    let (send, news) = channel();
    let (_loading, _) = Loading::start_with(
        Setup {
            repo: REPO.into(),
            github: GitHub::new(REPO, |_| Err(Problem::NoNetwork { repo: REPO.into() })),
            saved,
            send: Box::new(move |news| send.send(news).unwrap_or_default()),
            now: Box::new(|| 2),
        },
        Duration::from_millis(40),
    );
    let mut failures = 0;
    while let Ok(news) = news.recv_timeout(Duration::from_millis(320)) {
        failures += usize::from(matches!(news, News::Failed(_)));
        assert!(failures < 2, "it refreshed on its own");
    }
    assert_eq!(failures, 1, "the one at the start");
}

//! Gets the tickets and keeps them up to date, in the background.

pub mod call;
#[cfg(test)]
pub mod fake;
pub mod github;
#[cfg(test)]
mod github_tests;
#[cfg(test)]
pub mod live_tests;
pub mod saved;
#[cfg(test)]
mod tests;

use crate::problem::Problem;
use crate::tickets::{Name, Ticket, Tickets};
use github::{AllClosed, GitHub, Open};
use saved::{Content, Mark, Saved};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// Without a new page for this long, there is no network.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// How often the tool refreshes on its own.
pub const EVERY: Duration = Duration::from_secs(5 * 60);

/// With more open tickets than this, it refreshes only at the start and on demand.
const MOST_OPEN: usize = 1_000;

/// After this many seconds, a start loads all closed tickets again.
const FULL_LOAD_AFTER: i64 = 7 * 24 * 60 * 60;

/// What the background threads put into the queue. Each thread ends with one of these, success or
/// failure.
#[derive(Debug)]
pub enum News {
    /// So many of all open tickets are there, at the very first start.
    Progress {
        loaded: usize,
        total: usize,
    },
    Refreshing,
    /// All open tickets, at the very first start.
    Open {
        open: Open,
        mark: Mark,
    },
    AllClosed {
        closed: AllClosed,
        mark: Mark,
    },
    /// All open tickets, and the closed ones that changed.
    Refreshed {
        open: Open,
        changed: Vec<Ticket>,
        mark: Mark,
    },
    Failed(Problem),
    /// The closed tickets could not be loaded. The next refresh tries again.
    ClosedFailed(Problem),
    /// A single ticket that was asked for.
    One(Box<Ticket>),
    /// The number that was asked for is no ticket.
    NoTicket(u64),
    OneFailed(u64, Problem),
    /// The address of a ticket for which no browser opened.
    NoBrowser(String),
}

type Send = Box<dyn Fn(News) + std::marker::Send + Sync>;
type Now = Box<dyn Fn() -> i64 + std::marker::Send + Sync>;

pub struct Setup {
    pub repo: String,
    pub github: GitHub,
    pub saved: Saved,
    pub send: Send,
    /// The time in seconds.
    pub now: Now,
    pub every: Duration,
}

pub struct Loading {
    shared: Arc<Shared>,
}

struct Shared {
    repo: String,
    github: GitHub,
    saved: Saved,
    send: Send,
    now: Now,
    state: Mutex<State>,
}

struct State {
    is_refreshing: bool,
    is_loading_closed: bool,
    /// Whether all closed tickets still have to be loaded in this run.
    needs_closed: bool,
    last_refresh: Instant,
    open: usize,
    /// What the main loop has taken in.
    mark: Mark,
}

impl Loading {
    /// Returns the saved tickets at once, if there are any, and gets the current ones.
    pub fn start(setup: Setup) -> (Self, Option<Content>) {
        let now = (setup.now)();
        let saved = setup.saved.read(SystemTime::now());
        let mark = saved
            .as_ref()
            .map(|saved| saved.mark.clone())
            .unwrap_or_default();
        let shared = Arc::new(Shared {
            repo: setup.repo,
            github: setup.github,
            saved: setup.saved,
            send: setup.send,
            now: setup.now,
            state: Mutex::new(State {
                is_refreshing: false,
                is_loading_closed: false,
                needs_closed: mark.full_at.is_none_or(|at| now - at > FULL_LOAD_AFTER),
                last_refresh: Instant::now(),
                open: 0,
                mark,
            }),
        });
        shared.refresh(saved.is_none());
        let timer = shared.clone();
        thread::spawn(move || timer.refresh_every(setup.every));
        (Loading { shared }, saved)
    }

    /// Gets the current tickets, unless that is already happening.
    pub fn refresh(&self) {
        self.shared.refresh(false);
    }

    /// Gets a single ticket.
    pub fn fetch(&self, number: u64) {
        let shared = self.shared.clone();
        thread::spawn(move || {
            (shared.send)(match shared.github.one(number) {
                Ok(Some(ticket)) => News::One(Box::new(ticket)),
                Ok(None) => News::NoTicket(number),
                Err(problem) if problem.loses_repository() => shared.lose(problem),
                Err(problem) => News::OneFailed(number, problem),
            });
        });
    }

    /// Opens a ticket in the browser.
    pub fn browse(&self, name: &Name, address: String) {
        let shared = self.shared.clone();
        let repo = name
            .elsewhere
            .clone()
            .unwrap_or_else(|| shared.repo.clone());
        let number = name.number;
        thread::spawn(move || {
            if !call::browse(&repo, number) {
                (shared.send)(News::NoBrowser(address));
            }
        });
    }

    /// The main loop has taken in what came with this mark. Saves the tickets.
    pub fn keep(&self, mark: &Mark, tickets: &Tickets) {
        let mut state = self.shared.state();
        let known = &mut state.mark;
        known.refreshed_at = known.refreshed_at.max(mark.refreshed_at);
        known.full_at = known.full_at.max(mark.full_at);
        known.seen = known.seen.take().max(mark.seen.clone());
        // Without a saved file the next start takes a little longer. That is no reason to stop.
        let _ = self
            .shared
            .saved
            .write(&state.mark, tickets.closed(), tickets.all());
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("a panic ends the tool")
    }

    fn refresh_every(self: Arc<Self>, every: Duration) {
        loop {
            let last = self.state().last_refresh;
            let rest = every.saturating_sub(last.elapsed());
            if !rest.is_zero() {
                thread::sleep(rest);
                continue;
            }
            if self.state().open <= MOST_OPEN {
                self.refresh(false);
            }
            self.state().last_refresh = Instant::now();
        }
    }

    fn refresh(self: &Arc<Self>, is_first: bool) {
        let mut state = self.state();
        if state.is_refreshing {
            return;
        }
        state.is_refreshing = true;
        state.last_refresh = Instant::now();
        (self.send)(News::Refreshing);
        let seen = state.mark.seen.clone();
        let shared = self.clone();
        thread::spawn(move || shared.get_open(is_first, seen));
        if state.needs_closed && !state.is_loading_closed {
            state.is_loading_closed = true;
            let shared = self.clone();
            thread::spawn(move || shared.get_all_closed());
        }
    }

    fn get_open(&self, is_first: bool, seen: Option<String>) {
        crash_on_purpose();
        let progress = |loaded, total| {
            if is_first {
                (self.send)(News::Progress { loaded, total });
            }
        };
        // Both at the same time. Until all closed tickets are there, no change is asked for.
        let (open, changed) = thread::scope(|scope| {
            let changed = scope.spawn(|| match &seen {
                Some(seen) => self.github.closed_since(seen),
                None => Ok(vec![]),
            });
            let open = self.github.open(&progress);
            (open, changed.join().expect("a panic ends the tool"))
        });
        let news = open
            .and_then(|open| Ok((open, changed?)))
            .map(|(open, changed)| {
                let newest = changed
                    .iter()
                    .map(|ticket| &ticket.updated_at)
                    .max()
                    .cloned();
                let mark = Mark {
                    refreshed_at: (self.now)(),
                    full_at: None,
                    seen: seen.as_ref().and(newest),
                };
                self.state().open = open.tickets.len();
                if is_first {
                    News::Open { open, mark }
                } else {
                    News::Refreshed {
                        open,
                        changed,
                        mark,
                    }
                }
            });
        let news = news.unwrap_or_else(|problem| self.lose(problem));
        // Together, so that no later refresh can put its news in between.
        let mut state = self.state();
        state.is_refreshing = false;
        (self.send)(news);
    }

    fn get_all_closed(&self) {
        let news = match self.github.all_closed() {
            Ok(closed) => {
                self.state().needs_closed = false;
                let mark = Mark {
                    refreshed_at: 0,
                    full_at: Some((self.now)()),
                    seen: Some(closed.seen.clone()),
                };
                News::AllClosed { closed, mark }
            }
            Err(problem) if problem.loses_repository() => self.lose(problem),
            Err(problem) => News::ClosedFailed(problem),
        };
        let mut state = self.state();
        state.is_loading_closed = false;
        (self.send)(news);
    }

    /// A failure. If the repository can no longer be read, its saved tickets go too.
    fn lose(&self, problem: Problem) -> News {
        if problem.loses_repository() {
            self.saved.delete();
        }
        News::Failed(problem)
    }
}

/// Lets a check see what a programming error in a background thread does. Only in test builds.
fn crash_on_purpose() {
    #[cfg(debug_assertions)]
    if std::env::var_os("GH_SPINNE_CRASH").is_some() {
        panic!("crashed on purpose");
    }
}

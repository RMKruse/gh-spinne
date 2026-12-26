//! Shows a repository's GitHub tickets in the terminal: what is ready now, and what it frees next.

mod app;
mod loading;
mod problem;
mod repo;
mod tickets;

use app::look::Look;
use app::{App, Wish};
use jiff::{Timestamp, ZonedDateTime};
use loading::github::GitHub;
use loading::saved::{self, Saved};
use loading::{EVERY, Loading, News, PATIENCE, Setup, call};
use problem::Problem;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEvent};
use std::io::{IsTerminal, Write, stdout};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, Sender};
use std::{iter, panic, process, thread};

const HELP: &str = "\
Shows a repository's GitHub tickets in the terminal: what is ready now, and
what it frees next.

Usage: gh spinne [option]

Start it in a clone of a repository on github.com. GH_REPO=owner/repo shows
another one. In the tool, ? lists all keys.

Options:
  -h, --help      Print this help
      --version   Print the version
      --licenses  Print the licences of everything in this program
";

const LICENCE: &str = include_str!("../LICENSE");
const NOTICES: &str = include_str!("../NOTICES.txt");

/// What the main loop waits for.
enum Entry {
    Key(KeyEvent),
    News(News),
    /// The window has another size.
    Resize,
    /// No key will ever come again.
    KeysEnded,
}

fn main() -> ExitCode {
    let options: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|option| option.to_string_lossy().into_owned())
        .collect();
    let result = match printed(&options) {
        Ok(Some(text)) => {
            // Whoever reads this may stop early.
            let _ = stdout().write_all(text.as_bytes());
            Ok(())
        }
        Ok(None) => show(),
        Err(problem) => Err(problem),
    };
    let Err(problem) = result else {
        return ExitCode::SUCCESS;
    };
    eprintln!("{}", problem.long());
    ExitCode::from(problem.exit_code())
}

/// What the options ask to print instead of starting the tool.
fn printed(options: &[String]) -> Result<Option<String>, Problem> {
    let mut texts = vec![];
    for option in options {
        texts.push(match option.as_str() {
            "--help" | "-h" => HELP.into(),
            "--version" => format!("gh-spinne {}\n", env!("CARGO_PKG_VERSION")),
            "--licenses" => format!("{LICENCE}\n{NOTICES}"),
            _ => return Err(Problem::UnknownOption(option.clone())),
        });
    }
    Ok(texts.into_iter().next())
}

fn show() -> Result<(), Problem> {
    if !stdout().is_terminal() {
        return Err(Problem::NoTerminal);
    }
    let repo = repo::current()?;
    end_on_any_panic();
    let terminal = ratatui::try_init().map_err(|_| Problem::NoTerminal)?;
    hold_the_terminal_on_a_panic();
    let result = run(terminal, repo);
    ratatui::restore();
    result
}

/// Without this, a programming error would end only the thread it happened in.
fn end_on_any_panic() {
    let print = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        print(info);
        process::exit(1);
    }));
}

/// Ratatui restores the terminal on a panic. No other thread may draw into it after that.
fn hold_the_terminal_on_a_panic() {
    let restore = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _held = stdout().lock();
        restore(info);
    }));
}

fn run(mut terminal: DefaultTerminal, repo: String) -> Result<(), Problem> {
    let (send, queue) = mpsc::channel();
    let news = send.clone();
    let asked = repo.clone();
    let (loading, saved) = Loading::start(Setup {
        github: GitHub::new(&repo, move |input: &str| {
            call::graphql(&asked, input, PATIENCE)
        }),
        saved: Saved::new(saved::folder(), &repo),
        repo: repo.clone(),
        // The queue is gone only when the tool ends.
        send: Box::new(move |entry| _ = news.send(Entry::News(entry))),
        now: Box::new(|| Timestamp::now().as_second()),
        every: EVERY,
    });
    thread::spawn(move || read_keys(&send));
    let mut app = App::new(&repo, saved, Look::from_environment());
    loop {
        let drawn = terminal.draw(|frame| app.draw(frame, &ZonedDateTime::now()));
        drawn.map_err(|_| Problem::NoTerminal)?;
        for entry in wait(&queue) {
            match take(&mut app, entry) {
                None => {}
                Some(Wish::Refresh) => loading.refresh(),
                Some(Wish::Fetch(number)) => loading.fetch(number),
                Some(Wish::Browse(name, address)) => loading.browse(&name, address),
                Some(Wish::Keep(mark)) => loading.keep(&mark, app.tickets()),
                Some(Wish::Quit) => return Ok(()),
                Some(Wish::End(problem)) => return Err(problem),
            }
        }
    }
}

/// Waits for the next entry, and takes all others that are there already. So a burst of keys is
/// drawn once.
fn wait(queue: &Receiver<Entry>) -> impl Iterator<Item = Entry> {
    let first = queue.recv().unwrap_or(Entry::KeysEnded);
    iter::once(first).chain(queue.try_iter())
}

fn take(app: &mut App, entry: Entry) -> Option<Wish> {
    match entry {
        Entry::Key(key) => app.key(key),
        Entry::News(news) => app.news(news),
        Entry::Resize => None,
        Entry::KeysEnded => Some(Wish::End(Problem::NoTerminal)),
    }
}

fn read_keys(send: &Sender<Entry>) {
    loop {
        let entry = match event::read() {
            Ok(Event::Key(key)) => Entry::Key(key),
            Ok(Event::Resize(..)) => Entry::Resize,
            Ok(_) => continue,
            Err(_) => Entry::KeysEnded,
        };
        let is_last = matches!(entry, Entry::KeysEnded);
        if send.send(entry).is_err() || is_last {
            return;
        }
    }
}

//! The saved tickets: one file per repository, readable only by the user.

use crate::tickets::{ClosedTickets, Ticket};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Files that were not used for this long are deleted.
const LIFETIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A file of any other version of the tool is ignored.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What is known about the loaded tickets besides themselves. Times are in seconds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Times {
    /// When all open tickets were last loaded, if ever.
    pub refreshed_at: Option<i64>,
    /// When all closed tickets were last loaded, if ever.
    pub full_at: Option<i64>,
    /// The closed tickets are complete up to this change, if they were ever loaded.
    pub seen: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    version: String,
    pub times: Times,
    pub closed: ClosedTickets,
    pub tickets: Vec<Ticket>,
}

#[derive(Serialize)]
struct ContentRef<'a> {
    version: &'a str,
    times: &'a Times,
    closed: ClosedTickets,
    tickets: &'a [Ticket],
}

pub struct Saved {
    /// Nothing is saved if there is no place for it.
    folder: Option<PathBuf>,
    name: String,
}

/// `gh-spinne` in the user's cache folder, on the Mac too.
pub fn folder() -> Option<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let cache = set("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    #[allow(deprecated)] // It is right again since Rust 1.85, on Windows too.
    let cache = cache.or_else(|| std::env::home_dir().map(|home| home.join(".cache")));
    cache.map(|cache| cache.join("gh-spinne"))
}

impl Content {
    /// How many of the tickets are open.
    pub fn open(&self) -> usize {
        let is_open = |ticket: &&Ticket| ticket.standing.is_open();
        self.tickets.iter().filter(is_open).count()
    }
}

impl Saved {
    pub fn new(folder: Option<PathBuf>, repo: &str) -> Self {
        Saved {
            folder,
            // GitHub allows this sign in neither name, so no two repositories share a file.
            name: format!("{}.json", repo.to_lowercase().replace('/', "@")),
        }
    }

    /// The saved tickets, if there are any this version can read. Reading counts as use. Deletes
    /// what nobody has used for 30 days, of any repository.
    pub fn read(&self, now: SystemTime) -> Option<Content> {
        let folder = self.folder.as_ref()?;
        delete_unused(folder, now);
        let path = folder.join(&self.name);
        let text = fs::read(&path).ok()?;
        let content: Content = serde_json::from_slice(&text).ok()?;
        if content.version != VERSION {
            return None;
        }
        let file = OpenOptions::new().write(true).open(path);
        // If its date cannot be renewed, the file is deleted too early, which does no harm.
        let _ = file.and_then(|file| file.set_modified(now));
        Some(content)
    }

    pub fn write(
        &self,
        times: &Times,
        closed: ClosedTickets,
        tickets: &[Ticket],
    ) -> io::Result<()> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        create_folder(folder)?;
        // Two running copies must not leave a broken file behind.
        let temporary = folder.join(format!("{}.{}.tmp", self.name, std::process::id()));
        let written = create_file(&temporary).and_then(|file| {
            let mut file = BufWriter::new(file);
            let content = ContentRef {
                version: VERSION,
                times,
                closed,
                tickets,
            };
            serde_json::to_writer(&mut file, &content)?;
            file.flush()
        });
        let renamed = written.and_then(|()| fs::rename(&temporary, folder.join(&self.name)));
        if renamed.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        renamed
    }

    pub fn delete(&self) {
        if let Some(folder) = &self.folder {
            let _ = fs::remove_file(folder.join(&self.name));
        }
    }
}

fn delete_unused(folder: &Path, now: SystemTime) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let used = entry.metadata().and_then(|data| data.modified());
        let unused_for = used.ok().and_then(|used| now.duration_since(used).ok());
        if unused_for.is_some_and(|time| time > LIFETIME) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn create_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

fn create_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tickets::made_up::{as_sent, closed, open};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("gh-spinne-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn times() -> Times {
        Times {
            refreshed_at: Some(7),
            full_at: Some(5),
            seen: Some("2026-12-01T00:00:00Z".into()),
        }
    }

    fn after(days: u64) -> SystemTime {
        SystemTime::now() + Duration::from_secs(days * 24 * 60 * 60)
    }

    #[test]
    fn what_was_written_can_be_read_again() {
        let folder = folder("round");
        let tickets = as_sent(vec![open(1).title("„Quoted“"), closed(2).blocked_by(&[1])]);
        let saved = Saved::new(Some(folder.clone()), "Owner/Repo");
        saved.write(&times(), ClosedTickets::All, &tickets).unwrap();
        let content = Saved::new(Some(folder.clone()), "owner/repo")
            .read(SystemTime::now())
            .unwrap();
        assert_eq!((content.times, content.tickets), (times(), tickets));
        assert_eq!(
            fs::read_dir(&folder).unwrap().count(),
            1,
            "no temporary file stays"
        );
        assert!(
            Saved::new(Some(folder), "owner/other")
                .read(SystemTime::now())
                .is_none()
        );
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_it() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("rights");
        let saved = Saved::new(Some(folder.clone()), "owner/repo");
        saved.write(&times(), ClosedTickets::All, &[]).unwrap();
        let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(rights(&folder), 0o700);
        assert_eq!(rights(&folder.join("owner@repo.json")), 0o600);
    }

    #[test]
    fn a_file_of_another_version_or_a_damaged_one_is_ignored() {
        let folder = folder("versions");
        let saved = Saved::new(Some(folder.clone()), "owner/repo");
        saved.write(&times(), ClosedTickets::All, &[]).unwrap();
        let path = folder.join("owner@repo.json");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace(VERSION, "0.0.0")).unwrap();
        assert!(saved.read(SystemTime::now()).is_none());
        fs::write(&path, &text[..text.len() / 2]).unwrap();
        assert!(saved.read(SystemTime::now()).is_none());
    }

    #[test]
    fn a_file_is_deleted_after_30_days_without_use_in_any_repository() {
        let folder = folder("lifetime");
        let saved = Saved::new(Some(folder.clone()), "owner/repo");
        let other = Saved::new(Some(folder.clone()), "owner/other");
        saved.write(&times(), ClosedTickets::All, &[]).unwrap();
        other.write(&times(), ClosedTickets::All, &[]).unwrap();
        // Reading renews the date, so only the other file is too old in the end.
        assert!(saved.read(after(20)).is_some());
        assert!(saved.read(after(40)).is_some());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }
}

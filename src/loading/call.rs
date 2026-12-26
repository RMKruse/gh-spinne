//! Starts `gh` as a program of its own, so that no token ever enters this one.

use crate::problem::Problem;
use std::io::{ErrorKind, Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// What `gh` said when it ended.
#[derive(Clone, Debug)]
pub struct Answer {
    pub output: String,
    pub error: String,
    pub code: Option<i32>,
}

/// The `gh` that started this tool, or the one on the search path.
pub fn gh() -> Command {
    let path = std::env::var_os("GH_PATH").filter(|path| !path.is_empty());
    let mut gh = Command::new(path.unwrap_or_else(|| "gh".into()));
    // These would put colours into the answer.
    gh.env_remove("GH_FORCE_TTY").env_remove("CLICOLOR_FORCE");
    gh.env("GH_PROMPT_DISABLED", "1");
    gh
}

/// Sends a query with its variables. Longer than `wait` without an answer counts as no network.
pub fn graphql(repo: &str, input: &str, wait: Duration) -> Result<Answer, Problem> {
    let mut gh = gh();
    gh.args(["api", "graphql", "--hostname", "github.com", "--input", "-"]);
    ask(gh, repo, input, wait)
}

fn ask(mut program: Command, repo: &str, input: &str, wait: Duration) -> Result<Answer, Problem> {
    let other = |error: std::io::Error| Problem::Other {
        repo: repo.into(),
        message: error.to_string(),
    };
    let mut child = program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => Problem::GhMissing,
            _ => other(error),
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        // If `gh` ends without reading, its own message says why.
        let _ = stdin.write_all(input.as_bytes());
    }
    let (done, finished) = mpsc::channel();
    let mut output = child.stdout.take().expect("a pipe");
    let mut error = child.stderr.take().expect("a pipe");
    let errors = thread::spawn(move || read_all(&mut error));
    thread::spawn(move || done.send(read_all(&mut output)));
    let Ok(output) = finished.recv_timeout(wait) else {
        // Only now, because stopping `gh` earlier could lose the login.
        let _ = child.kill();
        let _ = child.wait();
        return Err(Problem::NoNetwork { repo: repo.into() });
    };
    let status = child.wait().map_err(other)?;
    Ok(Answer {
        output,
        error: errors.join().unwrap_or_default(),
        code: status.code(),
    })
}

/// Opens a ticket in the browser. Says whether that worked.
pub fn browse(repo: &str, number: u64) -> bool {
    let mut gh = gh();
    // With its host, because GH_HOST could lead elsewhere.
    gh.args([
        "browse",
        &number.to_string(),
        "-R",
        &format!("github.com/{repo}"),
    ]);
    // Whatever it prints would end up in the middle of the picture.
    gh.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    gh.status().is_ok_and(|status| status.success())
}

fn read_all(from: &mut impl Read) -> String {
    let mut bytes = vec![];
    let _ = from.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Instant;

    fn shell(script: &str, wait: Duration) -> Result<Answer, Problem> {
        let mut shell = Command::new("sh");
        shell.args(["-c", script]);
        ask(shell, "owner/repo", "the query", wait)
    }

    #[test]
    fn the_answer_has_both_outputs_and_the_code() {
        let answer = shell("cat; echo why >&2; exit 4", Duration::from_secs(20)).unwrap();
        assert_eq!(
            (answer.output.as_str(), answer.error.as_str()),
            ("the query", "why\n")
        );
        assert_eq!(answer.code, Some(4));
    }

    #[test]
    fn no_answer_for_too_long_is_no_network_and_stops_the_program() {
        let start = Instant::now();
        let answer = shell("exec sleep 60", Duration::from_millis(100));
        assert_eq!(
            answer.unwrap_err(),
            Problem::NoNetwork {
                repo: "owner/repo".into()
            }
        );
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "it waited for the end"
        );
    }
}

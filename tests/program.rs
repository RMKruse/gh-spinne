//! The finished program: its options, what it says when it cannot start, and one visit in a
//! simulated terminal with a small fake `gh`.

use std::env;
use std::process::{Command, Output, Stdio};

const PROGRAM: &str = env!("CARGO_BIN_EXE_gh-spinne");

fn run(options: &[&str]) -> Output {
    let mut program = Command::new(PROGRAM);
    // No clone.
    program
        .args(options)
        .current_dir(env::temp_dir())
        .env_remove("GH_REPO");
    program.stdin(Stdio::null()).output().unwrap()
}

#[test]
fn options_need_no_terminal_no_clone_and_no_login() {
    let print = |option: &str| {
        let output = run(&[option]);
        assert_eq!(
            (output.status.code(), output.stderr.len()),
            (Some(0), 0),
            "{option}"
        );
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(
        print("--version"),
        format!("gh-spinne {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(print("--help").contains("Usage: gh spinne"));
    assert_eq!(print("-h"), print("--help"));
    let licences = print("--licenses");
    for text in [
        "Copyright (c) 2026 René-M. Kruse",
        "ratatui",
        "musl",
        "Rust standard library",
    ] {
        assert!(licences.contains(text), "{text}");
    }
}

#[test]
fn an_unknown_option_is_named() {
    let output = run(&["--repo"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with("Unknown option: --repo\n")
    );
}

#[test]
fn without_a_terminal_it_says_so() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "gh spinne needs a terminal.\n"
    );
}

#[cfg(unix)]
mod in_a_terminal {
    use super::*;
    use std::fs;
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::{Child, ChildStdin};
    use std::sync::mpsc::{Receiver, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    /// An empty folder of its own for each test.
    fn folder(name: &str) -> PathBuf {
        let name = format!("gh-spinne-program-{}-{name}", std::process::id());
        let folder = env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Says that there is one open ticket and no closed one.
    const GH: &str = r#"#!/bin/sh
asked=$(cat)
start='{"data":{"repository":{"nameWithOwner":"owner/repo","hasIssuesEnabled":true,"parent":null,"issues":{'
none='"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[]'
case "$asked" in
*'"CLOSED"'*) printf '%s"totalCount":0,%s}}}}' "$start" "$none" ;;
*) printf '%s"totalCount":1,"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[
{"id":"I_7","number":7,"title":"Seven","url":"https://github.com/owner/repo/issues/7","body":"",
"state":"OPEN","stateReason":null,"createdAt":"2026-12-01T00:00:00Z",
"updatedAt":"2026-12-01T00:00:00Z","closedAt":null,"milestone":null,
"assignees":{"totalCount":0,"nodes":[]},"labels":{"totalCount":0,"nodes":[]},"parent":null,
"subIssuesSummary":{"total":0,"completed":0},"subIssues":{"nodes":[]},
"issueDependenciesSummary":{"blockedBy":0},"blockedBy":{"totalCount":0,%s},
"blocking":{"totalCount":0,%s}}]}}}}' "$start" "$none" "$none" ;;
esac
"#;

    /// The program in a terminal of 80 x 24. After it has ended, the shell around it prints its
    /// exit code and the settings of the terminal.
    struct Terminal {
        script: Child,
        keys: ChildStdin,
        output: Receiver<Vec<u8>>,
        text: String,
    }

    impl Terminal {
        fn start(name: &str, environment: &[(&str, &str)]) -> Self {
            Self::start_in(folder(name), environment)
        }

        fn start_in(folder: PathBuf, environment: &[(&str, &str)]) -> Self {
            let gh = folder.join("gh");
            fs::write(&gh, GH).unwrap();
            fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
            let inside = format!(
                "stty rows 24 cols 80; '{PROGRAM}'; echo \"code=$?\"; stty -a; echo the-end"
            );
            let mut script = Command::new("script");
            if cfg!(target_os = "linux") {
                script.args(["-qec", &inside, "/dev/null"]);
            } else {
                script.args(["-q", "/dev/null", "sh", "-c", &inside]);
            }
            script
                .current_dir(&folder)
                .env("GH_PATH", &gh)
                .env("GH_REPO", "owner/repo")
                .env("XDG_CACHE_HOME", folder.join("cache"))
                .env("TERM", "xterm-256color")
                .env("SHELL", "/bin/sh")
                .env_remove("GH_SPINNE_CRASH")
                .envs(environment.iter().copied())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit());
            let mut script = script.spawn().expect("script");
            let keys = script.stdin.take().unwrap();
            let mut from = script.stdout.take().unwrap();
            let (send, output) = channel();
            thread::spawn(move || {
                let mut part = [0; 4096];
                while let Ok(length @ 1..) = from.read(&mut part) {
                    if send.send(part[..length].to_vec()).is_err() {
                        break;
                    }
                }
            });
            Terminal {
                script,
                keys,
                output,
                text: String::new(),
            }
        }

        fn wait_for(&mut self, text: &str) {
            let end = Instant::now() + Duration::from_secs(20);
            let mut bytes = std::mem::take(&mut self.text).into_bytes();
            while !String::from_utf8_lossy(&bytes).contains(text) {
                match self
                    .output
                    .recv_timeout(end.saturating_duration_since(Instant::now()))
                {
                    Ok(part) => bytes.extend(part),
                    Err(_) => panic!("no {text:?} in {:?}", String::from_utf8_lossy(&bytes)),
                }
            }
            self.text = String::from_utf8_lossy(&bytes).into_owned();
        }

        fn press(&mut self, key: &str) {
            self.keys.write_all(key.as_bytes()).unwrap();
            self.keys.flush().unwrap();
        }

        /// Waits for the end of a start that never got as far as a picture.
        fn end_without_picture(mut self) -> String {
            self.wait_for("the-end");
            drop(self.keys);
            self.script.wait().unwrap();
            assert!(!self.text.contains("\x1b[?1049h"), "there was a picture");
            self.text.replace("\r\n", "\n")
        }

        /// Waits for the end and returns what came after the picture was gone.
        fn end(mut self) -> String {
            self.wait_for("the-end");
            drop(self.keys);
            self.script.wait().unwrap();
            let (picture, after) = self
                .text
                .rsplit_once("\x1b[?1049l")
                .expect("the picture gone");
            assert!(picture.contains("\x1b[?1049h"), "there was no picture");
            assert!(!after.contains("\x1b[?1049h"), "the picture came back");
            for setting in ["icanon", "echo", "isig"] {
                let is_on = after
                    .split([' ', ';', '\r', '\n'])
                    .any(|word| word == setting);
                assert!(is_on, "{setting} is off: {after}");
            }
            after.to_owned()
        }
    }

    #[test]
    fn a_visit_ends_with_0_and_leaves_the_terminal_as_it_was() {
        let mut terminal = Terminal::start("visit", &[]);
        terminal.wait_for("#7");
        terminal.press("\r");
        terminal.wait_for("┏");
        terminal.press("q");
        let after = terminal.end();
        assert!(after.contains("code=0"), "{after}");
    }

    #[test]
    fn a_crash_in_the_background_ends_with_1_and_leaves_the_terminal_as_it_was() {
        let after = Terminal::start("crash", &[("GH_SPINNE_CRASH", "1")]).end();
        assert!(after.contains("crashed on purpose"), "{after}");
        assert!(after.contains("code=1"), "{after}");
    }

    #[test]
    fn a_failure_at_the_first_start_is_explained_after_the_picture_is_gone() {
        let after = Terminal::start("missing", &[("GH_PATH", "/nowhere/gh")]).end();
        assert!(after.contains("gh was not found."), "{after}");
        assert!(after.contains("code=1"), "{after}");
    }

    /// An empty `GH_REPO` counts as none, so the folder decides.
    #[test]
    fn a_folder_without_a_usable_clone_is_explained() {
        let start = |folder| Terminal::start_in(folder, &[("GH_REPO", "")]).end_without_picture();
        let text = start(folder("no-clone"));
        assert!(
            text.contains("This folder is not a git repository.\nChange to a clone"),
            "{text}"
        );
        assert!(text.contains("code=1"), "{text}");

        let clone = folder("elsewhere");
        for arguments in [
            &["init", "-q"][..],
            &["remote", "add", "origin", "https://gitlab.com/me/tool.git"],
        ] {
            let git = Command::new("git")
                .args(arguments)
                .current_dir(&clone)
                .status();
            assert!(git.unwrap().success());
        }
        let text = start(clone);
        assert!(
            text.contains("No remote of this clone points to github.com.\n"),
            "{text}"
        );
    }

    #[test]
    fn a_missing_git_is_explained() {
        let folder = folder("no-git");
        // A search path with everything the shell around the program needs, but without git.
        let programs = folder.join("programs");
        fs::create_dir(&programs).unwrap();
        for name in ["sh", "stty", "script"] {
            let places = env::split_paths(&env::var_os("PATH").unwrap()).collect::<Vec<_>>();
            let found = places
                .iter()
                .map(|place| place.join(name))
                .find(|path| path.exists());
            std::os::unix::fs::symlink(found.expect(name), programs.join(name)).unwrap();
        }
        let environment = [("GH_REPO", ""), ("PATH", programs.to_str().unwrap())];
        let text = Terminal::start_in(folder, &environment).end_without_picture();
        assert!(
            text.contains("git was not found.\nInstall it from https://git-scm.com"),
            "{text}"
        );
        assert!(text.contains("code=1"), "{text}");
    }
}

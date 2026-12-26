//! Every reason why something fails: a long text for the terminal, a short one for the bottom
//! line, and the exit code.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NotLoggedIn,
    NotAClone,
    NoRemoteOnGitHub,
    NoNetwork {
        repo: String,
    },
    RepoNotFound {
        repo: String,
    },
    IssuesOff {
        repo: String,
        fork_of: Option<String>,
    },
    GhMissing,
    GitMissing,
    NoTerminal,
    UnknownOption(String),
    /// Anything else, with the message of the program that failed.
    Other {
        repo: String,
        message: String,
    },
}

impl Problem {
    /// The reason and the next step, for the error output.
    pub fn long(&self) -> String {
        match self {
            Problem::NotLoggedIn => "Not logged in to GitHub.\nRun: gh auth login".into(),
            Problem::NotAClone => "This folder is not a git repository.\n\
                Change to a clone of a GitHub repository and start again."
                .into(),
            Problem::NoRemoteOnGitHub => "No remote of this clone points to github.com.\n\
                Version 1 works with github.com only. git remote -v lists the remotes."
                .into(),
            Problem::NoNetwork { repo } => format!(
                "No connection to GitHub, and no saved tickets of {repo}.\n\
                Start again when you are online."
            ),
            Problem::RepoNotFound { repo } => format!(
                "{repo} does not exist, or your login cannot read it.\n\
                gh auth status shows which login is active."
            ),
            Problem::IssuesOff {
                repo,
                fork_of: None,
            } => {
                format!("Issues are switched off in {repo}.")
            }
            Problem::IssuesOff {
                repo,
                fork_of: Some(original),
            } => format!(
                "Issues are switched off in {repo}.\n\
                It is a fork of {original}. To see the tickets there, run: \
                gh repo set-default {original}"
            ),
            Problem::GhMissing => {
                "gh was not found.\nInstall it from https://cli.github.com".into()
            }
            Problem::GitMissing => "git was not found.\nInstall it from https://git-scm.com".into(),
            Problem::NoTerminal => "gh spinne needs a terminal.".into(),
            Problem::UnknownOption(option) => {
                format!("Unknown option: {option}\ngh spinne --help lists the options.")
            }
            Problem::Other { repo, message } => {
                format!("Could not load the tickets of {repo}:\n{message}")
            }
        }
    }

    /// The reason alone, as it follows "refresh failed:" in the bottom line.
    pub fn short(&self) -> String {
        match self {
            Problem::NotLoggedIn => "not logged in, run gh auth login".into(),
            Problem::NoNetwork { .. } => "no network".into(),
            Problem::Other { message, .. } => message.lines().next().unwrap_or_default().into(),
            other => {
                let long = other.long();
                let reason = long.lines().next().unwrap_or_default();
                reason.trim_end_matches('.').into()
            }
        }
    }

    pub fn exit_code(&self) -> u8 {
        match self {
            Problem::NotLoggedIn => 4,
            _ => 1,
        }
    }

    /// Whether the repository can no longer be shown, not even with saved tickets.
    pub fn loses_repository(&self) -> bool {
        matches!(
            self,
            Problem::RepoNotFound { .. } | Problem::IssuesOff { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The failures before `gh` is asked for anything. Those of `gh` are checked with its answers.
    #[test]
    fn every_failure_at_the_start_has_its_text_and_code() {
        for (problem, text) in [
            (
                Problem::NotAClone,
                "This folder is not a git repository.\n\
                 Change to a clone of a GitHub repository and start again.",
            ),
            (
                Problem::NoRemoteOnGitHub,
                "No remote of this clone points to github.com.\n\
                 Version 1 works with github.com only. git remote -v lists the remotes.",
            ),
            (
                Problem::GitMissing,
                "git was not found.\nInstall it from https://git-scm.com",
            ),
            (Problem::NoTerminal, "gh spinne needs a terminal."),
        ] {
            assert_eq!((problem.long().as_str(), problem.exit_code()), (text, 1));
        }
    }
}

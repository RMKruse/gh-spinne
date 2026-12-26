//! Which repository to show: `GH_REPO`, then the default stored by `gh repo set-default`, then
//! the remotes in the order `gh` uses.

use crate::problem::Problem;
use std::io::ErrorKind;
use std::process::Command;

/// The repository to show, as `owner/repo`.
pub fn current() -> Result<String, Problem> {
    if let Some(set) = std::env::var("GH_REPO").ok().filter(|set| !set.is_empty()) {
        return from_setting(&set);
    }
    let remotes = git(&["remote", "-v"])?.ok_or(Problem::NotAClone)?;
    // `git config` ends with 1 if there is no such setting.
    let resolved = git(&["config", "--get-regexp", r"^remote\..*\.gh-resolved$"])?;
    from_clone(&remotes, &resolved.unwrap_or_default())
}

/// What `git` prints, or nothing if it fails.
fn git(arguments: &[&str]) -> Result<Option<String>, Problem> {
    match Command::new("git").args(arguments).output() {
        Ok(output) if output.status.success() => {
            Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()))
        }
        Ok(_) => Ok(None),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(Problem::GitMissing),
        Err(_) => Ok(None),
    }
}

/// The value of `GH_REPO`: `owner/repo`, with or without a host, or an address.
fn from_setting(set: &str) -> Result<String, Problem> {
    let set = set.trim();
    let repo = match set.split('/').collect::<Vec<_>>()[..] {
        [owner, name] if !set.contains(':') => join(owner, name),
        [host, owner, name] if is_github(host) => join(owner, name),
        _ => from_address(set),
    };
    repo.ok_or(Problem::NoRemoteOnGitHub)
}

fn from_clone(remotes: &str, resolved: &str) -> Result<String, Problem> {
    // Each line is "name<tab>address (fetch)", and there is one for pushing as well.
    let mut remotes: Vec<(&str, String)> = remotes
        .lines()
        .filter(|line| line.contains("(fetch)"))
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            Some((parts.next()?, from_address(parts.next()?)?))
        })
        .collect();
    // The sort is stable, so all others stay in the order git has them.
    remotes.sort_by_key(|(name, _)| match *name {
        "upstream" => 0,
        "github" => 1,
        "origin" => 2,
        _ => 3,
    });
    // Each line is "remote.name.gh-resolved value".
    let resolved: Vec<(&str, &str)> = resolved
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(' ')?;
            let name = key.strip_prefix("remote.")?.strip_suffix(".gh-resolved")?;
            Some((name, value.trim()))
        })
        .collect();
    let default = remotes.iter().find_map(|(name, repo)| {
        let (_, value) = resolved.iter().find(|(resolved, _)| resolved == name)?;
        if *value == "base" {
            return Some(repo.clone());
        }
        from_setting(value).ok()
    });
    default
        .or_else(|| remotes.first().map(|(_, repo)| repo.clone()))
        .ok_or(Problem::NoRemoteOnGitHub)
}

/// Reads `https://github.com/owner/repo.git`, `git@github.com:owner/repo` and their relatives.
fn from_address(address: &str) -> Option<String> {
    let (host, path) = match address.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?,
        None => address.split_once(':')?,
    };
    let host = host.rsplit('@').next()?;
    let host = host.split(':').next()?;
    if !is_github(host) {
        return None;
    }
    let mut parts = path.trim_matches('/').split('/');
    let repo = join(parts.next()?, parts.next()?);
    if parts.next().is_some() { None } else { repo }
}

fn is_github(host: &str) -> bool {
    let host = host.to_lowercase();
    ["github.com", "www.github.com", "ssh.github.com"].contains(&host.as_str())
}

fn join(owner: &str, name: &str) -> Option<String> {
    let name = name.strip_suffix(".git").unwrap_or(name);
    (!owner.is_empty() && !name.is_empty()).then(|| format!("{owner}/{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remotes(list: &[(&str, &str)]) -> String {
        let lines = list.iter().map(|(name, address)| {
            format!("{name}\t{address} (fetch)\n{name}\t{address} (push)\n")
        });
        lines.collect()
    }

    #[test]
    fn gh_repo_needs_no_clone() {
        for set in [
            "me/tool",
            "github.com/me/tool",
            "https://github.com/me/tool",
        ] {
            assert_eq!(from_setting(set).as_deref(), Ok("me/tool"));
        }
        for set in ["tool", "ghe.example.com/me/tool", ""] {
            assert_eq!(from_setting(set), Err(Problem::NoRemoteOnGitHub));
        }
    }

    #[test]
    fn every_common_form_of_address_is_read() {
        for address in [
            "https://github.com/me/tool.git",
            "https://github.com/me/tool/",
            "https://token@github.com/me/tool",
            "git@github.com:me/tool.git",
            "ssh://git@github.com/me/tool.git",
            "ssh://git@ssh.github.com:443/me/tool.git",
            "git://github.com/me/tool",
        ] {
            assert_eq!(
                from_address(address).as_deref(),
                Some("me/tool"),
                "{address}"
            );
        }
        for address in [
            "https://gitlab.com/me/tool",
            "/srv/git/tool",
            "../tool",
            "https://github.com/me",
        ] {
            assert_eq!(from_address(address), None, "{address}");
        }
    }

    #[test]
    fn remotes_count_in_the_order_of_gh() {
        let all = [
            ("backup", "https://github.com/a/backup"),
            ("origin", "https://github.com/b/origin"),
            ("github", "https://github.com/c/github"),
            ("upstream", "https://github.com/d/upstream"),
        ];
        for (count, expected) in [
            (4, "d/upstream"),
            (3, "c/github"),
            (2, "b/origin"),
            (1, "a/backup"),
        ] {
            assert_eq!(
                from_clone(&remotes(&all[..count]), "").as_deref(),
                Ok(expected)
            );
        }
    }

    #[test]
    fn a_stored_default_comes_before_the_order() {
        let clone = remotes(&[
            ("origin", "git@github.com:me/tool.git"),
            ("upstream", "git@github.com:them/tool.git"),
        ]);
        let base = "remote.origin.gh-resolved base\n";
        assert_eq!(from_clone(&clone, base).as_deref(), Ok("me/tool"));
        let named = "remote.origin.gh-resolved others/tool\n";
        assert_eq!(from_clone(&clone, named).as_deref(), Ok("others/tool"));
    }

    #[test]
    fn a_clone_without_a_remote_on_github_has_no_repository() {
        let clone = remotes(&[("origin", "https://gitlab.com/me/tool.git")]);
        assert_eq!(from_clone(&clone, ""), Err(Problem::NoRemoteOnGitHub));
        assert_eq!(from_clone("", ""), Err(Problem::NoRemoteOnGitHub));
    }
}

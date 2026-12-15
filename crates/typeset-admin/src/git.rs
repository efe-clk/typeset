//! What git says about the site, from the `git` program of this computer.
//! Nothing here changes the repository, the remote one included.

use std::path::Path;
use std::process::Command;

use serde::Serialize;

/// The site's repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Git {
    /// None without a branch (a commit is checked out).
    branch: Option<String>,
    /// The remote branch it is published to: `origin/main`.
    upstream: Option<String>,
    /// Commits that are not there yet, and those only there (as of the last
    /// fetch).
    ahead: usize,
    behind: usize,
    /// The files that differ from what is there; without an upstream, from
    /// the last commit.
    changes: Vec<Change>,
    /// The last commits that are there, the newest first.
    releases: Vec<Release>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Change {
    /// The file, relative to the site.
    path: String,
    kind: Kind,
    /// Where it was, if it was moved.
    from: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Added,
    Modified,
    Deleted,
    Renamed,
}

/// A commit with files of the site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Release {
    id: String,
    /// When it was made, in milliseconds since 1970.
    at: i64,
    note: String,
    /// How many files it changed.
    files: usize,
}

/// How many commits are listed.
const RELEASES: &str = "5";

/// Reads the repository the site at `root` is in; none if it is in none, in a
/// folder its repository ignores, or this computer has no git.
pub(crate) fn read(root: &Path) -> Result<Option<Git>, String> {
    let prefix = match run(root, &["rev-parse", "--show-prefix"]) {
        Ok(prefix) => prefix.trim_end().to_owned(),
        Err(Failure::NoGit) => return Ok(None),
        Err(Failure::Said(message)) if message.contains("not a git repository") => {
            return Ok(None);
        }
        Err(Failure::Said(message)) => return Err(message),
    };
    if run(root, &["check-ignore", "--quiet", "."]).is_ok() {
        return Ok(None);
    }
    read_in(root, &prefix).map(Some).map_err(|err| match err {
        Failure::NoGit => "there is no git".to_owned(),
        Failure::Said(message) => message,
    })
}

fn read_in(root: &Path, prefix: &str) -> Result<Git, Failure> {
    let status = run(
        root,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
            "--",
            ".",
        ],
    )?;
    let header = |name: &str| {
        status
            .split('\0')
            .find_map(|line| line.strip_prefix("# branch.")?.strip_prefix(name))
            .map(|value| value.trim().to_owned())
    };
    let has_commits = header("oid").is_some_and(|id| id != "(initial)");
    let upstream = header("upstream").filter(|_| has_commits);
    let distance = header("ab").unwrap_or_default();
    let mut distance = distance
        .split(' ')
        .map(|count| count.trim_start_matches(['+', '-']).parse().unwrap_or(0));

    let mut changes = if has_commits {
        let base = match &upstream {
            // What both have: what came in there since is no change of ours.
            Some(upstream) => run(root, &["merge-base", "HEAD", upstream])?
                .trim()
                .to_owned(),
            None => "HEAD".to_owned(),
        };
        let diff = ["diff", "--name-status", "-z", "-M", "--relative", &base];
        let diff = run(root, &[&diff[..], &["--", "."]].concat())?;
        differences(&diff)
    } else {
        let files = run(root, &["ls-files", "-z", "--", "."])?;
        files
            .split_terminator('\0')
            .map(|path| Change::new(Kind::Added, path))
            .collect()
    };
    changes.extend(status.split('\0').filter_map(|line| {
        // Files git does not know yet, from the repository's folder.
        let path = line.strip_prefix("? ")?.strip_prefix(prefix)?;
        Some(Change::new(Kind::Added, path))
    }));
    changes.sort_by(|a, b| a.path.cmp(&b.path));

    let releases = if has_commits {
        let tip = upstream.as_deref().unwrap_or("HEAD");
        let format = "--format=%x01%h%x00%ct%x00%s%x00";
        let log = ["log", "-n", RELEASES, "--first-parent", format];
        let log = run(root, &[&log[..], &["--shortstat", tip, "--", "."]].concat())?;
        log.split('\x01').filter_map(release).collect()
    } else {
        Vec::new()
    };
    Ok(Git {
        branch: header("head").filter(|name| name != "(detached)"),
        upstream,
        ahead: distance.next().unwrap_or(0),
        behind: distance.next().unwrap_or(0),
        changes,
        releases,
    })
}

impl Change {
    fn new(kind: Kind, path: &str) -> Self {
        Self {
            path: path.to_owned(),
            kind,
            from: None,
        }
    }
}

/// The changes in the output of `git diff --name-status -z`: `M`, a path;
/// `R087`, two.
fn differences(diff: &str) -> Vec<Change> {
    let mut parts = diff.split_terminator('\0');
    let mut changes = Vec::new();
    while let (Some(status), Some(path)) = (parts.next(), parts.next()) {
        let change = match status.chars().next() {
            Some('A') => Change::new(Kind::Added, path),
            Some('D') => Change::new(Kind::Deleted, path),
            Some('R' | 'C') => Change {
                from: Some(path.to_owned()),
                ..Change::new(Kind::Renamed, parts.next().unwrap_or(path))
            },
            _ => Change::new(Kind::Modified, path),
        };
        changes.push(change);
    }
    changes
}

/// A commit in the output of `git log`: three fields, then ` 2 files
/// changed, …`.
fn release(text: &str) -> Option<Release> {
    let mut fields = text.splitn(4, '\0');
    let (id, at, note) = (fields.next()?, fields.next()?, fields.next()?);
    let files = fields.next()?.trim_start().split(' ').next();
    Some(Release {
        id: id.to_owned(),
        at: at.parse::<i64>().ok()? * 1000,
        note: note.to_owned(),
        files: files.and_then(|count| count.parse().ok()).unwrap_or(0),
    })
}

enum Failure {
    /// This computer has no git.
    NoGit,
    Said(String),
}

/// The output of `git <args>` in the site's folder.
fn run(root: &Path, args: &[&str]) -> Result<String, Failure> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        // Only reading: no lock on the index, no question, one language.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        // The repository is that of the folder.
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => Failure::NoGit,
            _ => Failure::Said(err.to_string()),
        })?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let said = String::from_utf8_lossy(&output.stderr);
        Err(Failure::Said(said.trim().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// Runs git as somebody, whatever this computer's settings are.
    fn git(dir: &Path, args: &[&str]) {
        let output = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
            .args([
                "-c",
                "init.defaultBranch=main",
                "-c",
                "commit.gpgSign=false",
            ])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn kinds(git: &Git) -> Vec<(&str, Kind)> {
        git.changes
            .iter()
            .map(|change| (change.path.as_str(), change.kind))
            .collect()
    }

    #[test]
    fn a_site_in_a_folder_of_a_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("work/site");
        write(
            &root,
            "content/a.typ",
            "A\nand more, so that it is found again\n",
        );
        write(&root, "content/b.typ", "B\n");
        write(&root, "content/ç d.typ", "D\n");
        // No repository, then one without a commit.
        assert_eq!(read(&root).unwrap(), None);
        let work = dir.path().join("work");
        git(&work, &["init", "-q"]);
        let site = read(&root).unwrap().unwrap();
        assert_eq!(site.branch.as_deref(), Some("main"));
        assert_eq!(site.changes.len(), 3);
        assert_eq!(site.releases, []);

        git(&work, &["add", "."]);
        git(&work, &["commit", "-qm", "İlk sürüm"]);
        let site = read(&root).unwrap().unwrap();
        assert_eq!((site.upstream.as_deref(), &*site.changes), (None, &[][..]));
        assert_eq!(site.releases[0].note, "İlk sürüm");
        assert_eq!(site.releases[0].files, 3);

        // Published: from then on, what differs from there counts.
        let remote = dir.path().join("remote.git");
        git(dir.path(), &["init", "-q", "--bare", "remote.git"]);
        git(
            &work,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        );
        git(&work, &["push", "-qu", "origin", "main"]);
        write(&work, "README.md", "not the site's");
        fs::rename(root.join("content/a.typ"), root.join("content/new.typ")).unwrap();
        write(&root, "content/b.typ", "B2\n");
        git(&work, &["add", "."]);
        git(&work, &["commit", "-qm", "Second"]);
        fs::remove_file(root.join("content/ç d.typ")).unwrap();
        write(&root, "content/e.typ", "E\n");
        let site = read(&root).unwrap().unwrap();
        assert_eq!(site.upstream.as_deref(), Some("origin/main"));
        assert_eq!((site.ahead, site.behind), (1, 0));
        assert_eq!(
            kinds(&site),
            [
                ("content/b.typ", Kind::Modified),
                ("content/e.typ", Kind::Added),
                ("content/new.typ", Kind::Renamed),
                ("content/ç d.typ", Kind::Deleted),
            ]
        );
        assert_eq!(site.changes[2].from.as_deref(), Some("content/a.typ"));
        // The commit that is not there yet is none of its releases.
        assert_eq!(site.releases.len(), 1);

        // The repository keeps nothing of a folder it ignores.
        let ignored = work.join("target/site");
        write(&ignored, "content/a.typ", "A\n");
        write(&work, ".gitignore", "/target\n");
        assert_eq!(read(&ignored).unwrap(), None);
    }
}

//! `typeset check --external`: whether links to other sites still work.
//!
//! Every external http(s) link is requested once, several at a time: `HEAD`
//! first and, if that does not succeed, `GET` (some servers do not answer
//! `HEAD` properly). Redirects are followed. A link is broken if the final
//! answer is an error or the server cannot be reached in time. Answers that
//! usually mean "no robots" rather than "gone" (401, 403, 429) are not
//! reported.
//!
//! Links that worked are remembered in `.typeset/cache/links.json` for a day,
//! so repeated checks do not ask the same servers again.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use typeset_typst::Diagnostic;

use crate::cache::CACHE_DIR;
use crate::output::grouped;
use crate::site::Site;

/// How to check external links.
#[derive(Debug, Clone)]
pub struct ExternalOptions {
    /// How long one request may take.
    pub timeout: Duration,
    /// How many requests run at once.
    pub parallel: usize,
}

impl Default for ExternalOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
            parallel: 8,
        }
    }
}

/// How long a link that worked is not asked again.
const REMEMBER: u64 = 24 * 60 * 60;

/// What a server answered.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Works,
    /// The server does not tell (it refuses robots or is rate-limiting).
    Unknown,
    Broken(String),
}

impl Site {
    /// Checks external links (as [`crate::build::Build::external_links`]
    /// gives them); broken ones are warnings, one per link, with the pages
    /// that use it.
    pub fn check_external(
        &self,
        links: &BTreeMap<String, Vec<String>>,
        options: &ExternalOptions,
    ) -> Vec<Diagnostic> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let cache_path = self.root.join(CACHE_DIR).join("links.json");
        let mut remembered: BTreeMap<String, u64> = if self.use_cache {
            fs::read(&cache_path)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        };
        remembered.retain(|_, checked| now.saturating_sub(*checked) < REMEMBER);

        let agent: ureq::Agent = ureq::Agent::config_builder()
            .user_agent(concat!("typeset-link-check/", env!("CARGO_PKG_VERSION")))
            .timeout_global(Some(options.timeout))
            .http_status_as_error(false)
            .max_redirects(10)
            .build()
            .into();
        let unchecked: Vec<&String> = links
            .keys()
            .filter(|link| !remembered.contains_key(*link))
            .collect();
        let check = || -> Vec<(&String, Outcome)> {
            unchecked
                .par_iter()
                .map(|link| (*link, probe(&agent, link)))
                .collect()
        };
        let outcomes = match rayon::ThreadPoolBuilder::new()
            .num_threads(options.parallel.max(1))
            .build()
        {
            Ok(pool) => pool.install(check),
            Err(_) => check(),
        };

        let mut broken = BTreeMap::new();
        for (link, outcome) in outcomes {
            match outcome {
                Outcome::Works => {
                    remembered.insert(link.clone(), now);
                }
                Outcome::Unknown => {}
                Outcome::Broken(problem) => {
                    broken.insert(
                        format!("external link `{link}` {problem}"),
                        links[link].clone(),
                    );
                }
            }
        }
        if self.use_cache {
            save(cache_path, &remembered);
        }
        grouped(broken, Diagnostic::warning)
    }
}

/// Asks the server behind `link`.
fn probe(agent: &ureq::Agent, link: &str) -> Outcome {
    if let Ok(response) = agent.head(link).call()
        && response.status().as_u16() < 400
    {
        return Outcome::Works;
    }
    match agent.get(link).call() {
        Ok(response) => {
            let status = response.status();
            match status.as_u16() {
                code if code < 400 => Outcome::Works,
                401 | 403 | 429 => Outcome::Unknown,
                code => Outcome::Broken(format!(
                    "answered {code}{}",
                    status
                        .canonical_reason()
                        .map(|reason| format!(" {reason}"))
                        .unwrap_or_default()
                )),
            }
        }
        Err(err) => Outcome::Broken(format!("could not be reached ({err})")),
    }
}

/// Writes the remembered links; failing only means asking again next time.
fn save(path: PathBuf, remembered: &BTreeMap<String, u64>) {
    let Ok(json) = serde_json::to_vec(remembered) else {
        return;
    };
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&temp, json))
        .and_then(|()| fs::rename(&temp, &path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
}

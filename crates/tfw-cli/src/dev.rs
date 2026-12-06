//! `tfw dev`: serve the site locally and rebuild it on every change.

use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;

use tfw_server::{DevOptions, Event};
use tfw_site::site::{Exclusion, slash_path};

use crate::report;
use crate::site_cmd::{self, SiteArgs};

#[derive(Debug, clap::Args)]
pub(crate) struct DevArgs {
    #[command(flatten)]
    site: SiteArgs,

    /// The port to listen on; 0 picks a free one.
    #[arg(long, default_value_t = 1111)]
    port: u16,

    /// The address to listen on. The default only accepts this computer.
    #[arg(long, default_value = "127.0.0.1")]
    host: IpAddr,

    /// Open the site in the web browser.
    #[arg(long)]
    open: bool,
}

pub(crate) fn run(args: &DevArgs) -> ExitCode {
    if site_cmd::has_base_url(&args.site) {
        return report::setup_error(
            "--base-url has no effect with `tfw dev`: the site is served at the server's address",
        );
    }
    let (root, mut site) = match site_cmd::site_options(&args.site, "development") {
        Ok(found) => found,
        Err(message) => return report::setup_error(&message),
    };
    site.dev = true;
    let open = args.open;
    let reporter: tfw_server::Reporter = Arc::new(move |event| show(event, open));
    let options = DevOptions {
        root,
        site,
        address: SocketAddr::new(args.host, args.port),
    };
    match tfw_server::serve(options, reporter) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => report::setup_error(&message),
    }
}

fn show(event: Event<'_>, open: bool) {
    let message = match event {
        Event::Listening(url) => {
            if open {
                open_browser(url);
            }
            format!("serving the site at {url} (Ctrl+C to stop)\n")
        }
        Event::LoadFailed(message) => {
            report::diagnostics(&[tfw_typst::Diagnostic::error(message)]);
            "the site could not be loaded; still serving the last good version\n".into()
        }
        Event::SearchFailed(message) => {
            report::diagnostics(&[tfw_typst::Diagnostic::error(message)]);
            "the search index could not be made; search shows the last one\n".into()
        }
        Event::Built {
            build,
            reused,
            changed,
            elapsed,
            served,
        } => {
            report::diagnostics(&build.warnings);
            report::diagnostics(&build.errors);
            let what = match changed {
                [] => "built".to_owned(),
                [one] => format!("rebuilt after `{}` changed", slash_path(one)),
                [first, rest @ ..] => {
                    format!(
                        "rebuilt after `{}` and {} more changed",
                        slash_path(first),
                        rest.len()
                    )
                }
            };
            let drafts = build
                .excluded
                .iter()
                .filter(|page| page.reason == Exclusion::Draft)
                .count();
            let mut line = format!(
                "{what} in {} ms: {} errors, {} warnings",
                elapsed.as_millis(),
                build.errors.len(),
                build.warnings.len()
            );
            if build.cached > 0 {
                line += &format!(", {} pages from the cache", build.cached);
            }
            if reused > 0 {
                line += &format!(", {reused} unchanged");
            }
            if drafts > 0 {
                line += &format!(", {drafts} drafts left out");
            }
            if !served {
                line += "; still serving the last good version";
            }
            line + "\n"
        }
    };
    let _ = anstream::stderr().lock().write_all(message.as_bytes());
}

/// Opens `url` with the system's web browser; failures are only reported.
fn open_browser(url: &str) {
    let result = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
    if let Err(err) = result {
        report::diagnostics(&[tfw_typst::Diagnostic::error(format!(
            "cannot open the web browser: {err}"
        ))]);
    }
}

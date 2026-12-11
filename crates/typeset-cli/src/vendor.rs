//! `typeset vendor`: copies the packages the site uses into `vendor/packages/`.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use typeset_site::vendor::VENDOR_DIR;
use typeset_site::{LoadOptions, Site, SiteOptions};

use crate::{EXIT_FAILED, report};

#[derive(Debug, clap::Args)]
pub(crate) struct VendorArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// Configuration profile: `[env.<name>]` in `site.toml`.
    /// Defaults to `TYPESET_ENV`, then `production`.
    #[arg(long)]
    env: Option<String>,

    /// Never download packages: copy only what is already on this machine.
    #[arg(long)]
    offline: bool,

    /// How many pages to compile at once. Defaults to the number of CPU cores.
    #[arg(long, short)]
    jobs: Option<usize>,
}

pub(crate) fn run(args: &VendorArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    if args.jobs == Some(0) {
        return report::setup_error("--jobs must be at least 1");
    }
    let options = SiteOptions {
        config: LoadOptions {
            profile: args.env.clone(),
            default_profile: "production".into(),
            vars: std::env::vars().collect(),
            overrides: Vec::new(),
        },
        offline: args.offline,
        jobs: args.jobs,
        // Every page must be compiled to see its packages.
        cache: false,
        ..SiteOptions::default()
    };
    let site = match Site::load(&root, &options) {
        Ok(site) => site,
        Err(err) => return report::setup_error(&err.to_string()),
    };
    let result = site.vendor();
    report::diagnostics(&result.errors);

    let mut text = String::new();
    if result.copied.is_empty() {
        text.push_str(&format!("nothing to copy into {VENDOR_DIR}"));
    } else {
        text.push_str(&format!(
            "copied {} {} into {VENDOR_DIR}: {}",
            result.copied.len(),
            if result.copied.len() == 1 {
                "package"
            } else {
                "packages"
            },
            result.copied.join(", ")
        ));
    }
    if !result.present.is_empty() {
        text.push_str(&format!("; already there: {}", result.present.join(", ")));
    }
    text.push('\n');
    if !result.unused.is_empty() {
        text.push_str(&format!(
            "not used by any page (remove them by hand if they are not needed): {}\n",
            result.unused.join(", ")
        ));
    }
    let _ = anstream::stderr().lock().write_all(text.as_bytes());
    if result.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_FAILED)
    }
}

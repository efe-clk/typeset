//! `typeset admin`: the admin panel, next to the development server.

use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::process::ExitCode;
use std::sync::Arc;

use typeset_admin::Admin;
use typeset_server::{DevOptions, DevServer};
use typeset_site::config::Override;

use crate::site_cmd::{self, SiteArgs};
use crate::{dev, report};

/// Where the panel and the site are, unless told otherwise.
const PANEL_PORT: u16 = 1112;
const SITE_PORT: u16 = 1111;

#[derive(Debug, clap::Args)]
pub(crate) struct AdminArgs {
    #[command(flatten)]
    site: SiteArgs,

    /// The port of the panel [default: 1112, or a free one if it is taken].
    #[arg(long)]
    port: Option<u16>,

    /// The port of the site, which the panel shows as a preview
    /// [default: 1111, or a free one if it is taken].
    #[arg(long)]
    site_port: Option<u16>,

    /// Do not open the panel in the web browser.
    #[arg(long)]
    no_open: bool,
}

pub(crate) fn run(args: &AdminArgs) -> ExitCode {
    if site_cmd::has_base_url(&args.site) {
        return report::setup_error(
            "--base-url has no effect with `typeset admin`: the site is served at the server's address",
        );
    }
    match start(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => report::setup_error(&message),
    }
}

fn start(args: &AdminArgs) -> Result<(), String> {
    let (_, published) = site_cmd::site_options(&args.site, "production")?;
    let (root, mut site) = site_cmd::site_options(&args.site, "development")?;
    site.dev = true;
    // The panel's preview is for who writes them.
    for key in ["build.drafts", "build.future"] {
        let shown = Override::new("typeset admin", key, true);
        site.config.overrides.push(shown);
    }
    let server = DevServer::bind(DevOptions {
        root,
        site,
        address: address(args.site_port, SITE_PORT),
    })?;
    let admin = Admin::bind(server, published, address(args.port, PANEL_PORT))?;
    let message = format!("the panel is at {} (Ctrl+C to stop)\n", admin.link());
    let _ = anstream::stderr().lock().write_all(message.as_bytes());
    if !args.no_open {
        dev::open_browser(admin.link());
    }
    admin.run(Arc::new(|event| dev::show(event, false)))
}

/// This computer only, at the port asked for; else at the `usual` one, or a
/// free one if that is taken (by the panel of another site).
fn address(asked: Option<u16>, usual: u16) -> SocketAddr {
    let at = |port| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    asked.map(at).unwrap_or_else(|| {
        let is_free = TcpListener::bind(at(usual)).is_ok();
        at(if is_free { usual } else { 0 })
    })
}

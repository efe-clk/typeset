//! `typeset preview`: serve the built site (`dist/`) the way the deployed Caddy
//! server does, to see it before publishing.

use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::process::ExitCode;

use typeset_server::PreviewOptions;
use typeset_site::output::DEFAULT_OUT_DIR;

use crate::report;

#[derive(Debug, clap::Args)]
pub(crate) struct PreviewArgs {
    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,

    /// The built site, relative to the site folder.
    #[arg(long, default_value = DEFAULT_OUT_DIR)]
    out: PathBuf,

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

pub(crate) fn run(args: &PreviewArgs) -> ExitCode {
    let root = match crate::root(args.root.as_ref()) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    let dir = root.join(&args.out);
    if !dir.is_dir() {
        return report::setup_error(&format!(
            "`{}` does not exist; run `typeset build` first",
            dir.display()
        ));
    }
    let options = PreviewOptions {
        dir: dir.clone(),
        address: SocketAddr::new(args.host, args.port),
    };
    let open = args.open;
    let listening = |url: &str| {
        let message = format!(
            "serving `{}` at {url} as it is deployed (Ctrl+C stops)\n",
            dir.display()
        );
        let _ = anstream::stderr().lock().write_all(message.as_bytes());
        if open {
            crate::dev::open_browser(url);
        }
    };
    match typeset_server::preview(options, listening) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => report::setup_error(&message),
    }
}

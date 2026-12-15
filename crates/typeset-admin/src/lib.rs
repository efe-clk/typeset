//! The admin panel: `typeset admin` (KR-16).
//!
//! The panel edits the site's own files; they and git stay the only truth.
//! It runs next to the development server of `typeset dev` ([`DevServer`]),
//! in one process with one watcher and one build: the server shows the site
//! as it is, the panel changes it.
//!
//! - The panel has an address of its own, apart from the site's. To a
//!   browser they are two origins, so the site's scripts cannot use the
//!   panel ([`access`] says who can).
//! - `/api/v1/` is the panel's JSON API ([`api`]). It is internal: only the
//!   interface this crate ships uses it, and it changes with it.
//! - Everything else is the interface ([`ui`]): TypeScript and Preact,
//!   compiled by typeset's own asset pipeline and put into the binary.
//!
//! Nothing here is used by `typeset build`: the published site has no panel.

use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;

use typeset_server::{Companion, DevServer, Event, Reporter};
use typeset_site::SiteOptions;

mod access;
mod api;
mod edits;
mod files;
mod git;
mod overview;
mod panel;
mod preferences;
mod thumbnail;
mod ui;

use access::Access;
use files::SiteFiles;
use panel::Panel;

/// The panel, listening but not yet serving.
pub struct Admin {
    server: DevServer,
    listener: TcpListener,
    panel: Arc<Panel>,
    link: String,
}

impl Admin {
    /// The panel of the site `server` serves, listening at `address`.
    /// `published` is how the site is built to be published.
    pub fn bind(
        server: DevServer,
        published: SiteOptions,
        address: SocketAddr,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind(address)
            .map_err(|err| format!("cannot listen at {address}: {err}"))?;
        let address = listener
            .local_addr()
            .map_err(|err| format!("cannot read the panel's address: {err}"))?;
        let url = url::Url::parse(&format!("http://{address}/"))
            .map_err(|err| format!("the panel's address is not valid: {err}"))?;
        let files = SiteFiles::open(server.root())
            .map_err(|err| format!("cannot open `{}`: {err}", server.root().display()))?;
        let (access, key) = Access::new(&url);
        Ok(Self {
            link: format!("{url}?{}={key}", ui::KEY_PARAMETER),
            panel: Arc::new(Panel::new(access, files, &server, published)),
            server,
            listener,
        })
    }

    /// The link that opens the panel. It holds the key: only for the owner.
    pub fn link(&self) -> &str {
        &self.link
    }

    /// Serves the panel and the site until Ctrl+C.
    pub fn run(self, report: Reporter) -> Result<(), String> {
        let app = api::app(self.panel.clone());
        let companion = Companion {
            listener: self.listener,
            app,
        };
        let panel = self.panel;
        let both: Reporter = Arc::new(move |event: Event<'_>| {
            panel.note(&event);
            report(event);
        });
        self.server.run(Some(companion), both)
    }
}

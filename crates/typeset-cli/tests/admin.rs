//! `typeset admin` end to end, in a real browser.

#[path = "common/browser.rs"]
mod browser;
#[path = "common/cdp.rs"]
mod cdp;
mod common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use cdp::Page;
use common::Server;

/// A small site: path and text of each file.
fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let config = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n";
    for (path, text) in [("site.toml", config)].iter().chain(files) {
        write(dir.path(), path, text);
    }
    dir
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn the_link_opens_the_panel_and_it_follows_the_site() {
    let Some(browser) = browser::find() else {
        return;
    };
    let dir = site(&[
        ("content/index.typ", "Home"),
        (
            "content/draft.typ",
            "#metadata((draft: true))<frontmatter>\nDraft",
        ),
    ]);
    let (mut server, link) = Server::admin(dir.path());

    let mut page = Page::open(&browser);
    page.goto(&link);
    page.wait("document.querySelector('#build')?.dataset.state === 'ready'");
    // The key does not stay in the address.
    assert_eq!(page.eval("location.pathname + location.search"), "/");
    assert_eq!(page.eval("document.cookie"), "");

    // The site is shown at its own address, drafts too.
    let site_url = page.text("main a");
    let panel_url = link.split('?').next().unwrap();
    assert_ne!(site_url, panel_url);

    write(dir.path(), "content/index.typ", "#let x =");
    page.wait("document.querySelector('#build').dataset.state === 'failed'");
    write(dir.path(), "content/index.typ", "Fixed");
    page.wait("document.querySelector('#build').dataset.state === 'ready'");
    assert_eq!(page.problems, Vec::<String>::new());

    page.goto(&format!("{site_url}draft/"));
    page.wait("document.body.innerText.includes('Draft')");
    // A script of the site cannot use the panel.
    let stolen = page.eval(&format!(
        "fetch('{panel_url}api/v1/status', {{ credentials: 'include' }})\
         .then((answer) => answer.text(), () => 'refused')"
    ));
    assert_eq!(stolen, "refused");
    let sent = page.eval(&format!(
        "fetch('{panel_url}api/v1/files/content/index.typ', {{\
           method: 'PUT', credentials: 'include', mode: 'no-cors', body: '{{}}'\
         }}).then((answer) => answer.type, () => 'refused')"
    ));
    assert_eq!(sent, "refused");
    let file = fs::read_to_string(dir.path().join("content/index.typ"));
    assert_eq!(file.unwrap(), "Fixed");

    assert!(server.interrupt(Duration::from_secs(5)));
}

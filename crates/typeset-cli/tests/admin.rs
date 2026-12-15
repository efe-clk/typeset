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
    page.wait(
        "document.querySelector('h1.state') && document.querySelectorAll('.pages .pg').length === 2",
    );
    // The key does not stay in the address.
    assert_eq!(page.eval("location.pathname + location.search"), "/");
    assert_eq!(page.eval("document.cookie"), "");

    // The site is shown at its own address, drafts too.
    let site_url = page
        .eval("document.querySelector('header.top a.open').href")
        .as_str()
        .unwrap()
        .to_owned();
    let panel_url = link.split('?').next().unwrap();
    assert_ne!(site_url, panel_url);
    assert_eq!(
        page.eval("document.querySelectorAll('.pages .pg.draft').length"),
        1
    );
    assert_eq!(
        page.eval("document.querySelectorAll('.pages .pg.bad').length"),
        0
    );

    write(dir.path(), "content/index.typ", "#let x =");
    page.wait(
        "document.querySelectorAll('.pages .pg.bad').length === 1 && document.querySelector('.slug .is-red')",
    );
    write(dir.path(), "content/index.typ", "Fixed");
    page.wait(
        "document.querySelectorAll('.pages .pg.bad').length === 0 && !document.querySelector('.slug .is-red')",
    );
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

#[test]
fn overview_corrects_a_broken_link_creates_a_draft_and_undoes_both() {
    let Some(browser) = browser::find() else {
        return;
    };
    let dir = site(&[
        (
            "content/index.typ",
            "#metadata((title: \"Home\", summary: \"Welcome\"))<frontmatter>\n#link(\"/aboot/\")[About]\n",
        ),
        (
            "content/about.typ",
            "#metadata((title: \"About\", summary: \"About us\"))<frontmatter>\nHello\n",
        ),
    ]);
    let (mut server, link) = Server::admin(dir.path());
    let panel_url = link.split('?').next().unwrap().to_owned();

    let mut page = Page::open(&browser);
    page.goto(&link);
    page.wait(
        "document.querySelectorAll('.pages .pg.bad').length === 1 && document.querySelector('#notes .notes > li')",
    );

    // Clicking the broken page opens its correction inline with the suggested fix.
    page.eval("document.querySelector('.pages .pg.bad').click()");
    page.wait("document.querySelector('#notes .fixit .btn.first')");
    assert!(page.text("#notes .fixit").contains("/about/"));

    // Applying the fix updates the source file and clears the error.
    page.eval("document.querySelector('#notes .fixit .btn.first').click()");
    page.wait("document.querySelectorAll('.pages .pg.bad').length === 0");
    let text = fs::read_to_string(dir.path().join("content/index.typ")).unwrap();
    assert!(text.contains("/about/"), "{text}");

    // Undoing restores the original file without reopening the correction form.
    page.eval("document.querySelector('.toast button').click()");
    page.wait("document.querySelectorAll('.pages .pg.bad').length === 1");
    let text = fs::read_to_string(dir.path().join("content/index.typ")).unwrap();
    assert!(text.contains("/aboot/"), "{text}");
    assert_eq!(
        page.eval("document.querySelector('#notes .fixit') === null"),
        true
    );

    // Creating a draft via the New page dialog writes the file, and Undo removes it.
    page.eval("document.querySelector('.acts .btn.first').click()");
    page.wait("document.querySelector('dialog.ask[open] input.big')");
    page.eval(
        "(() => { \
           const input = document.querySelector('dialog.ask input.big'); \
           input.value = 'Second note'; \
           input.dispatchEvent(new Event('input', { bubbles: true })); \
         })()",
    );
    page.wait("!document.querySelector('dialog.ask .btn.first').disabled");
    page.eval("document.querySelector('dialog.ask .btn.first').click()");
    page.wait("document.querySelectorAll('.pages .pg').length === 3");
    assert!(dir.path().join("content/second-note.typ").is_file());

    page.eval("document.querySelector('.toast button').click()");
    page.wait("document.querySelectorAll('.pages .pg').length === 2");
    assert!(!dir.path().join("content/second-note.typ").exists());

    // Running "Check the site" finishes cleanly.
    page.eval("document.querySelectorAll('.acts .btn')[1].click()");
    page.wait("document.querySelector('.toast.on') && !document.querySelectorAll('.acts .btn')[1].disabled");

    // Language and theme preferences persist across reloads.
    page.eval("document.querySelector('footer.slug button[lang=\"tr\"]').click()");
    page.eval("document.querySelector('footer.slug [role=\"group\"]:nth-of-type(2) button:nth-of-type(2)').click()");
    page.wait("document.documentElement.lang === 'tr' && document.documentElement.dataset.theme === 'dark'");
    page.goto(&panel_url);
    page.wait("document.querySelector('h1.state') && document.documentElement.lang === 'tr' && document.documentElement.dataset.theme === 'dark'");

    assert_eq!(page.problems, Vec::<String>::new());
    assert!(server.interrupt(Duration::from_secs(5)));
}

//! Installing themes: `typeset_site::install` and `typeset.lock`.

use std::fs;
use std::path::Path;
use std::process::Command;

use typeset_site::install::{self, Source};
use typeset_site::lock::{self, LOCK_FILE, Lock};
use typeset_site::{LoadOptions, Site, SiteOptions};

const SITE_TOML: &str = "schema_version = 1\ntitle = \"Site\"\nbase_url = \"https://example.com\"\n\
                         # the site's theme\ntheme = \"old\" # keep this\n\n\
                         [build]\nminify = false\nnot_found = false\n";

fn theme_toml(name: &str, extra: &str) -> String {
    format!("schema_version = 1\nname = \"{name}\"\nversion = \"1.2.0\"\n{extra}")
}

/// A site in `dir/site`, and a theme `docs` in `dir/src/docs`.
fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let site = dir.path().join("site");
    write(&site, "site.toml", SITE_TOML);
    write(&site, "content/index.typ", "= Home\n");
    write(&site, "themes/old/templates/page.html", "old");
    let theme = dir.path().join("src/docs");
    write(&theme, "theme.toml", &theme_toml("docs", ""));
    write(
        &theme,
        "templates/page.html",
        "<!DOCTYPE html><html><head><title>t</title></head><body>DOCS {{ page.content }}</body></html>",
    );
    write(&theme, ".git/HEAD", "ignored");
    dir
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn options() -> SiteOptions {
    SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        ..SiteOptions::default()
    }
}

#[test]
fn a_folder_is_installed_locked_and_used() {
    let dir = setup();
    let site = dir.path().join("site");
    let installed = install::install(&site, "../src/docs", &site).unwrap();
    assert_eq!(installed.name, "docs");
    assert_eq!(installed.version, "1.2.0");
    assert!(site.join("themes/docs/templates/page.html").is_file());
    assert!(!site.join("themes/docs/.git").exists());
    assert!(!site.join(".typeset/tmp").read_dir().unwrap().any(|_| true));

    let lock = Lock::read(&site).unwrap().unwrap();
    let locked = lock.get("docs").unwrap();
    assert_eq!(locked.source, "../src/docs");
    assert_eq!(locked.version, "1.2.0");
    assert_eq!(
        locked.hash,
        lock::tree_hash(&site.join("themes/docs")).unwrap()
    );

    assert!(install::set_site_theme(&site, "docs").unwrap());
    assert!(!install::set_site_theme(&site, "docs").unwrap());
    let toml = fs::read_to_string(site.join("site.toml")).unwrap();
    assert!(
        toml.contains("# the site's theme\ntheme = \"docs\" # keep this\n"),
        "{toml}"
    );
    let site_data = Site::load(&site, &options()).unwrap();
    let build = site_data.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    assert!(
        !build.warnings.iter().any(|w| w.message.contains("theme")),
        "{:#?}",
        build.warnings
    );

    // Installing it again is refused.
    let err = install::install(&site, "../src/docs", &site).unwrap_err();
    assert!(err.contains("already installed"), "{err}");

    // A theme changed by hand is a warning.
    write(&site, "themes/docs/templates/extra.html", "x");
    let build = Site::load(&site, &options()).unwrap().build();
    let warnings: Vec<String> = build
        .warnings
        .iter()
        .map(|w| w.message.to_string())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("the files of the theme `docs` changed")),
        "{warnings:#?}"
    );
}

#[test]
fn a_locked_theme_that_is_missing_is_an_error() {
    let dir = setup();
    let site = dir.path().join("site");
    install::install(&site, "../src/docs", &site).unwrap();
    fs::remove_dir_all(site.join("themes/docs")).unwrap();
    let check = lock::check(&site);
    assert_eq!(check.errors.len(), 1);
    assert!(
        check.errors[0].contains("`themes/docs/` is missing")
            && check.errors[0].contains("typeset theme add ../src/docs"),
        "{:?}",
        check.errors
    );
    let build = Site::load(&site, &options()).unwrap().build();
    assert!(!build.succeeded());
}

#[test]
fn users_and_removal() {
    let dir = setup();
    let site = dir.path().join("site");
    write(
        &dir.path().join("src/child"),
        "theme.toml",
        &theme_toml("child", "extends = \"docs\"\n"),
    );
    let child = install::install(&site, "../src/child", &site).unwrap();
    assert_eq!(child.missing_parent.as_deref(), Some("docs"));
    let docs = install::install(&site, "../src/docs", &site).unwrap();
    assert_eq!(docs.missing_parent, None);
    install::set_site_theme(&site, "docs").unwrap();
    assert_eq!(
        install::users(&site, "docs"),
        ["the site (site.toml)", "the theme `child`"]
    );
    install::remove(&site, "docs").unwrap();
    install::remove(&site, "child").unwrap();
    assert!(!site.join("themes/docs").exists());
    assert!(!site.join(LOCK_FILE).exists());
    let err = install::remove(&site, "docs").unwrap_err();
    assert!(err.contains("there is no theme `docs`"), "{err}");
}

#[test]
fn themes_need_theme_toml_and_this_typeset() {
    let dir = setup();
    let site = dir.path().join("site");
    write(&dir.path().join("src/bare"), "templates/page.html", "x");
    let err = install::install(&site, "../src/bare", &site).unwrap_err();
    assert!(err.contains("has no `theme.toml`"), "{err}");

    write(
        &dir.path().join("src/future"),
        "theme.toml",
        &theme_toml("future", "typeset = \">=99\"\n"),
    );
    let err = install::install(&site, "../src/future", &site).unwrap_err();
    assert!(err.contains("works with typeset `>=99"), "{err}");
    assert!(!site.join("themes/future").exists());

    let err = install::install(&site, "../src/nothing", &site).unwrap_err();
    assert!(err.contains("is not a folder"), "{err}");
}

#[test]
fn missing_npm_packages_are_listed() {
    let dir = setup();
    let site = dir.path().join("site");
    write(
        &site,
        "package.json",
        "{\"dependencies\": {\"preact\": \"^10.0.0\"}}",
    );
    write(
        &dir.path().join("src/npm"),
        "theme.toml",
        &theme_toml("npm", "\n[npm]\npreact = \"^10.24\"\nlit = \"^3\"\n"),
    );
    let installed = install::install(&site, "../src/npm", &site).unwrap();
    assert_eq!(installed.missing_npm, ["lit@^3"]);
}

/// A `.tar.gz` of `files`, each (path, data); a path is written as is,
/// even if it leaves the folder. `link` adds a symbolic link.
fn tarball(files: &[(&str, &str)], link: Option<&str>) -> Vec<u8> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    for (path, data) in files {
        let mut header = tar::Header::new_gnu();
        let name = &mut header.as_gnu_mut().unwrap().name;
        name[..path.len()].copy_from_slice(path.as_bytes());
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_entry_type(tar::EntryType::Regular);
        header.set_cksum();
        builder.append(&header, data.as_bytes()).unwrap();
    }
    if let Some(link) = link {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        header.set_cksum();
        builder
            .append_link(&mut header, link, "/etc/passwd")
            .unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

#[test]
fn archives_are_unpacked_safely() {
    let dir = setup();
    let site = dir.path().join("site");
    let toml = theme_toml("packed", "");
    fs::write(
        dir.path().join("packed.tar.gz"),
        tarball(
            &[
                ("packed-1.2.0/theme.toml", &toml),
                ("packed-1.2.0/templates/page.html", "x"),
            ],
            None,
        ),
    )
    .unwrap();
    let installed = install::install(&site, "../packed.tar.gz", &site).unwrap();
    assert_eq!(installed.name, "packed");
    assert!(site.join("themes/packed/templates/page.html").is_file());

    fs::write(
        dir.path().join("escape.tar.gz"),
        tarball(&[("theme.toml", &toml), ("../evil.txt", "x")], None),
    )
    .unwrap();
    let err = install::install(&site, "../escape.tar.gz", &site).unwrap_err();
    assert!(err.contains("a path outside its folder"), "{err}");
    assert!(!dir.path().join("evil.txt").exists());
    assert!(!site.join(".typeset/evil.txt").exists());

    fs::write(
        dir.path().join("link.tar.gz"),
        tarball(&[("theme.toml", &toml)], Some("passwd")),
    )
    .unwrap();
    let err = install::install(&site, "../link.tar.gz", &site).unwrap_err();
    assert!(err.contains("not a plain file or folder"), "{err}");

    let big = "x".repeat(usize::try_from(install::MAX_BYTES).unwrap() + 1);
    fs::write(
        dir.path().join("big.tar.gz"),
        tarball(&[("theme.toml", &toml), ("static/big.txt", &big)], None),
    )
    .unwrap();
    let err = install::install(&site, "../big.tar.gz", &site).unwrap_err();
    assert!(err.contains("50 MB"), "{err}");
    assert!(!site.join("themes/big").exists());
}

fn has_git() -> bool {
    Command::new("git").arg("--version").output().is_ok()
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
}

#[test]
fn git_sources_are_locked_to_a_commit() {
    if !has_git() {
        return;
    }
    let dir = setup();
    let site = dir.path().join("site");
    let repo = dir.path().join("src/docs");
    fs::remove_dir_all(repo.join(".git")).unwrap();
    git(&repo, &["init", "--quiet"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "one"]);
    git(&repo, &["tag", "v1.2.0"]);
    write(&repo, "templates/later.html", "later");
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "two"]);

    let url = format!("file://{}", repo.display());
    let source = format!("{url}#v1.2.0");
    assert_eq!(
        Source::parse(&source, &site),
        Source::Git {
            url: url.clone(),
            reference: Some("v1.2.0".into())
        }
    );
    install::install(&site, &source, &site).unwrap();
    assert!(site.join("themes/docs/templates/page.html").is_file());
    assert!(!site.join("themes/docs/templates/later.html").exists());
    assert!(!site.join("themes/docs/.git").exists());
    let lock = Lock::read(&site).unwrap().unwrap();
    let locked = lock.get("docs").unwrap();
    assert_eq!(locked.source, url);
    assert_eq!(locked.reference.as_deref(), Some("v1.2.0"));
    assert_eq!(locked.commit.as_ref().map(String::len), Some(40));

    let err = install::install(&site, &format!("{url}#nope"), &site).unwrap_err();
    assert!(err.contains("git could not fetch"), "{err}");
}

#[test]
fn site_toml_gets_the_theme_in_any_form() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        "title = \"S\"\n\n[build]\nminify = false\n",
    )
    .unwrap();
    install::set_site_theme(root, "docs").unwrap();
    let text = fs::read_to_string(root.join("site.toml")).unwrap();
    assert_eq!(install::site_theme(root).as_deref(), Some("docs"));
    assert!(
        text.find("theme").unwrap() < text.find("[build]").unwrap(),
        "{text}"
    );

    fs::write(
        root.join("site.toml"),
        "title = \"S\"\n\n[theme]\nname = \"old\" # here\n\n[theme.options]\naccent = \"#000000\"\n",
    )
    .unwrap();
    install::set_site_theme(root, "docs").unwrap();
    let text = fs::read_to_string(root.join("site.toml")).unwrap();
    assert!(text.contains("name = \"docs\""), "{text}");
    assert!(text.contains("accent = \"#000000\""), "{text}");

    fs::write(
        root.join("site.toml"),
        "title = \"S\"\ntheme = { name = \"old\", options = { a = 1 } }\n",
    )
    .unwrap();
    install::set_site_theme(root, "docs").unwrap();
    assert_eq!(install::site_theme(root).as_deref(), Some("docs"));
}

/// The site in `setup()`, with `docs` installed from its folder and used,
/// a setting set and its own copy of the theme's `page.html`.
fn installed_site(dir: &Path) -> std::path::PathBuf {
    let site = dir.join("site");
    let src = dir.join("src/docs");
    write(
        &src,
        "theme.toml",
        &theme_toml(
            "docs",
            "\n[options.accent]\ntype = \"color\"\ndefault = \"#111111\"\n\n\
             [options.wide]\ntype = \"bool\"\ndefault = false\n",
        ),
    );
    write(&src, "templates/gone.html", "gone");
    write(&src, "assets/logo.svg", "<svg/>");
    install::install(&site, "../src/docs", &site).unwrap();
    install::set_site_theme(&site, "docs").unwrap();
    let toml = fs::read_to_string(site.join("site.toml")).unwrap();
    fs::write(
        site.join("site.toml"),
        format!(
            "{}\n[theme]\nname = \"docs\"\n\n[theme.options]\n# brand colour\naccent = \"#ff0000\"\n",
            toml.replace("theme = \"docs\" # keep this\n", "")
        ),
    )
    .unwrap();
    write(&site, "templates/page.html", "the site's own page");
    write(&site, "templates/gone.html", "the site's own gone");
    dir.join("src/docs")
}

/// Version 1.3.0 of `docs` in `src`: `accent` renamed to `color`, a new
/// required setting, a changed, an added and a removed file.
fn new_version(src: &Path) {
    write(
        src,
        "theme.toml",
        &theme_toml(
            "docs",
            "\n[options.color]\ntype = \"color\"\ndefault = \"#111111\"\nrenamed_from = \"accent\"\n\n\
             [options.wide]\ntype = \"bool\"\ndefault = false\n\n\
             [options.title]\ntype = \"string\"\nrequired = true\n",
        )
        .replace("1.2.0", "1.3.0"),
    );
    write(
        src,
        "templates/page.html",
        "<!DOCTYPE html><html><head><title>t</title></head><body>NEW {{ page.content }}</body></html>",
    );
    write(src, "templates/new.html", "new");
    fs::remove_file(src.join("templates/gone.html")).unwrap();
}

#[test]
fn upgrades_show_what_changes_then_apply() {
    let dir = setup();
    let src = installed_site(dir.path());
    let site = dir.path().join("site");
    new_version(&src);

    let plan = typeset_site::upgrade::plan(&site, "docs", None).unwrap();
    assert_eq!(
        (plan.old_version.as_str(), plan.new_version.as_str()),
        ("1.2.0", "1.3.0")
    );
    assert_eq!(plan.added, ["templates/new.html"]);
    assert_eq!(plan.changed, ["templates/page.html", "theme.toml"]);
    assert_eq!(plan.removed, ["templates/gone.html"]);
    assert!(!plan.changed_by_hand);
    let overridden: Vec<&str> = plan.overridden.iter().map(|o| o.path.as_str()).collect();
    assert_eq!(overridden, ["templates/page.html", "templates/gone.html"]);
    let diff = &plan.overridden[0].diff;
    assert!(
        diff.contains("--- docs 1.2.0/templates/page.html")
            && diff.contains("-<!DOCTYPE html><html><head><title>t</title></head><body>DOCS")
            && diff.contains("+<!DOCTYPE html><html><head><title>t</title></head><body>NEW"),
        "{diff}"
    );
    assert!(plan.errors.is_empty(), "{:?}", plan.errors);
    assert_eq!(plan.renames, [("accent".to_owned(), "color".to_owned())]);
    assert_eq!(plan.notes.len(), 1);
    assert!(plan.notes[0].contains("title"), "{:?}", plan.notes);

    plan.apply(&site, false).unwrap();
    assert!(site.join("themes/docs/templates/new.html").is_file());
    assert!(!site.join("themes/docs/templates/gone.html").exists());
    let toml = fs::read_to_string(site.join("site.toml")).unwrap();
    assert!(toml.contains("color = \"#ff0000\""), "{toml}");
    assert!(!toml.contains("accent"), "{toml}");
    let lock = Lock::read(&site).unwrap().unwrap();
    assert_eq!(lock.get("docs").unwrap().version, "1.3.0");
    assert!(lock::check(&site).warnings.is_empty());
    assert!(!site.join(".typeset/tmp").read_dir().unwrap().any(|_| true));

    let plan = typeset_site::upgrade::plan(&site, "docs", None).unwrap();
    assert!(plan.is_same());
}

#[test]
fn upgrades_stop_on_removed_settings_and_hand_changes() {
    let dir = setup();
    let src = installed_site(dir.path());
    let site = dir.path().join("site");
    write(
        &src,
        "theme.toml",
        &theme_toml("docs", "\n[options.wide]\ntype = \"bool\"\n").replace("1.2.0", "1.3.0"),
    );
    let plan = typeset_site::upgrade::plan(&site, "docs", None).unwrap();
    assert_eq!(plan.errors.len(), 1);
    assert!(plan.errors[0].contains("`accent`"), "{:?}", plan.errors);
    assert!(plan.apply(&site, true).is_err());
    assert!(site.join("themes/docs/templates/gone.html").is_file());

    // Without the setting, a theme changed by hand still needs --force.
    let toml = fs::read_to_string(site.join("site.toml")).unwrap();
    fs::write(
        site.join("site.toml"),
        toml.replace("accent = \"#ff0000\"\n", ""),
    )
    .unwrap();
    write(&site, "themes/docs/templates/mine.html", "mine");
    let plan = typeset_site::upgrade::plan(&site, "docs", None).unwrap();
    assert!(plan.changed_by_hand);
    let err = plan.apply(&site, false).unwrap_err();
    assert!(err.contains("--force"), "{err}");
    let plan = typeset_site::upgrade::plan(&site, "docs", None).unwrap();
    plan.apply(&site, true).unwrap();
    assert!(!site.join("themes/docs/templates/mine.html").exists());

    let err = typeset_site::upgrade::plan(&site, "docs", Some("v2"))
        .err()
        .unwrap();
    assert!(err.contains("not a git address"), "{err}");
    let err = typeset_site::upgrade::plan(&site, "old", None)
        .err()
        .unwrap();
    assert!(err.contains("not in typeset.lock"), "{err}");
}

#[test]
fn git_themes_upgrade_to_a_tag() {
    if !has_git() {
        return;
    }
    let dir = setup();
    let site = dir.path().join("site");
    let repo = dir.path().join("src/docs");
    fs::remove_dir_all(repo.join(".git")).unwrap();
    git(&repo, &["init", "--quiet"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "one"]);
    git(&repo, &["tag", "v1.2.0"]);
    write(
        &repo,
        "theme.toml",
        &theme_toml("docs", "").replace("1.2.0", "1.3.0"),
    );
    git(&repo, &["commit", "--quiet", "-am", "two"]);
    git(&repo, &["tag", "v1.3.0"]);

    let url = format!("file://{}", repo.display());
    install::install(&site, &format!("{url}#v1.2.0"), &site).unwrap();
    let plan = typeset_site::upgrade::plan(&site, "docs", None).unwrap();
    assert!(plan.is_same());
    let plan = typeset_site::upgrade::plan(&site, "docs", Some("v1.3.0")).unwrap();
    assert_eq!(plan.new_version, "1.3.0");
    plan.apply(&site, false).unwrap();
    let lock = Lock::read(&site).unwrap().unwrap();
    let locked = lock.get("docs").unwrap();
    assert_eq!(locked.reference.as_deref(), Some("v1.3.0"));
    assert_eq!(locked.version, "1.3.0");
}

#[test]
fn eject_copies_or_extends() {
    let dir = setup();
    let site = dir.path().join("site");
    write(
        &dir.path().join("src/docs"),
        "templates/list.html",
        "{% block main %}{% endblock %}{% block aside %}{% endblock %}",
    );
    install::install(&site, "../src/docs", &site).unwrap();
    let eject = typeset_site::upgrade::eject;

    assert_eq!(
        eject(&site, "docs", "templates/page.html", false).unwrap(),
        "templates/page.html"
    );
    assert_eq!(
        fs::read(site.join("templates/page.html")).unwrap(),
        fs::read(site.join("themes/docs/templates/page.html")).unwrap()
    );
    let err = eject(&site, "docs", "templates/page.html", false).unwrap_err();
    assert!(err.contains("already has"), "{err}");

    eject(&site, "docs", "templates/list.html", true).unwrap();
    let text = fs::read_to_string(site.join("templates/list.html")).unwrap();
    assert!(
        text.starts_with("{% extends \"@theme/list.html\" %}"),
        "{text}"
    );
    assert!(text.contains("main, aside"), "{text}");

    for (file, message) in [
        ("../site.toml", "not a path inside the theme"),
        ("theme.toml", "describes the theme"),
        ("templates/none.html", "has no file"),
    ] {
        let err = eject(&site, "docs", file, false).unwrap_err();
        assert!(err.contains(message), "{file}: {err}");
    }
    let err = eject(&site, "docs", "theme.toml", true).unwrap_err();
    assert!(err.contains("describes the theme"), "{err}");
}

/// The themes typeset comes with are installed by name; a folder with such
/// a name is written with `./`.
#[test]
fn a_built_in_theme_is_installed_by_name() {
    let dir = setup();
    let site = dir.path().join("site");
    let installed = install::install(&site, "docs", &site).unwrap();
    assert_eq!(installed.name, "docs");
    assert!(
        site.join("themes/docs/templates/partials/sidebar.html")
            .is_file()
    );
    let source = || {
        Lock::read(&site)
            .unwrap()
            .unwrap()
            .get("docs")
            .unwrap()
            .source
            .clone()
    };
    assert_eq!(source(), "typeset:docs");
    assert!(lock::check(&site).errors.is_empty());
    // An upgrade takes it from the running typeset.
    let upgrade = typeset_site::upgrade::plan(&site, "docs", None).unwrap();
    assert!(upgrade.is_same());

    install::remove(&site, "docs").unwrap();
    write(&site, "docs/theme.toml", &theme_toml("docs", ""));
    let installed = install::install(&site, "./docs", &site).unwrap();
    assert_eq!(installed.version, "1.2.0");
    assert_eq!(source(), "./docs");
    assert!(
        typeset_site::upgrade::plan(&site, "docs", None)
            .unwrap()
            .is_same()
    );

    let err = install::install(&site, "typeset:nothing", &site).unwrap_err();
    assert_eq!(
        err,
        "typeset has no theme `nothing`; it comes with `default`, `docs`"
    );
}

/// The same lock file gives the same site: installing again from what it
/// says gives the same files, and two builds, in different folders, give the
/// same bytes.
#[test]
fn the_same_lock_gives_the_same_bytes() {
    let dir = setup();
    let first = dir.path().join("site");
    let second = dir.path().join("elsewhere/copy");
    for path in ["site.toml", "content/index.typ"] {
        write(
            &second,
            path,
            &fs::read_to_string(first.join(path)).unwrap(),
        );
    }
    for site in [&first, &second] {
        install::install(site, "docs", site).unwrap();
        install::set_site_theme(site, "docs").unwrap();
    }
    let lock = |site: &Path| fs::read_to_string(site.join("typeset.lock")).unwrap();
    assert_eq!(lock(&first), lock(&second));

    let build = |site: &Path| {
        let options = SiteOptions {
            now: Some(1_798_761_600),
            ..options()
        };
        let site = Site::load(site, &options).unwrap();
        let built = site.build();
        assert!(built.succeeded(), "{:?}", built.errors);
        let out = site.root.join("dist");
        built.output.unwrap().write(&site, &out).unwrap();
        lock::tree_hash(&out).unwrap()
    };
    let hash = build(&first);
    assert_eq!(hash, build(&second));
    assert_eq!(hash, build(&first));
}

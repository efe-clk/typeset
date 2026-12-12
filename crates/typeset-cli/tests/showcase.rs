//! The showcase site (`examples/showcase`) builds without errors or
//! warnings and has an output of every feature.

#[path = "common/browser.rs"]
mod browser;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn typeset(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        // Its dates are in 2026; 2030 stays in the future.
        .env("SOURCE_DATE_EPOCH", "1798761600")
        .output()
        .unwrap()
}

/// A copy of the showcase, without its cache and output. Its builds are
/// offline: TypeScript and the npm packages, which its scripts need, are
/// downloaded first.
fn showcase() -> tempfile::TempDir {
    typeset_assets::typescript::tsc(true).unwrap();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase");
    let dir = tempfile::tempdir().unwrap();
    copy(&source, dir.path());
    let out = typeset(dir.path(), &["install"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    dir
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == ".typeset" || name == "dist" || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(&name));
        } else {
            fs::copy(&path, to.join(&name)).unwrap();
        }
    }
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join("dist").join(path)).unwrap_or_else(|err| panic!("`{path}`: {err}"))
}

#[test]
fn the_showcase_builds_cleanly() {
    let dir = showcase();
    let out = typeset(dir.path(), &["build", "--offline", "--strict"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains(": 0 errors, 0 warnings;"), "{stderr}");

    let root = dir.path();
    let exists = |path: &str| root.join("dist").join(path).is_file();
    for path in [
        "index.html",
        "index.pdf",
        // Made by the TypeScript build hook hooks/stats.ts.
        "stats.json",
        "404.html",
        "robots.txt",
        "humans.txt",
        "images/card.png",
        "_redirects.caddy",
        "pagefind/pagefind.js",
        "belgeler/metin/index.html",
        "rehber/kurulum/index.html",
        "rehber/kurulum/kurulum.pdf",
        "rehber/manzara-800w.avif",
        "haberler/tfw-0-1-0/index.html",
        "haberler/page/2/index.html",
        "haberler/atom.xml",
        "haberler/rss.xml",
        "haberler/feed.json",
        "tags/duyuru/atom.xml",
        "tags/typst/page/2/index.html",
        "series/ilk-adimlar/index.html",
        "categories/icerik/index.html",
        // Made from data/team.toml, in both languages.
        "ekip/ada/index.html",
        "ekip/ada/ada.pdf",
        "en/team/can/index.html",
        "haber-arsivi/index.html",
        "en/index.html",
        "en/contact/index.html",
        "en/news/atom.xml",
        "en/404.html",
    ] {
        assert!(exists(path), "missing `{path}`");
    }
    // Drafts and future posts stay out; `pdf: false` has no PDF.
    assert!(!exists("haberler/taslak/index.html"));
    assert!(!exists("haberler/yol-haritasi/index.html"));
    assert!(!exists("iletisim/iletisim.pdf"));

    // A page made from data: the entry, its news, its translation, and the
    // menu its collection put itself into.
    let ada = read(root, "ekip/ada/index.html");
    for part in [
        "<h1>Ada Yıldız</h1>",
        "Yayın yönetmeni",
        "<strong>son okumayı</strong>",
        "01.03.2025",
        "href=\"/haberler/pdf-surumleri/\"",
        "href=\"/en/team/ada/\"",
        "<a href=\"/ekip/\" aria-current=\"true\">Ekip</a>",
        "<summary class=\"active\">Hakkında</summary>",
    ] {
        assert!(ada.contains(part), "missing `{part}` in {ada}");
    }
    // The archive by year and month, newest first.
    let archive = read(root, "haber-arsivi/index.html");
    let main = &archive[archive.find("<main").unwrap()..];
    let places: Vec<usize> = [
        "2026</h2>",
        "12.2026</h3>",
        "/tfw-0-1-0/",
        "11.2026</h3>",
        "/mathml/",
    ]
    .iter()
    .map(|part| {
        main.find(part)
            .unwrap_or_else(|| panic!("no `{part}` in {main}"))
    })
    .collect();
    assert!(places.is_sorted(), "{places:?}");
    // The series of a chapter, and the pages that belong with it.
    let chapter = read(root, "rehber/veri/index.html");
    for part in [
        "İleri konular",
        "2/7",
        "href=\"/rehber/site-verisi/\"",
        "rel=\"next\"",
    ] {
        assert!(chapter.contains(part), "missing `{part}`");
    }

    // The theme's stylesheet, with the site's own part bundled in.
    let css: Vec<PathBuf> = fs::read_dir(root.join("dist/assets/css"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(css.len(), 1, "{css:?}");
    let css = fs::read_to_string(&css[0]).unwrap();
    assert!(css.contains(".feature-grid") && css.contains(".hl-code"));

    // The sitemap leaves out pages that are canonical elsewhere or noindex.
    let sitemap = read(root, "sitemap.xml");
    assert!(sitemap.contains("/rehber/yazmak/"));
    assert!(!sitemap.contains("baska-yerde") && !sitemap.contains("/arsiv/"));

    // The home page: the site's own template and words, every chapter of
    // the guide (a page reading the site data is listed too) and the news.
    let home = read(root, "index.html");
    assert!(home.contains("class=\"hero\""), "{home}");
    assert!(home.contains(">Rehbere başla</a>"), "{home}");
    assert!(home.contains("/rehber/site-verisi/"), "{home}");
    assert!(home.contains("<a href=\"/haberler/tfw-0-1-0/\">"), "{home}");
    assert!(home.contains("hreflang=\"en\""), "{home}");
    assert!(home.contains("\"@type\":\"WebSite\""), "{home}");
    // The site's footer, with its own menu.
    assert!(home.contains("<a href=\"/arsiv/\">Arşiv</a>"), "{home}");

    // Pages from the vendored package, the shared `_ortak.typ`, the data
    // API, math and its SVG fallback.
    let drawings = read(root, "rehber/cizimler/index.html");
    assert!(drawings.contains("class=\"note\""), "{drawings}");
    let install = read(root, "rehber/kurulum/index.html");
    assert!(install.contains("class=\"key\""), "{install}");
    assert!(install.contains("Bu sayfada kullanılanlar:"), "{install}");
    assert!(install.contains("hreflang=\"en\" lang=\"en\">Installation</a>"));
    let data = read(root, "rehber/site-verisi/index.html");
    assert!(data.contains("tfw 0.1.0 yayında"), "{data}");
    let math = read(root, "rehber/matematik/index.html");
    assert!(math.contains("<math") && math.contains("<svg"), "{math}");

    // Each language: its own site name, menu, words and dates.
    let news = read(root, "en/news/index.html");
    assert!(news.contains(">Typeset Guide</a>"), "{news}");
    assert!(news.contains("<a href=\"/en/about/\">About</a>"), "{news}");
    assert!(news.contains("Skip to content"), "{news}");
    assert!(news.contains("hreflang=\"tr\" href=\"https://showcase.example.com/haberler/\""));
    let list = read(root, "haberler/index.html");
    assert!(list.contains("Kasım 2026</time>"), "{list}");
    assert!(read(root, "en/404.html").contains("Page not found"));
    let contact = read(root, "en/contact/index.html");
    assert!(contact.contains("hreflang=\"tr\""), "{contact}");

    // Open Graph images from the theme's `og.typ`, for pages without their
    // own image.
    let og = math
        .split("<meta property=\"og:image\" content=\"https://showcase.example.com/")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("{math}"));
    assert!(
        og.starts_with("og/rehber/matematik.") && og.ends_with(".png"),
        "{og}"
    );
    assert!(exists(og), "missing `{og}`");
    // The theme's script on every page, a page's own script and data, with
    // their shared chunks (`_dom.ts`, the `typeset` module) preloaded once and
    // every tag with its integrity.
    let scripts = read(root, "rehber/betikler/index.html");
    assert!(
        scripts.contains("id=\"typeset-data-satislar\""),
        "{scripts}"
    );
    assert!(scripts.contains("src=\"/assets/js/grafik."), "{scripts}");
    assert!(home.contains("src=\"/assets/js/main."), "{home}");
    assert_eq!(
        scripts.matches("rel=\"modulepreload\"").count(),
        2,
        "{scripts}"
    );
    assert_eq!(
        scripts.matches(" integrity=\"sha384-").count(),
        4,
        "{scripts}"
    );
    // The islands: what they show without their script, when they load.
    let parts = read(root, "rehber/etkilesimli-parcalar/index.html");
    for part in [
        "Sepet boş.",
        "data-load=\"interaction\"",
        "data-load=\"visible\" data-margin=\"200px\"",
    ] {
        assert!(parts.contains(part), "{part}: {parts}");
    }
    assert!(!home.contains("data-island"), "{home}");
    let photos = read(root, "rehber/tablolar-ve-gorseller/index.html");
    assert!(photos.contains("content=\"https://showcase.example.com/rehber/manzara.jpg\""));
}

/// The same content with every theme: no warning (accessibility included),
/// and HTML a browser does not have to repair.
#[test]
fn the_showcase_builds_cleanly_with_every_theme() {
    let dir = showcase();
    let root = dir.path();
    for env in ["production", "docs", "guide"] {
        let out = typeset(root, &["build", "--offline", "--strict", "--env", env]);
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(0), "{env}: {stderr}");
        let mut pages = Vec::new();
        html_files(&root.join("dist"), &mut pages);
        assert!(pages.len() > 30, "{env}: {}", pages.len());
        for page in pages {
            let problems =
                typeset_site::theme_check::html_problems(&fs::read_to_string(&page).unwrap());
            assert!(
                problems.is_empty(),
                "{env}: {}: {problems:?}",
                page.display()
            );
        }

        let chapter = read(root, "rehber/yazmak/index.html");
        let home = read(root, "index.html");
        match env {
            "docs" => {
                // The sections chosen in site.toml, in that order.
                let guide = home.find("class=\"section\"><a href=\"/rehber/\"");
                let news = home.find("class=\"section\"><a href=\"/haberler/\"");
                assert!(guide.is_some() && guide < news, "{home}");
                assert!(
                    chapter.contains("<a href=\"/rehber/yazmak/\" aria-current=\"page\">"),
                    "{chapter}"
                );
                for link in [
                    "class=\"previous\" href=\"/rehber/ilk-site/\" rel=\"prev\"",
                    "class=\"next\" href=\"/rehber/matematik/\" rel=\"next\"",
                    "/typeset/edit/main/examples/showcase/content/rehber/yazmak.typ\"",
                    "class=\"page-toc\"",
                ] {
                    assert!(chapter.contains(link), "{link}: {chapter}");
                }
                assert!(read(root, "en/index.html").contains("href=\"/en/guide/installation/\""));
            }
            // `default` below it, with other defaults and its own part.
            "guide" => {
                assert!(chapter.contains("class=\"chapters\""), "{chapter}");
                assert!(chapter.contains("data-font=\"sans\""), "{chapter}");
                assert!(read(root, "haberler/index.html").contains("class=\"page-list cards\""));
                let css = fs::read_dir(root.join("dist/assets/typeset"))
                    .unwrap()
                    .map(|entry| entry.unwrap())
                    .find(|entry| entry.file_name().to_string_lossy().starts_with("theme."))
                    .unwrap();
                let css = fs::read_to_string(css.path()).unwrap();
                assert!(
                    css.contains("--accent-light") && css.contains("#8a3b12"),
                    "{css}"
                );
            }
            _ => assert!(!chapter.contains("class=\"chapters\""), "{chapter}"),
        }
    }
}

fn html_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            // Pagefind's own files.
            if !path.ends_with("pagefind") {
                html_files(&path, files);
            }
        } else if path.extension().is_some_and(|ext| ext == "html") {
            files.push(path);
        }
    }
}

#[test]
fn the_development_profile_shows_drafts_and_future_posts() {
    let dir = showcase();
    let out = typeset(
        dir.path(),
        &["build", "--offline", "--strict", "--env", "development"],
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let root = dir.path().join("dist");
    assert!(root.join("haberler/taslak/index.html").is_file());
    assert!(root.join("haberler/yol-haritasi/index.html").is_file());
}

/// The scripts run in a real browser, served with the `Content-Security-Policy`
/// of `deploy/Caddyfile`: the page's chart is drawn from its data and the
/// code blocks get their copy buttons. Without Chromium or Chrome the test
/// is skipped, except on CI.
#[test]
fn the_scripts_run_in_a_browser() {
    let Some(browser) = browser::find() else {
        return;
    };
    let dir = showcase();
    let out = typeset(dir.path(), &["build", "--offline", "--strict"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let address = browser::serve(dir.path().join("dist"));
    let dom = browser::dom(&browser, &format!("http://{address}/rehber/betikler/"));
    assert!(
        dom.contains("data-drawn=\"true\""),
        "the chart was not drawn:\n{dom}"
    );
    assert!(
        dom.contains("<figcaption>Aylık satışlar</figcaption>"),
        "{dom}"
    );
    assert!(dom.contains("<rect "), "{dom}");
    assert!(
        dom.contains("<button type=\"button\" class=\"copy\">Kopyala</button>"),
        "no copy buttons:\n{dom}"
    );
}

/// Uses the islands of the interactive parts chapter as a reader does.
const USE_ISLANDS: &str = r##"
const violations: string[] = [];
document.addEventListener("securitypolicyviolation", (event) => {
  violations.push(`${event.violatedDirective} ${event.blockedURI}`);
});
const until = async (what: () => boolean) => {
  for (let i = 0; i < 500 && !what(); i++) await new Promise((done) => setTimeout(done, 20));
};
const get = (id: string) => document.getElementById(id)!;
const text = (id: string) => get(id).textContent!.trim().replace(/\s+/g, " ");
const ready = (el: Element) => el.hasAttribute("data-island-ready");
const loaded = (name: string) =>
  performance.getEntriesByType("resource").some((entry) => entry.name.includes(name));

const log: Record<string, unknown> = {};
await until(() => ready(get("cart")));
log.before = [text("cart"), loaded("/add-to-cart."), loaded("/quiz.")];
for (const product of document.querySelectorAll(".product")) {
  product.querySelector("button")!.click();
  await until(() => ready(product));
}
await until(() => text("cart").startsWith("Sepette 2"));
log.cart = text("cart").replace(/\d+,\d+/, "($&)");
get("quiz").scrollIntoView();
await until(() => ready(get("quiz")));
const right = () => get("quiz").querySelector("[role=status]")!.textContent;
log.quiz = [right()];
get("quiz").querySelectorAll("input")[1]!.click();
await until(() => right() !== "0 / 2 doğru");
(log.quiz as unknown[]).push(right());
log.violations = violations;
await fetch("/log", { method: "POST", body: JSON.stringify(log) });
export {};
"##;

/// The islands of the showcase in a real browser: two that talk, one of
/// them loaded by the first click, and a Preact component loaded when it
/// comes near the screen.
#[test]
fn the_islands_work_in_a_browser() {
    let Some(browser) = browser::find() else {
        return;
    };
    let dir = showcase();
    let root = dir.path();
    fs::write(root.join("assets/js/use.ts"), USE_ISLANDS).unwrap();
    let page = root.join("content/rehber/etkilesimli-parcalar.typ");
    let text = fs::read_to_string(&page).unwrap();
    fs::write(
        &page,
        text + "\n#import \"@typeset/web:0.1.0\": script\n#script(\"js/use.ts\")\n",
    )
    .unwrap();
    let out = typeset(root, &["build", "--offline", "--strict"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = browser::log(&browser, root.join("dist"), "/rehber/etkilesimli-parcalar/");
    let log: serde_json::Value = serde_json::from_str(&log).unwrap();
    assert_eq!(
        log,
        serde_json::json!({
            "before": ["Sepet boş.", false, false],
            "cart": "Sepette 2 kitap var: ₺(320,00)",
            "quiz": ["0 / 2 doğru", "1 / 2 doğru"],
            "violations": [],
        })
    );
}

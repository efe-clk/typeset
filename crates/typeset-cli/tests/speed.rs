//! Speed measurements (8.4) on a generated site of many pages: a clean build,
//! a cached build with nothing changed, a build after one page changed, a
//! build after a file every page imports changed, and `typeset dev` from saving
//! a page to the reload.
//!
//! Timing depends on the machine, so it runs only when asked:
//! `cargo test --release -p typeset-cli --test speed -- --ignored --nocapture`.
//! `SPEED_TEST_PAGES` sets the number of pages (1000); the names do not
//! start with `TYPESET_`, which typeset reads as settings of `site.toml`. With
//! `SPEED_TEST_CHECK` set (CI), a measurement over its limit fails the test;
//! with `GITHUB_STEP_SUMMARY` set, the results are added to the CI job's
//! summary.

// The measurements are the point.
#![allow(clippy::print_stderr)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use common::{Server, wait_for_event};

/// Limits for CI, about twice what GitHub's runners measured: a slowdown
/// beyond them fails the job.
const LIMITS: &[(&str, Duration)] = &[
    // A page per item of a data file (16.3).
    ("5000 items: clean build", Duration::from_secs(20)),
    ("5000 items: cached build", Duration::from_secs(10)),
    ("5000 items: one item changed", Duration::from_secs(15)),
    // Measured on 06.12.2026 (10.5) and updated in 17.7 with theme, hook, island and data.
    ("clean build", Duration::from_secs(4)),
    ("cached build", Duration::from_secs(2)),
    ("one page changed", Duration::from_secs(2)),
    ("shared file changed", Duration::from_secs(2)),
    ("typeset dev: save to reload (p95)", Duration::from_secs(1)),
];

/// Writes a site of `count` blog posts, a home page, a shared helper file,
/// a theme with options, a data file, an island, and a post_build hook (17.7).
fn generate(root: &Path, count: usize) {
    typeset_assets::typescript::tsc(true).unwrap();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"Hız Sitesi\"\nbase_url = \"https://speed.example.com/\"\n\
         default_lang = \"tr\"\n\n\
         [theme]\nname = \"bench\"\n[theme.options]\naccent = \"#0f6b63\"\n\n\
         [hooks]\npost_build = [\"hooks/stamp.sh\"]\n\n\
         [taxonomies]\ntags = { feed = true, paginate = 20 }\ncategories = {}\n\n\
         [build]\nsitemap = true\nrobots = true\nnot_found = true\nsearch = true\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("themes/bench")).unwrap();
    fs::write(
        root.join("themes/bench/theme.toml"),
        "schema_version = 1\nname = \"bench\"\nversion = \"1.0.0\"\n\n\
         [options.accent]\ntype = \"color\"\ndefault = \"#0b5cad\"\ncss = \"--accent\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("hooks")).unwrap();
    let hook = root.join("hooks/stamp.sh");
    fs::write(&hook, "#!/bin/sh\necho ok > \"$TYPESET_OUT/hook.txt\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::create_dir_all(root.join("data")).unwrap();
    fs::write(
        root.join("data/meta.toml"),
        "tagline = \"Ölçüm sitesi\"\nedition = 1\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("assets/islands")).unwrap();
    fs::write(
        root.join("assets/islands/counter.ts"),
        "import type { Island } from \"typeset\";\n\
         const init: Island<{ start: number }> = (el, props) => {\n\
           el.textContent = String(props.start);\n\
         };\n\
         export default init;\n",
    )
    .unwrap();
    let content = root.join("content");
    let posts = content.join("yazilar");
    fs::create_dir_all(&posts).unwrap();
    fs::write(
        content.join("_lib.typ"),
        "#let note(body) = block(fill: luma(240), inset: 6pt)[*Not:* #body]\n",
    )
    .unwrap();
    fs::write(
        content.join("index.typ"),
        "#import \"@typeset/web:0.1.0\": collection, data-file, island, page-link\n\
         #metadata((title: \"Ana sayfa\"))<frontmatter>\n\
         = #data-file(\"meta\").tagline\n\
         #island(\"islands/counter.ts\", props: (start: 1), load: \"visible\")[1]\n\
         == Son yazılar\n\
         #let posts = collection(\"yazilar\")\n\
         #for post in posts.slice(0, calc.min(20, posts.len())) [\n\
           - #page-link(post.path)[#post.title]\n\
         ]\n",
    )
    .unwrap();
    fs::write(
        posts.join("_collection.toml"),
        "title = \"Yazılar\"\npaginate = 20\nfeed = true\n",
    )
    .unwrap();
    for i in 0..count {
        let mut page = format!(
            "#import \"../_lib.typ\": note\n\
             #import \"@typeset/web:0.1.0\": page-link\n\
             #metadata((\n\
               title: \"Yazı {i}\",\n\
               date: datetime(year: 2025, month: {month}, day: {day}),\n\
               summary: \"Üretilmiş yazı {i}.\",\n\
               tags: (\"etiket-{a}\", \"etiket-{b}\"),\n\
               categories: \"kategori-{c}\",\n\
             ))<frontmatter>\n\n\
             = Giriş\n\n\
             #lorem(120)\n\n\
             Satır içi matematik: $x^{i} + y_1 = sqrt(z)$, ve *kalın* ile _eğik_ yazı.\n\n\
             $ sum_(k=1)^n k = (n(n+1)) / 2 $\n\n\
             == Kod\n\n\
             ```rust\nfn yazi_{i}() -> u32 {{\n    {i}\n}}\n```\n\n\
             - Birinci madde\n- İkinci madde\n  + İç içe\n\n\
             #note[Bu yazı hız ölçümü için üretildi.]\n\n\
             == Sonuç\n\n\
             #lorem(60)\n",
            month = i % 12 + 1,
            day = i % 28 + 1,
            a = i % 20,
            b = i % 7,
            c = i % 5,
        );
        if i % 10 == 0 {
            page.push_str(
                "\n#table(columns: 3, table.header[A][B][C], [1], [2], [3], [4], [5], [6])\n",
            );
        }
        if i > 0 {
            let _ = write!(
                page,
                "\nÖnceki: #page-link(\"yazi-{:04}.typ\")[Yazı {}]\n",
                i - 1,
                i - 1
            );
        }
        fs::write(posts.join(format!("yazi-{i:04}.typ")), page).unwrap();
    }
}

/// Runs `typeset build`; returns how long it took and the report.
fn build(root: &Path) -> (Duration, serde_json::Value) {
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(["build", "--offline", "--format", "json", "--root"])
        .arg(root)
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        .output()
        .unwrap();
    let took = started.elapsed();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    assert_eq!(report["status"], "ok", "{report:#}");
    (took, report)
}

/// Appends a line to `file`.
fn append(file: &Path, line: &str) {
    let mut text = fs::read_to_string(file).unwrap();
    text.push_str(line);
    fs::write(file, text).unwrap();
}

#[test]
#[ignore = "measures speed; run with --release -- --ignored"]
fn speed_of_a_large_site() {
    let count: usize = std::env::var("SPEED_TEST_PAGES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1000);
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    generate(root, count);
    let page = root
        .join("content/yazilar")
        .join(format!("yazi-{:04}.typ", count / 2));
    let mut results: Vec<(&str, Duration, String)> = Vec::new();

    let (took, report) = build(root);
    let pages = report["pages"].as_u64().unwrap();
    assert!(pages as usize > count, "{pages} pages");
    let rate = pages as f64 / took.as_secs_f64();
    results.push((
        "clean build",
        took,
        format!("{pages} pages, {rate:.0} pages/s"),
    ));

    let (took, report) = build(root);
    results.push((
        "cached build",
        took,
        format!("{} from the cache", report["cached"]),
    ));

    append(&page, "\nYeni bir paragraf.\n");
    let (took, report) = build(root);
    results.push((
        "one page changed",
        took,
        format!("{} from the cache", report["cached"]),
    ));

    append(&root.join("content/_lib.typ"), "#let extra = 1\n");
    let (took, report) = build(root);
    results.push((
        "shared file changed",
        took,
        format!("{} from the cache", report["cached"]),
    ));

    // `typeset dev`: from saving a page to the browser being told to reload.
    let server = Server::start(root);
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(300));
    let mut times = Vec::new();
    for round in 0..10 {
        let started = Instant::now();
        append(&page, &format!("\nDeğişiklik {round}.\n"));
        wait_for_event(&mut events, "reload");
        times.push(started.elapsed());
        // Let the watcher settle, as between two saves.
        std::thread::sleep(Duration::from_millis(250));
    }
    drop(server);
    times.sort();
    let at = |q: f64| times[((times.len() as f64 * q).ceil() as usize - 1).min(times.len() - 1)];
    results.push((
        "typeset dev: save to reload (p95)",
        at(0.95),
        format!("p50 {:.0?}", at(0.5)),
    ));

    report_results(&format!("{count} posts"), &results);
}

/// Pages made from a data file: a clean build, one with nothing changed and
/// one after an item changed.
#[test]
#[ignore = "measures speed; run with --release -- --ignored"]
fn speed_of_pages_from_data() {
    const ITEMS: usize = 5000;
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    generate(root, 0);
    let mut data = String::new();
    for i in 0..ITEMS {
        let _ = writeln!(
            data,
            "[[items]]\nslug = \"urun-{i}\"\nname = \"Ürün {i}\"\nkind = \"tür-{}\"\n\
             price = {}.5\nadded = 2025-{:02}-{:02}\nabout = \"Kısa bir *tanıtım* {i}.\"",
            i % 20,
            i % 90,
            i % 12 + 1,
            i % 28 + 1,
        );
    }
    let products = root.join("content/urunler");
    fs::create_dir_all(root.join("data")).unwrap();
    fs::create_dir_all(&products).unwrap();
    let file = root.join("data/urunler.toml");
    fs::write(&file, &data).unwrap();
    for (name, text) in [
        ("_collection.toml", "paginate = 50\nfeed = true\n"),
        (
            "_from_data.toml",
            "data = \"urunler\"\nitems = \"items\"\n\
             [fields]\ntitle = \"name\"\ndate = \"added\"\ntags = \"kind\"\n",
        ),
        (
            "_item.typ",
            "#import \"@typeset/web:0.1.0\": item\n\
             #eval(item().about, mode: \"markup\")\n\n\
             #table(columns: 2, [Fiyat], [#item().price], [Tür], [#item().kind])\n\n\
             #lorem(60)\n",
        ),
    ] {
        fs::write(products.join(name), text).unwrap();
    }
    let mut results = Vec::new();
    for name in [
        "5000 items: clean build",
        "5000 items: cached build",
        "5000 items: one item changed",
    ] {
        if name.ends_with("changed") {
            fs::write(&file, data.replace("tanıtım* 77.", "yazı* 77.")).unwrap();
        }
        let (took, report) = build(root);
        let note = format!(
            "{} pages, {} from the cache",
            report["pages"], report["cached"]
        );
        results.push((name, took, note));
    }
    report_results("pages from data", &results);
}

/// Shows the results, and holds them against [`LIMITS`] if asked.
fn report_results(title: &str, results: &[(&str, Duration, String)]) {
    let mut table = format!("| {title} | time | |\n|---|---:|---|\n");
    for (name, took, note) in results {
        let _ = writeln!(table, "| {name} | {took:.2?} | {note} |");
    }
    eprintln!("{table}");
    if let Ok(summary) = std::env::var("GITHUB_STEP_SUMMARY") {
        append(Path::new(&summary), &format!("## Speed\n\n{table}\n"));
    }
    if std::env::var_os("SPEED_TEST_CHECK").is_some() {
        for (name, took, _) in results {
            let (_, limit) = LIMITS.iter().find(|(n, _)| n == name).unwrap();
            assert!(
                took <= limit,
                "{name}: {took:?}, over the limit of {limit:?}"
            );
        }
    }
}

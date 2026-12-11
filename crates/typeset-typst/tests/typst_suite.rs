//! Typst's own test suite through typeset (8.3): thousands of small documents
//! that use every corner of the language. None may crash typeset (a panic, a
//! stack overflow) or take too long; errors are fine, and Typst's expected
//! output is not compared.
//!
//! Needs the suite on disk, so it is ignored by default: run
//! `scripts/typst-suite.sh`, which fetches it and runs this test.

// The test reports what it saw.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use typeset_typst::{Environment, EnvironmentOptions, PackageOptions};

/// The suite's own helper functions, which typeset does not have: without them
/// most tests would end at their first line. Files a test imports do not get
/// them (`module.typ` uses `conifer`): those tests end in an error.
const PRELUDE: &str = "\
#let test(a, b) = assert.eq(a, b)
#let test-repr(a, b) = assert.eq(repr(a), repr(b))
#let print(..args) = none
#let lines(count, numbering: \"A\") = range(1, count + 1).map(n => std.numbering(numbering, n)).join(\"\\n\")
#let bounds(body) = body
#let conifer = rgb(\"#9feb52\")
#let forest = rgb(\"#43a127\")
";

/// The longest a test may take before it counts as hanging.
const TIMEOUT: Duration = Duration::from_secs(120);

/// One test: its name and source, and the file it came from.
struct Test {
    name: String,
    source: String,
    dir: PathBuf,
}

/// The tests of a suite file: each starts with a `--- name attributes ---`
/// line.
fn tests_in(path: &Path) -> Vec<Test> {
    let text = fs::read_to_string(path).unwrap();
    let mut tests: Vec<Test> = Vec::new();
    for line in text.lines() {
        if let Some(header) = line
            .strip_prefix("--- ")
            .and_then(|rest| rest.strip_suffix(" ---"))
        {
            tests.push(Test {
                name: header.split(' ').next().unwrap().to_owned(),
                source: PRELUDE.to_owned(),
                dir: path.parent().unwrap().to_owned(),
            });
        } else if let Some(test) = tests.last_mut() {
            test.source.push_str(line);
            test.source.push('\n');
        }
    }
    tests
}

fn suite_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            suite_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "typ")
            && !path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".typeset-")
        {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "needs Typst's test suite: run scripts/typst-suite.sh"]
fn typst_suite() {
    let root = fs::canonicalize(std::env::var("TYPST_SUITE").expect("TYPST_SUITE")).unwrap();
    let filter = std::env::var("TYPST_SUITE_FILTER").unwrap_or_default();

    let mut files = Vec::new();
    suite_files(&root.join("tests/suite"), &mut files);
    let tests: Vec<Test> = files
        .iter()
        .filter(|path| path.to_string_lossy().contains(&filter))
        .flat_map(|path| tests_in(path))
        .collect();
    assert!(!tests.is_empty(), "no tests in {}", root.display());

    let mut options = EnvironmentOptions::new(&root);
    options.font_dirs = vec![root.join("assets/fonts")];
    options.packages = PackageOptions {
        dirs: vec![root.join("packages")],
        cache: None,
        online: false,
    };
    options.now = Some(0);
    let env = Environment::new(&options).unwrap();

    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let next = AtomicUsize::new(0);
    // What each worker is running, and since when.
    let running: Mutex<Vec<Option<(String, Instant)>>> = Mutex::new(vec![None; workers]);
    let crashes = Mutex::new(Vec::new());
    // How often each error message came up, to spot a broken setup.
    let messages = Mutex::new(std::collections::HashMap::<String, usize>::new());
    let failed = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let started = Instant::now();

    std::thread::scope(|scope| {
        for worker in 0..workers {
            let (env, tests, next, running, crashes) = (&env, &tests, &next, &running, &crashes);
            let (failed, done, root, messages) = (&failed, &done, &root, &messages);
            scope.spawn(move || {
                while let Some(test) = tests.get(next.fetch_add(1, Ordering::Relaxed)) {
                    running.lock().unwrap()[worker] = Some((test.name.clone(), Instant::now()));
                    // Next to the test's file, so its relative paths work.
                    let file = test.dir.join(format!(".typeset-{}.typ", test.name));
                    fs::write(&file, &test.source).unwrap();
                    let path = file.strip_prefix(root).unwrap().to_owned();
                    // A thread named after the test, with the stack `typeset
                    // build` gives its threads: a stack overflow names it.
                    let compiled = std::thread::scope(|inner| {
                        std::thread::Builder::new()
                            .name(test.name.clone())
                            .stack_size(8 * 1024 * 1024)
                            .spawn_scoped(inner, || env.compile_page(&path))
                            .unwrap()
                            .join()
                            .unwrap()
                    });
                    let _ = fs::remove_file(&file);
                    if let Err(errors) = &compiled.output {
                        failed.fetch_add(1, Ordering::Relaxed);
                        for error in errors {
                            *messages
                                .lock()
                                .unwrap()
                                .entry(error.message.clone())
                                .or_default() += 1;
                            if error.message.starts_with("typeset crashed") {
                                crashes
                                    .lock()
                                    .unwrap()
                                    .push(format!("{}: {}", test.name, error.message));
                            }
                        }
                    }
                    running.lock().unwrap()[worker] = None;
                    let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if finished % 64 == 0 {
                        // Keep memory in check over thousands of documents.
                        comemo::evict(4);
                    }
                }
            });
        }

        // Watch for tests that hang.
        while done.load(Ordering::Relaxed) < tests.len() {
            std::thread::sleep(Duration::from_millis(500));
            for (name, since) in running.lock().unwrap().iter().flatten() {
                if since.elapsed() > TIMEOUT {
                    // The hanging thread cannot be stopped, and the scope
                    // would wait for it: end the whole process.
                    eprintln!("test `{name}` has run for over {TIMEOUT:?}");
                    std::process::exit(1);
                }
            }
        }
    });

    let crashes = crashes.into_inner().unwrap();
    println!(
        "{} tests in {:.0?}: {} compiled, {} with errors, {} crashed",
        tests.len(),
        started.elapsed(),
        tests.len() - failed.load(Ordering::Relaxed),
        failed.load(Ordering::Relaxed),
        crashes.len()
    );
    let mut messages: Vec<_> = messages.into_inner().unwrap().into_iter().collect();
    messages.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    println!("most common errors:");
    for (message, count) in messages.iter().take(15) {
        println!("{count:6}  {message}");
    }
    assert!(crashes.is_empty(), "crashes:\n{}", crashes.join("\n"));
}

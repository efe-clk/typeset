//! Build hooks (`[hooks]`, phase 13) end to end: what `typeset build` does
//! with them, as a user sees it.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

fn typeset(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env("SOURCE_DATE_EPOCH", "1796083200") // 2026-12-01
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A site with one page, `[hooks]` set to `hooks`, and the given scripts
/// (executable), relative to the site.
fn site(hooks: &str, scripts: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"Kancalar\"\nbase_url = \"https://example.com/\"\n\
             [build]\nnot_found = false\n\n[hooks]\n{hooks}\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Merhaba.").unwrap();
    for (path, text) in scripts {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

/// A hook that notes its name in `log.txt` and writes `<name>.txt` into
/// the site's output.
fn logging(name: &str) -> (String, String) {
    (
        format!("hooks/{name}.sh"),
        format!(
            "#!/bin/sh\nset -e\necho {name} >> log.txt\necho {name} > \"$TYPESET_OUT/{name}.txt\"\n"
        ),
    )
}

fn log(dir: &Path) -> String {
    fs::read_to_string(dir.join("log.txt")).unwrap_or_default()
}

#[test]
fn hooks_run_in_order_and_add_their_files() {
    let [a, b, c] = ["pre1", "pre2", "post1"].map(logging);
    let check = (
        "hooks/env.sh".to_owned(),
        "#!/bin/sh\nset -e\n\
         echo \"$TYPESET_ENV $TYPESET_DEV $TYPESET_BASE_URL [$TYPESET_CHANGED]\" > \"$TYPESET_OUT/env.txt\"\n\
         test \"$TYPESET_ROOT\" = \"$(pwd)\"\n\
         test -f \"$TYPESET_DIST/index.html\"\n\
         test -f \"$TYPESET_DIST/pre1.txt\"\n"
            .to_owned(),
    );
    let scripts = [a, b, c, check];
    let scripts: Vec<(&str, &str)> = scripts
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let dir = site(
        "pre_build = [\"hooks/pre1.sh\", [\"hooks/pre2.sh\", \"--unused\"]]\n\
         post_build = [\"hooks/post1.sh\", \"hooks/env.sh\"]",
        &scripts,
    );
    let output = typeset(dir.path(), &["build"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(log(dir.path()), "pre1\npre2\npost1\n");
    for name in ["pre1", "pre2", "post1"] {
        assert_eq!(
            fs::read_to_string(dir.path().join(format!("dist/{name}.txt"))).unwrap(),
            format!("{name}\n")
        );
    }
    assert_eq!(
        fs::read_to_string(dir.path().join("dist/env.txt")).unwrap(),
        "production 0 https://example.com/ []\n"
    );
}

#[test]
fn a_failing_hook_stops_the_build() {
    let dir = site(
        "pre_build = [\"hooks/bad.sh\", \"hooks/never.sh\"]",
        &[
            (
                "hooks/bad.sh",
                "#!/bin/sh\necho 'starting' >&2\necho 'the data is missing' >&2\nexit 3\n",
            ),
            ("hooks/never.sh", "#!/bin/sh\necho never >> log.txt\n"),
        ],
    );
    let output = typeset(dir.path(), &["build"]);
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(
        text.contains("error: pre_build: hook `hooks/bad.sh` failed with exit code 3"),
        "{text}"
    );
    assert!(text.contains("starting\nthe data is missing"), "{text}");
    assert_eq!(log(dir.path()), "", "the next hook ran");
    assert!(!dir.path().join("dist").exists(), "files were written");

    let output = typeset(dir.path(), &["build", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["status"], "failed");
    assert!(
        json["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("failed with exit code 3")
    );
}

#[test]
fn a_hook_that_runs_too_long_is_stopped() {
    let dir = site(
        "post_build = [\"hooks/slow.sh\"]\ntimeout = 1",
        &[("hooks/slow.sh", "#!/bin/sh\nsleep 30\n")],
    );
    let started = Instant::now();
    let output = typeset(dir.path(), &["build"]);
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(
            "hook `hooks/slow.sh` did not finish in 1 s (`[hooks] timeout`) and was stopped"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_hook_cannot_replace_the_sites_files() {
    let dir = site(
        "post_build = [\"hooks/replace.sh\"]",
        &[(
            "hooks/replace.sh",
            "#!/bin/sh\necho '<p>mine</p>' > \"$TYPESET_OUT/index.html\"\n",
        )],
    );
    let output = typeset(dir.path(), &["build"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(
            "post_build: hook `hooks/replace.sh` wrote `index.html`, which is already part of the site"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn no_hooks_and_profiles_turn_hooks_off() {
    let (path, text) = logging("post1");
    let dir = site(
        "post_build = [\"hooks/post1.sh\"]\n\n[env.staging.hooks]\npost_build = []",
        &[(&path, &text)],
    );
    let output = typeset(dir.path(), &["build", "--no-hooks"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = typeset(dir.path(), &["build", "--env", "staging"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(log(dir.path()), "");
    assert!(!dir.path().join("dist/post1.txt").exists());

    let output = typeset(dir.path(), &["build"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(log(dir.path()), "post1\n");
}

#[test]
fn hooks_that_cannot_run_say_why() {
    let dir = site("pre_build = [\"hooks/missing.sh\"]", &[]);
    let text = stderr(&typeset(dir.path(), &["build"]));
    assert!(
        text.contains("hook `hooks/missing.sh` cannot run: `hooks/missing.sh` does not exist"),
        "{text}"
    );

    let dir = site("pre_build = [\"hooks/plain.sh\"]", &[]);
    fs::create_dir_all(dir.path().join("hooks")).unwrap();
    fs::write(dir.path().join("hooks/plain.sh"), "#!/bin/sh\n").unwrap();
    let text = stderr(&typeset(dir.path(), &["build"]));
    assert!(
        text.contains("`hooks/plain.sh` is not executable (`chmod +x hooks/plain.sh`)"),
        "{text}"
    );

    let dir = site("pre_build = [[]]", &[]);
    let output = typeset(dir.path(), &["build"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
}

/// A JavaScript runtime in `PATH`, if there is one.
fn runtime() -> Option<&'static str> {
    ["node", "bun", "deno"].into_iter().find(|name| {
        Command::new(name)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    })
}

#[test]
fn typescript_hooks_are_compiled_and_run() {
    let Some(runtime) = runtime() else {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "skipped: no Node.js, Bun or Deno in PATH"
        );
        return;
    };
    let dir = site(
        &format!("post_build = [\"hooks/stats.ts\"]\nruntime = \"{runtime}\""),
        &[],
    );
    fs::create_dir_all(dir.path().join("hooks")).unwrap();
    fs::write(
        dir.path().join("hooks/stats.ts"),
        "import { distFiles, readDist, write, env } from \"typeset/hooks\";\n\
         import { words } from \"./words.ts\";\n\
         enum Kind { Page = \"page\" }\n\
         const pages = distFiles().filter((file) => file.endsWith(\".html\"));\n\
         write(\"stats.json\", { kind: Kind.Page, pages, words: words(readDist(\"index.html\")), env });\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("hooks/words.ts"),
        "export const words = (html: string): number =>\n  \
         html.replace(/<[^>]*>/g, \" \").split(/\\s+/).filter(Boolean).length;\n",
    )
    .unwrap();
    let output = typeset(dir.path(), &["build"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let stats: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join("dist/stats.json")).unwrap())
            .unwrap();
    assert_eq!(stats["kind"], "page");
    assert_eq!(stats["pages"], serde_json::json!(["index.html"]));
    assert_eq!(stats["env"], "production");
    assert!(stats["words"].as_u64().unwrap() > 0);

    // A type error is a build error, at its place.
    fs::write(
        dir.path().join("hooks/words.ts"),
        "export const words = (html: string): number => html;\n",
    )
    .unwrap();
    let output = typeset(dir.path(), &["build"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output)
            .contains("hooks/words.ts:1:48: Type 'string' is not assignable to type 'number'."),
        "{}",
        stderr(&output)
    );
}

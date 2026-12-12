//! Frozen 1.0 CLI surface (17.3): `--help` of `typeset` and every subcommand
//! is snapshotted so flag renames, removals or new options show up in review.

use std::process::Command;

const COMMANDS: &[&[&str]] = &[
    &[],
    &["create"],
    &["dev"],
    &["build"],
    &["check"],
    &["preview"],
    &["new"],
    &["new", "page"],
    &["new", "collection"],
    &["theme"],
    &["theme", "add"],
    &["theme", "list"],
    &["theme", "remove"],
    &["theme", "upgrade"],
    &["theme", "eject"],
    &["theme", "new"],
    &["theme", "check"],
    &["theme", "info"],
    &["add"],
    &["remove"],
    &["install"],
    &["vendor"],
    &["info"],
    &["doctor"],
    &["clean"],
    &["util"],
    &["util", "render"],
    &["util", "highlight-css"],
];

#[test]
fn frozen_cli_help() {
    let mut all = String::new();
    for cmd in COMMANDS {
        let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
            .args(*cmd)
            .arg("--help")
            .env("NO_COLOR", "1")
            .env("COLUMNS", "100")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "`typeset {} --help` failed: {}",
            cmd.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
        let label = if cmd.is_empty() {
            "typeset --help".to_owned()
        } else {
            format!("typeset {} --help", cmd.join(" "))
        };
        all.push_str(&format!("=== {label} ===\n"));
        all.push_str(&String::from_utf8(out.stdout).unwrap());
        all.push('\n');
    }
    insta::assert_snapshot!("cli_help", all);
}

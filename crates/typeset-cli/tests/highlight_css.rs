//! `typeset util highlight-css` end to end.

use std::process::{Command, Output};

fn typeset(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}

#[test]
fn prints_light_and_dark_css() {
    let out = typeset(&["util", "highlight-css"]);
    assert_eq!(out.status.code(), Some(0));
    let css = String::from_utf8(out.stdout).unwrap();
    assert!(css.contains(".hl-code"), "{css}");
    assert!(css.contains("@media (prefers-color-scheme: dark)"), "{css}");
}

#[test]
fn light_only() {
    let out = typeset(&["util", "highlight-css", "--light-only"]);
    let css = String::from_utf8(out.stdout).unwrap();
    assert!(!css.contains("@media"), "{css}");
}

#[test]
fn lists_themes() {
    let out = typeset(&["util", "highlight-css", "--list"]);
    let list = String::from_utf8(out.stdout).unwrap();
    assert!(list.lines().any(|name| name == "OneHalfDark"), "{list}");
}

#[test]
fn unknown_theme_exits_with_2() {
    let out = typeset(&["util", "highlight-css", "--light", "Nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("unknown theme")
    );
}

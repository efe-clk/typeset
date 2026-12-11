//! `typeset info` end to end.

use std::process::Command;

fn info(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .arg("info")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn shows_versions_target_and_caches() {
    let text = info(&[]);
    assert!(
        text.contains(&format!("typeset     {}", env!("CARGO_PKG_VERSION"))),
        "{text}"
    );
    for name in ["Typst", "TypeScript", "rolldown", "target", "cache folders"] {
        assert!(text.contains(name), "{text}");
    }

    let json: serde_json::Value = serde_json::from_str(&info(&["--format", "json"])).unwrap();
    assert_eq!(json["typeset"], env!("CARGO_PKG_VERSION"));
    assert_eq!(json["typst"], typeset_typst::TYPST_VERSION);
    assert_eq!(json["typescript"], typeset_assets::typescript::VERSION);
    assert_eq!(json["rolldown"], typeset_assets::ROLLDOWN_VERSION);
    assert!(json["target"].as_str().unwrap().contains("linux"), "{json}");
    assert_eq!(json["cache"]["site"], ".typeset/cache");
}

# rolldown_common 1.3.2, patched for typeset

The crate from crates.io (MIT, https://github.com/rolldown/rolldown), with two
changes:

1. `Cargo.toml`: `serde_json` without the `arbitrary_precision` feature.
   Cargo turns a feature on for the whole program, and with it serde_json
   hands numbers to every other reader as `{"$serde_json::private::Number": "…"}`:
   typeset's templates and Typst's `json()` broke.
2. `src/ecmascript/json_to_program.rs`: `n.as_str()` (only there with that
   feature) became `n.to_string()`. Numbers in imported JSON files are then
   read as f64, as JavaScript's `JSON.parse` reads them.

To upgrade rolldown: copy the new `rolldown_common` here (without
`Cargo.toml.orig`, `.cargo_vcs_info.json` and `Cargo.lock`), apply both
changes again, check `cargo tree -e features -i serde_json` shows no
`arbitrary_precision`, and keep this file.

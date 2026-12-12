//! Checks the props pages give their islands against the type the islands'
//! scripts want (`counter.tsx`: `mount(Counter)`, whose props are
//! `{ start: number }`).
//!
//! The props are known only once the pages are compiled, after the scripts:
//! TypeScript runs a second time, without writing anything, over one small
//! file for each island. The result is kept until the props or the scripts
//! change.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::scripts::{self, Script, diagnostics_by};
use crate::{Assets, TypeCheck, components};

/// The props of an island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IslandProps {
    /// The logical path of its script: `islands/counter.tsx`.
    pub script: String,
    pub props: Map<String, Value>,
}

/// A mistake in the props of an island.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropsError {
    /// The index of the island in the list given.
    pub island: usize,
    /// What is wrong, without the name of the island.
    pub message: String,
}

/// What checking the props needs of the compiled scripts.
#[derive(Debug, Clone)]
pub(crate) struct Project {
    pub work: PathBuf,
    pub cache: Option<PathBuf>,
    pub online: bool,
    /// Of everything the scripts were compiled from.
    pub key: blake3::Hash,
    /// Logical path, shown path, text.
    pub scripts: Vec<(String, String, Vec<u8>)>,
    /// The generated files `tsc` reads (`tsconfig.json`, `env.d.ts`).
    pub files: Vec<(&'static str, String)>,
}

/// The folder of the generated files, in the working folder.
const DIR: &str = "props";
/// The name of the props' type in the file made of a component's script.
const TYPE: &str = "TypesetProps";

impl Assets {
    /// Checks the props of `islands`, unless types are not checked. An error
    /// is why they could not be checked at all.
    pub fn check_props(&self, islands: &[IslandProps]) -> Result<Vec<PropsError>, String> {
        match &self.project {
            Some(project) if !islands.is_empty() => project.check(islands),
            _ => Ok(Vec::new()),
        }
    }
}

impl Project {
    fn check(&self, islands: &[IslandProps]) -> Result<Vec<PropsError>, String> {
        let mut files: Vec<(String, String)> = Vec::new();
        for (index, island) in islands.iter().enumerate() {
            let Some((logical, _, text)) = self
                .scripts
                .iter()
                .find(|(logical, ..)| *logical == island.script)
            else {
                continue;
            };
            let check = if components::is_component(logical) {
                let Some(code) = component_types(&String::from_utf8_lossy(text)) else {
                    continue;
                };
                let generated = format!("src/{logical}.props.ts");
                if !files.iter().any(|(path, _)| *path == generated) {
                    files.push((generated, code));
                }
                format!(
                    "import type {{ {TYPE} as Props }} from {};\n",
                    Value::from(format!("../src/{logical}.props.ts"))
                )
            } else {
                // What the island's function takes as its second argument.
                format!(
                    "import type init from {};\n\
                     type Props = typeof init extends (el: any, props: infer P, ...rest: any) => any \
                     ? P : never;\n",
                    Value::from(format!("../src/{logical}"))
                )
            };
            // A prop a line, to tell from the line which one is wrong.
            let mut check = check + "export const props: Props = {\n";
            for (name, value) in &island.props {
                check += &format!("{}: {value},\n", property(name));
            }
            files.push((format!("{DIR}/{index}.ts"), check + "};\n"));
        }
        if files.is_empty() {
            return Ok(Vec::new());
        }

        let mut hasher = blake3::Hasher::new();
        hasher.update(self.key.as_bytes());
        hasher.update(json!(files).to_string().as_bytes());
        let key = hasher.finalize().to_hex().to_string();
        let cached = self.cache.as_ref().map(|dir| dir.join("props.json"));
        let kept = cached
            .as_ref()
            .and_then(|path| serde_json::from_slice::<Value>(&fs::read(path).ok()?).ok())
            .filter(|kept| kept["key"] == *key)
            .and_then(|kept| errors_from(&kept["errors"]));
        if let Some(errors) = kept {
            return Ok(errors);
        }
        let errors = self.run(&files, islands)?;
        if let Some(path) = cached {
            let errors: Vec<Value> = errors
                .iter()
                .map(|error| json!([error.island, error.message]))
                .collect();
            // Failing to write only means checking again next time.
            let _ = fs::write(path, json!({ "key": key, "errors": errors }).to_string());
        }
        Ok(errors)
    }

    fn run(
        &self,
        files: &[(String, String)],
        islands: &[IslandProps],
    ) -> Result<Vec<PropsError>, String> {
        let tsc = crate::typescript::tsc(self.online)?;
        let fail = |err: std::io::Error| {
            format!(
                "cannot prepare `{}` for TypeScript: {err}",
                self.work.display()
            )
        };
        let scripts: Vec<Script<'_>> = self
            .scripts
            .iter()
            .map(|(logical, shown, data)| Script {
                logical,
                shown,
                data,
            })
            .collect();
        // The scripts may have come from the cache: the folder may be empty.
        scripts::stage(&self.work, &scripts, &self.files).map_err(fail)?;
        match fs::remove_dir_all(self.work.join(DIR)) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(fail(err)),
            _ => {}
        }
        fs::create_dir_all(self.work.join(DIR)).map_err(fail)?;
        for (path, text) in files {
            fs::write(self.work.join(path), text).map_err(fail)?;
        }
        let config = json!({
            "extends": "./tsconfig.json",
            "compilerOptions": { "noEmit": true, "rootDir": "." },
            "include": [DIR, "env.d.ts", "src/**/*.d.ts"],
        });
        let name = "tsconfig.props.json";
        fs::write(self.work.join(name), config.to_string()).map_err(fail)?;
        let output = Command::new(&tsc)
            .args(["-p", name, "--pretty", "false"])
            .current_dir(&self.work)
            .output()
            .map_err(|err| format!("cannot run `{}`: {err}", tsc.display()))?;

        let mut errors = Vec::new();
        let text = String::from_utf8_lossy(&output.stdout);
        let found = diagnostics_by(&text, &str::to_owned);
        if found.is_empty() && !output.status.success() {
            return Err(format!(
                "TypeScript failed ({}): {}",
                output.status,
                text.trim()
            ));
        }
        for error in found {
            // Mistakes in the scripts themselves are already reported.
            let Some(island) = error
                .file
                .strip_prefix("props/")
                .and_then(|name| name.strip_suffix(".ts")?.parse::<usize>().ok())
            else {
                continue;
            };
            // The line of the object's `{` is the first one after the type's.
            let first = files
                .iter()
                .find(|(path, _)| *path == error.file)
                .and_then(|(_, text)| text.lines().position(|line| line.ends_with("Props = {")))
                .unwrap_or(0);
            let prop = error
                .position
                .and_then(|(line, _)| (line as usize).checked_sub(first + 2))
                .and_then(|at| islands[island].props.keys().nth(at));
            errors.push(PropsError {
                island,
                message: match prop {
                    Some(prop) => format!("prop `{prop}`: {}", error.message),
                    None => error.message,
                },
            });
        }
        Ok(errors)
    }
}

fn errors_from(value: &Value) -> Option<Vec<PropsError>> {
    value
        .as_array()?
        .iter()
        .map(|error| {
            Some(PropsError {
                island: usize::try_from(error[0].as_u64()?).ok()?,
                message: error[1].as_str()?.to_owned(),
            })
        })
        .collect()
}

/// A property's name in an object literal. `"__proto__": …` would set the
/// object's prototype.
fn property(name: &str) -> String {
    let quoted = Value::from(name).to_string();
    if name == "__proto__" {
        format!("[{quoted}]")
    } else {
        quoted
    }
}

/// The TypeScript of a `.vue` or `.svelte` component with the type of its
/// props added, if it says one: `defineProps<…>()`, or the type after the
/// pattern in `let { … }: … = $props()`.
fn component_types(source: &str) -> Option<String> {
    let mut code = String::new();
    let mut typed = false;
    let mut rest = source;
    while let Some(start) = rest.find("<script") {
        let tag = &rest[start..];
        let end = tag.find('>')?;
        let close = tag.find("</script>")?;
        let lang = &tag[..end];
        typed |= lang.contains("lang=\"ts\"") || lang.contains("lang='ts'");
        code += tag.get(end + 1..close)?;
        code.push('\n');
        rest = &tag[close..];
    }
    if !typed {
        return None;
    }
    let props = vue_props(&code).or_else(|| svelte_props(&code))?.to_owned();
    Some(format!("{code}\nexport type {TYPE} = {props};\n"))
}

/// `defineProps<T>()` → `T`.
fn vue_props(code: &str) -> Option<&str> {
    const CALL: &str = "defineProps<";
    let rest = &code[code.find(CALL)? + CALL.len()..];
    let mut depth = 1;
    let mut last = ' ';
    for (at, c) in rest.char_indices() {
        match c {
            '<' => depth += 1,
            '>' if last != '=' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(rest[..at].trim());
        }
        last = c;
    }
    None
}

/// `let { a, b = 1 }: T = $props()` → `T`.
fn svelte_props(code: &str) -> Option<&str> {
    let end = code.find("$props()")?;
    let before = code[..end].trim_end().strip_suffix('=')?;
    let start = ["let ", "const "]
        .iter()
        .filter_map(|keyword| before.rfind(keyword).map(|at| at + keyword.len()))
        .max()?;
    let mut depth = 0;
    for (at, c) in before[start..].char_indices() {
        match c {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            ':' if depth == 0 => return Some(before[start + at + 1..].trim()),
            _ => {}
        }
    }
    None
}

/// Keeps what [`Assets::check_props`] needs, if types are checked.
pub(crate) fn project(check: TypeCheck, project: impl FnOnce() -> Project) -> Option<Arc<Project>> {
    (check != TypeCheck::Off).then(|| Arc::new(project()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_types_of_components() {
        for (source, expected) in [
            (
                "<script setup lang=\"ts\">\nconst p = withDefaults(defineProps<{ f: (a: Map<string, number>) => void }>(), {});\n</script>",
                Some("{ f: (a: Map<string, number>) => void }"),
            ),
            (
                "<script lang=\"ts\" module>\ntype P = { a: 1 };\n</script>\n\
                 <script lang=\"ts\">\nlet { a, b = { c: 1 }, ...rest }: P & { b?: {} } = $props();\n</script>",
                Some("P & { b?: {} }"),
            ),
            (
                "<script lang='ts'>\nconst all: P = $props();\n</script>",
                Some("P"),
            ),
            (
                "<script lang=\"ts\">\nlet { a } = $props();\n</script>",
                None,
            ),
            ("<script>\nlet { a } = $props();\n</script>", None),
            (
                "<script setup lang=\"ts\">\ndefineProps({ a: Number });\n</script>",
                None,
            ),
            ("<p>a</p>", None),
        ] {
            let types = component_types(source);
            let found = types.as_deref().and_then(|code| {
                code.rsplit_once("export type TypesetProps = ")?
                    .1
                    .strip_suffix(";\n")
            });
            assert_eq!(found, expected, "{source}");
        }
    }
}

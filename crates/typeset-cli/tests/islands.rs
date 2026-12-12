//! Islands in a real browser: each strategy loads when it should, under the
//! `Content-Security-Policy` of `deploy/Caddyfile`.

#[path = "common/browser.rs"]
mod browser;

use std::fs;
use std::path::Path;
use std::process::Command;

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

const PAGE: &str = r#"#import "@typeset/web:0.1.0": island, script
#let part(id, ..args) = island("islands/mark.ts", id: id, props: (word: id), ..args)[old #id]

#script("drive.ts")

#part("load")
#part("idle", load: "idle", timeout: 100)
#part("wide", load: "media((min-width: 10px))")
#part("print", load: "media(print)")
#part("manual", load: "manual")
#part("broken", props: (fail: true))
#island("islands/press.ts", id: "press", load: "interaction")[#raw-button]
#island("islands/outer.ts", id: "outer")[#island("islands/inner.ts", id: "inner")[in]]
#block(height: 5000pt)[]
#raw-space
#island("islands/far.ts", id: "far", load: "visible")[far]
"#;

/// Uses the page as a reader would and tells the test what happened.
const DRIVE: &str = r##"import { hydrate } from "typeset";
const log: Record<string, unknown> = {};
const violations: string[] = [];
document.addEventListener("securitypolicyviolation", (event) => violations.push(event.blockedURI));
const get = (id: string) => document.getElementById(id)!;
const ready = (id: string) => get(id).hasAttribute("data-island-ready");
const until = async (test: () => boolean) => {
  for (let i = 0; i < 100 && !test(); i++)
    await new Promise((done) => setTimeout(done, 20));
  return test();
};
const loaded = (name: string) =>
  performance.getEntriesByType("resource").some((entry) => entry.name.includes(name));

for (const id of ["load", "idle", "wide", "outer", "inner"]) log[id] = await until(() => ready(id));
log.text = get("load").textContent;
log.order = document.documentElement.dataset.order;
log.broken = await until(() => get("broken").hasAttribute("data-island-error"));
log.print = ready("print");
log.manualBefore = ready("manual");
hydrate(get("manual"));
log.manual = await until(() => ready("manual"));

log.pressBefore = loaded("/press.");
const button = get("press").querySelector("button")!;
button.click();
button.click();
log.press = await until(() => ready("press"));
await until(() => get("press").dataset.clicks !== undefined);
log.clicks = get("press").dataset.clicks;
button.click();
log.clicksAfter = get("press").dataset.clicks;

log.farBefore = loaded("/far.") || ready("far");
get("far").scrollIntoView();
log.far = await until(() => ready("far"));
log.violations = violations;
await fetch("/log", { method: "POST", body: JSON.stringify(log) });
"##;

#[test]
fn each_strategy_loads_when_it_should() {
    let Some(browser) = browser::find() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "site.toml",
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
         default_lang = \"en\"\n",
    );
    let page = PAGE
        .replace("island, script", "island, script, raw-html")
        .replace("raw-button", "raw-html(\"<button>press</button>\")")
        .replace("raw-space", "raw-html(\"<div class='space'></div>\")");
    write(root, "content/index.typ", &page);
    write(root, "static/space.css", ".space { height: 5000px }");
    write(
        root,
        "templates/page.html",
        "{% extends \"@typeset/page.html\" %}{% block head %}\
         <link rel=\"stylesheet\" href=\"/space.css\">{% endblock %}",
    );
    write(root, "assets/drive.ts", DRIVE);
    write(
        root,
        "assets/islands/mark.ts",
        "import type { Island } from \"typeset\";\n\
         const init: Island<{ word?: string; fail?: boolean }> = (el, props, ctx) => {\n\
           if (props.fail) throw new Error(\"on purpose\");\n\
           el.textContent = [props.word, ctx.lang, ctx.baseUrl, ctx.id, ctx.initialHtml.trim()].join(\"|\");\n\
         };\nexport default init;\n",
    );
    write(
        root,
        "assets/islands/press.ts",
        "import type { Island } from \"typeset\";\n\
         const init: Island = async (el, _, { signal }) => {\n\
           await new Promise((done) => setTimeout(done, 100));\n\
           let clicks = 0;\n\
           el.querySelector(\"button\")!.addEventListener(\"click\", () => {\n\
             el.dataset.clicks = String(++clicks);\n\
           }, { signal });\n\
         };\nexport default init;\n",
    );
    let order = |name: &str, wait: u32| {
        format!(
            "import type {{ Island }} from \"typeset\";\n\
             const init: Island = async () => {{\n\
               await new Promise((done) => setTimeout(done, {wait}));\n\
               document.documentElement.dataset.order =\n\
                 (document.documentElement.dataset.order ?? \"\") + \"{name} \";\n\
             }};\nexport default init;\n"
        )
    };
    write(root, "assets/islands/outer.ts", &order("outer", 50));
    write(root, "assets/islands/inner.ts", &order("inner", 0));
    write(
        root,
        "assets/islands/far.ts",
        "export default (el: HTMLElement) => { el.textContent = \"near\"; };\n",
    );

    let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(["build", "--strict"])
        .current_dir(root)
        .env_remove("TYPESET_ENV")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = browser::log(&browser, root.join("dist"), "/");
    let log: serde_json::Value = serde_json::from_str(&log).unwrap();
    assert_eq!(
        log,
        serde_json::json!({
            "load": true,
            "idle": true,
            "wide": true,
            "outer": true,
            "inner": true,
            "text": "load|en|/|load|<p>old load</p>",
            "order": "outer inner ",
            "broken": true,
            "print": false,
            "manualBefore": false,
            "manual": true,
            "pressBefore": false,
            "press": true,
            "clicks": "1",
            "clicksAfter": "2",
            "farBefore": false,
            "far": true,
            "violations": [],
        }),
        "{log:#}"
    );
}

/// Every framework, from npm, with its helper (`typeset/islands/…`): each
/// counts a click, and takes its component down when the island goes.
#[test]
fn every_framework_makes_an_island() {
    let Some(browser) = browser::find() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "site.toml",
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
         default_lang = \"en\"\n",
    );
    write(
        root,
        "package.json",
        r#"{ "private": true,
  "dependencies": { "preact": "11.3.0", "react": "19.3.1", "react-dom": "19.3.1",
    "solid-js": "2.0.5", "@solidjs/web": "2.0.5", "vue": "3.5.47", "svelte": "5.60.2" },
  "devDependencies": { "@types/react": "19.3.3", "@types/react-dom": "19.3.0",
    "@solidjs/compiler": "2.0.4" } }"#,
    );
    write(
        root,
        "assets/islands/preact.tsx",
        "/** @jsxImportSource preact */\n\
         import { useState } from \"preact/hooks\";\n\
         import { mount } from \"typeset/islands/preact\";\n\
         export interface Props { start: number }\n\
         function Counter({ start }: Props) {\n\
           const [n, set] = useState(start);\n\
           return <button onClick={() => set(n + 1)}>{n}</button>;\n\
         }\n\
         export default mount(Counter);\n",
    );
    write(
        root,
        "assets/islands/react.tsx",
        "/** @jsxImportSource react */\n\
         import { useState } from \"react\";\n\
         import { mount } from \"typeset/islands/react\";\n\
         export interface Props { start: number }\n\
         function Counter({ start, was }: Props & { was: string }) {\n\
           const [n, set] = useState(start);\n\
           return <button title={was} onClick={() => set(n + 1)}>{n}</button>;\n\
         }\n\
         export default mount(Counter, (props: Props, ctx) => ({ ...props, was: ctx.initialHtml }));\n",
    );
    write(
        root,
        "assets/islands/element.ts",
        "import { define, mount } from \"typeset/islands/element\";\n\
         class Counter extends HTMLElement {\n\
           start = 0;\n\
           connectedCallback() {\n\
             const button = document.createElement(\"button\");\n\
             button.textContent = String(this.start);\n\
             button.addEventListener(\"click\", () => { button.textContent = String(++this.start); });\n\
             this.append(button);\n\
           }\n\
         }\n\
         customElements.define(\"my-counter\", Counter);\n\
         define(\"my-note\", (el, props) => { el.textContent = props.text; });\n\
         export default mount<{ start: number }>(\"my-counter\");\n",
    );
    write(
        root,
        "assets/islands/solid.tsx",
        "/** @jsxImportSource @solidjs/web */\n\
         import { createSignal } from \"solid-js\";\n\
         import { mount } from \"typeset/islands/solid\";\n\
         import { twice, type Twice } from \"../_lib.ts\";\n\
         export interface Props { start: number }\n\
         function Counter(props: Props) {\n\
           const [n, set] = createSignal(props.start as Twice);\n\
           return <button title={String(twice(2))} onClick={() => set(n() + 1)}>{n()}</button>;\n\
         }\n\
         export default mount(Counter);\n",
    );
    write(
        root,
        "assets/_lib.ts",
        "export type Twice = number;\nexport const twice = (n: number): Twice => n * 2;\n",
    );
    write(
        root,
        "assets/islands/vue.vue",
        "<script setup lang=\"ts\">\n\
         import { ref } from \"vue\";\n\
         import { twice } from \"../_lib.ts\";\n\
         import Label from \"./_label.vue\";\n\
         const props = defineProps<{ start: number }>();\n\
         const n = ref<number>(props.start);\n\
         const color = ref(`rgb(1, ${twice(1)}, 3)`);\n\
         </script>\n\
         <template><button @click=\"n++\"><Label :n=\"n\" /></button></template>\n\
         <style scoped>button { color: v-bind(color); }</style>\n",
    );
    write(
        root,
        "assets/islands/_label.vue",
        "<script>\nexport default { props: [\"n\"] };\n</script>\n\
         <template><b :class=\"$style.label\">{{ n }}</b></template>\n\
         <style module>.label { font-weight: 400; }</style>\n",
    );
    write(
        root,
        "assets/islands/svelte.svelte",
        "<script lang=\"ts\">\n\
         import { counter } from \"./counter.svelte.ts\";\n\
         import Label from \"./_Label.svelte\";\n\
         let { start }: { start: number } = $props();\n\
         // svelte-ignore state_referenced_locally\n\
         const count = counter(start);\n\
         </script>\n\
         <button onclick={count.up}><Label n={count.n} /></button>\n\
         <style>button { color: rgb(4, 5, 6); background: url(\"../dot.svg\"); }</style>\n",
    );
    write(
        root,
        "assets/islands/_Label.svelte",
        "<script>\nlet { n } = $props();\n</script>\n<b>{n}</b>\n",
    );
    write(
        root,
        "assets/islands/counter.svelte.ts",
        "export function counter(start: number) {\n\
           let n = $state(start);\n\
           return { get n() { return n; }, up: () => { n += 1; } };\n\
         }\n",
    );
    write(
        root,
        "assets/dot.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    );
    let names = ["preact", "react", "element", "solid", "vue", "svelte"];
    let files = [
        "preact.tsx",
        "react.tsx",
        "element.ts",
        "solid.tsx",
        "vue.vue",
        "svelte.svelte",
    ];
    let mut page = String::from(
        "#import \"@typeset/web:0.1.0\": island, raw-html, script\n#script(\"drive.ts\")\n\
         #raw-html(\"<my-note data-text='from data'></my-note>\")\n",
    );
    for (name, file) in names.iter().zip(files) {
        page += &format!("#island(\"islands/{file}\", id: \"{name}\", props: (start: 3))[old]\n");
    }
    write(root, "content/index.typ", &page);
    write(
        root,
        "assets/drive.ts",
        &r##"const log: Record<string, unknown> = {};
const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
document.addEventListener("securitypolicyviolation", (event) => { log.violation = event.blockedURI; });
for (const id of NAMES) {
  const el = document.getElementById(id)!;
  for (let i = 0; i < 100 && !el.hasAttribute("data-island-ready"); i++) await wait(20);
  const button = el.querySelector("button");
  const before = button?.textContent;
  button?.click();
  await wait(50);
  log[id] = [before, el.textContent].join(" ");
}
const style = (selector: string) => getComputedStyle(document.querySelector(selector)!);
log.vueColor = style("#vue button").color;
log.vueModule = style("#vue b").fontWeight;
log.svelteColor = style("#svelte button").color;
log.svelteImage = style("#svelte button").backgroundImage;
log.solidTitle = document.querySelector("#solid button")!.getAttribute("title");
log.note = document.querySelector("my-note")!.textContent;
log.was = document.querySelector("#react button")!.getAttribute("title")!.trim();
await fetch("/log", { method: "POST", body: JSON.stringify(log) });
export {};
"##
        .replace("NAMES", &serde_json::to_string(&names).unwrap()),
    );
    for args in [&["install"][..], &["build", "--strict"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
            .args(args)
            .current_dir(root)
            .env_remove("TYPESET_ENV")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let log = browser::log(&browser, root.join("dist"), "/");
    let log: serde_json::Value = serde_json::from_str(&log).unwrap();
    for name in names {
        assert_eq!(log[name], "3 4", "{name}: {log:#}");
    }
    assert_eq!(log["vueColor"], "rgb(1, 2, 3)");
    assert_eq!(log["vueModule"], "400");
    assert_eq!(log["svelteColor"], "rgb(4, 5, 6)");
    assert_eq!(log["solidTitle"], "4");
    let image = log["svelteImage"].as_str().unwrap();
    assert!(
        image.contains("/assets/dot.") && image.contains(".svg"),
        "{image}"
    );
    assert_eq!(log["note"], "from data");
    assert_eq!(log["was"], "<p>old</p>");

    // Each framework's props are checked, with the type its component says.
    let text = fs::read_to_string(root.join("content/index.typ")).unwrap();
    write(
        root,
        "content/index.typ",
        &text.replace("start: 3", "start: \"three\""),
    );
    let (ok, errors) = typeset(root, &["check"], None);
    assert!(!ok, "{errors}");
    for file in files {
        let expected =
            format!("island `islands/{file}`: prop `start`: Type 'string' is not assignable");
        assert!(errors.contains(&expected), "{expected}\n{errors}");
    }
    assert_eq!(log["violation"], serde_json::Value::Null);
}

/// Runs `typeset` in the site; whether it succeeded, and its messages.
fn typeset(root: &Path, args: &[&str], path: Option<&Path>) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_typeset"));
    command
        .args(args)
        .current_dir(root)
        .env_remove("TYPESET_ENV");
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let out = command.output().unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Solid 1 (the compiler is a Babel preset), what the compilers say about
/// mistakes, and what is missing to run them.
#[test]
fn components_name_their_mistakes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "site.toml",
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
         default_lang = \"en\"\n",
    );
    let page = |script: &str| {
        write(
            root,
            "content/index.typ",
            &format!(
                "#import \"@typeset/web:0.1.0\": island\n\
                 #island(\"islands/{script}\", id: \"solid\", props: (start: 3))[old]\n"
            ),
        );
    };
    let solid = "import { createSignal } from \"solid-js\";\n\
         import { mount } from \"typeset/islands/solid\";\n\
         function Counter(props: { start: number }) {\n\
           const [n, set] = createSignal(props.start);\n\
           return <button onClick={() => set(n() + 1)}>{n()}</button>;\n\
         }\n\
         export default mount(Counter);\n";
    let says = |expected: &[&str], path: Option<&Path>| {
        let (ok, text) = typeset(root, &["build"], path);
        assert!(!ok, "{text}");
        for part in expected {
            assert!(text.contains(part), "{part}\n---\n{text}");
        }
    };

    // Without the packages.
    page("a.svelte");
    write(root, "assets/islands/a.svelte", "<p>a</p>\n");
    says(&["assets/islands/a.svelte", "`typeset add svelte`"], None);
    write(
        root,
        "package.json",
        r#"{ "private": true,
  "dependencies": { "solid-js": "1.9.21", "vue": "3.5.47", "svelte": "5.60.2" } }"#,
    );
    let (ok, text) = typeset(root, &["install"], None);
    assert!(ok, "{text}");
    fs::remove_file(root.join("assets/islands/a.svelte")).unwrap();
    page("solid.tsx");
    write(root, "assets/islands/solid.tsx", solid);
    says(
        &[
            "assets/islands/solid.tsx",
            "`typeset add -D @babel/core@7 babel-preset-solid@1`",
        ],
        None,
    );

    let (ok, text) = typeset(
        root,
        &[
            "add",
            "-D",
            "@babel/core@7.29.19",
            "babel-preset-solid@1.9.19",
        ],
        None,
    );
    assert!(ok, "{text}");
    let (ok, text) = typeset(root, &["build", "--strict"], None);
    assert!(ok, "{text}");
    if let Some(browser) = browser::find() {
        write(
            root,
            "assets/drive.ts",
            "const el = document.getElementById(\"solid\")!;\n\
             while (!el.hasAttribute(\"data-island-ready\")) await new Promise((r) => setTimeout(r, 20));\n\
             el.querySelector(\"button\")!.click();\n\
             await fetch(\"/log\", { method: \"POST\", body: el.innerHTML });\n\
             export {};\n",
        );
        let text = fs::read_to_string(root.join("content/index.typ")).unwrap();
        write(
            root,
            "content/index.typ",
            &(text + "#import \"@typeset/web:0.1.0\": script\n#script(\"drive.ts\")\n"),
        );
        let (ok, text) = typeset(root, &["build"], None);
        assert!(ok, "{text}");
        let log = browser::log(&browser, root.join("dist"), "/");
        assert_eq!(log, "<button>4</button>");
        fs::remove_file(root.join("assets/drive.ts")).unwrap();
    }
    fs::remove_file(root.join("assets/islands/solid.tsx")).unwrap();

    // Mistakes, at their place.
    page("a.svelte");
    for (source, expected) in [
        ("<p>a</p>\n{#if}\n", "assets/islands/a.svelte:2:5"),
        (
            "<style>\np { background: url(\"no.png\"); }\n</style>\n<p>a</p>\n",
            "`url(no.png)`: no such file in the assets: `islands/no.png`",
        ),
        (
            "<style lang=\"scss\">\np { b { color: red; } }\n</style>\n<p>a</p>\n",
            "`typeset add -D sass`",
        ),
    ] {
        write(root, "assets/islands/a.svelte", source);
        says(&["assets/islands/a.svelte", expected], None);
    }
    write(root, "assets/islands/a.svelte", "<img src=\"/a.png\">\n");
    let (ok, text) = typeset(root, &["build"], None);
    assert!(ok && text.contains("should have an alt"), "{text}");
    says(
        &["needs a JavaScript runtime"],
        Some(&root.join("no-programs")),
    );
    fs::remove_file(root.join("assets/islands/a.svelte")).unwrap();

    page("a.vue");
    for (source, expected) in [
        (
            "<script setup lang=\"ts\">\nconst a = ;\n</script>\n<template><p/></template>\n",
            "assets/islands/a.vue:2:11",
        ),
        (
            "<script setup lang=\"ts\">\nconst p = defineProps<Foo>();\n</script>\n\
             <template><p/></template>\n",
            "assets/islands/a.vue:2:23",
        ),
        (
            "<template>\n<p :a=\"b c\"/>\n</template>\n",
            "assets/islands/a.vue:2:",
        ),
        ("<template src=\"./x.html\"/>\n", "is not supported"),
    ] {
        write(root, "assets/islands/a.vue", source);
        says(&["assets/islands/a.vue", expected], None);
    }
}

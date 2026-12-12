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

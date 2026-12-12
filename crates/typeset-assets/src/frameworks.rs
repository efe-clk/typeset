//! The frameworks islands can be written with (`typeset/islands/<name>`).
//!
//! Each helper is a small module of typeset's own whose `mount()` makes an
//! island's `init` of a component. The framework itself is the site's npm
//! package; a site that does not import a helper gets nothing of it.

use std::path::Path;

use serde_json::Value;

/// The start of the helpers' module names.
pub(crate) const PREFIX: &str = "typeset/islands/";

pub(crate) struct Framework {
    /// The end of the module's name: `preact`.
    pub name: &'static str,
    /// The npm package it needs; none for the browser's own elements.
    pub package: Option<&'static str>,
    /// The package with its types, if not the same.
    types_package: Option<&'static str>,
    pub code: &'static str,
    /// What its module exports, for `tsc`.
    types: &'static str,
    /// The same when the package is not there to name its types.
    untyped: &'static str,
}

const UNTYPED: &str = "  export function mount(component: any, props?: any): Island<any>;\n";

// `props` (the second argument of `mount`) makes the component's props from
// the island's; without it they are the same.
pub(crate) const FRAMEWORKS: &[Framework] = &[
    Framework {
        name: "preact",
        package: Some("preact"),
        types_package: None,
        code: r#"import { h, render } from "preact";
export const mount = (component, make) => (el, props, ctx) => {
  el.replaceChildren();
  render(h(component, make ? make(props, ctx) : props), el);
  return () => render(null, el);
};
"#,
        types: r#"  import type { ComponentType } from "preact";
  export function mount<P extends {}, I = P>(component: ComponentType<P>, props?: (props: I, ctx: IslandContext) => P): Island<I>;
"#,
        untyped: UNTYPED,
    },
    Framework {
        name: "react",
        package: Some("react-dom"),
        types_package: Some("@types/react"),
        // Drawn before the island is called ready.
        code: r#"import { createElement } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
export const mount = (component, make) => (el, props, ctx) => {
  el.replaceChildren();
  const root = createRoot(el);
  flushSync(() => root.render(createElement(component, make ? make(props, ctx) : props)));
  return () => root.unmount();
};
"#,
        types: r#"  import type { ComponentType } from "react";
  export function mount<P extends {}, I = P>(component: ComponentType<P>, props?: (props: I, ctx: IslandContext) => P): Island<I>;
"#,
        untyped: UNTYPED,
    },
    Framework {
        name: "solid",
        package: Some("solid-js"),
        types_package: None,
        code: r#"import { createComponent, render } from "solid-js/web";
export const mount = (component, make) => (el, props, ctx) => {
  el.replaceChildren();
  return render(() => createComponent(component, make ? make(props, ctx) : props), el);
};
"#,
        types: r#"  import type { Component } from "solid-js";
  export function mount<P extends Record<string, any>, I = P>(component: Component<P>, props?: (props: I, ctx: IslandContext) => P): Island<I>;
"#,
        untyped: UNTYPED,
    },
    // Solid 2, whose part for the browser is a package of its own.
    Framework {
        name: "solid",
        package: Some("@solidjs/web"),
        types_package: None,
        code: r#"import { createComponent, render } from "@solidjs/web";
export const mount = (component, make) => (el, props, ctx) => {
  el.replaceChildren();
  return render(() => createComponent(component, make ? make(props, ctx) : props), el);
};
"#,
        types: r#"  import type { Component } from "solid-js";
  export function mount<P extends Record<string, any>, I = P>(component: Component<P>, props?: (props: I, ctx: IslandContext) => P): Island<I>;
"#,
        untyped: UNTYPED,
    },
    Framework {
        name: "vue",
        package: Some("vue"),
        types_package: None,
        code: r#"import { createApp } from "vue";
export const mount = (component, make) => (el, props, ctx) => {
  const app = createApp(component, make ? make(props, ctx) : props);
  app.mount(el);
  return () => app.unmount();
};
"#,
        types: r#"  import type { Component } from "vue";
  export function mount<P = any, I = P>(component: Component<P>, props?: (props: I, ctx: IslandContext) => P): Island<I>;
"#,
        untyped: UNTYPED,
    },
    Framework {
        name: "svelte",
        package: Some("svelte"),
        types_package: None,
        code: r#"import { flushSync, mount as attach, unmount } from "svelte";
export const mount = (component, make) => (el, props, ctx) => {
  el.replaceChildren();
  const app = attach(component, { target: el, props: make ? make(props, ctx) : props });
  flushSync();
  return () => unmount(app);
};
"#,
        types: r#"  import type { Component } from "svelte";
  export function mount<P extends Record<string, any>, I = P>(component: Component<P>, props?: (props: I, ctx: IslandContext) => P): Island<I>;
"#,
        untyped: UNTYPED,
    },
    Framework {
        name: "element",
        package: None,
        types_package: None,
        code: r#"export const mount = (tag, make) => async (el, props, ctx) => {
  await customElements.whenDefined(tag);
  const element = document.createElement(tag);
  Object.assign(element, make ? make(props, ctx) : props);
  el.replaceChildren(element);
  return () => element.remove();
};
export const define = (tag, init) => {
  if (customElements.get(tag)) {
    // A name is for good: `typeset dev` loads the page again.
    document.dispatchEvent(new Event("typeset:defined"));
    return;
  }
  customElements.define(tag, class extends HTMLElement {
    async connectedCallback() {
      const abort = new AbortController();
      this.typesetStop = () => abort.abort();
      const lang = this.closest("[lang]")?.lang ?? "";
      const ctx = { signal: abort.signal, lang, baseUrl: import.meta.env.BASE_URL, id: this.id, initialHtml: this.innerHTML };
      const stop = await init(this, { ...this.dataset }, ctx);
      const end = () => stop?.();
      if (abort.signal.aborted) end();
      else abort.signal.addEventListener("abort", end);
    }
    disconnectedCallback() {
      this.typesetStop();
    }
  });
};
"#,
        types: r#"  /** An island that is a custom element: makes `<tag>` and sets the props on it. */
  export function mount<I = any>(tag: string, props?: (props: I, ctx: IslandContext) => object): Island<I>;
  /** Makes `init` the custom element `<tag>`; its props are the `data-` attributes. */
  export function define(tag: string, init: Island<Record<string, string>>): void;
"#,
        untyped: "",
    },
];

impl Framework {
    /// The helper the module `typeset/islands/<name>` is for the site.
    pub(crate) fn by_module(module: &str, root: &Path) -> Option<&'static Self> {
        let name = module.strip_prefix(PREFIX)?;
        available(root).find(|framework| framework.name == name)
    }

    /// What to say when its package is not installed.
    pub(crate) fn missing(&self) -> String {
        let package = self.package.unwrap_or_default();
        let add = match self.name {
            "react" => {
                "`typeset add react react-dom` and `typeset add -D @types/react @types/react-dom`"
                    .to_owned()
            }
            "solid" => "`typeset add solid-js @solidjs/web`".into(),
            _ => format!("`typeset add {package}`"),
        };
        format!(
            "`{PREFIX}{}` needs the npm package `{package}`; add it with {add}",
            self.name
        )
    }
}

/// Whether the npm package is installed for the site: in its
/// `node_modules/`, or in one of a folder around it.
pub(crate) fn installed(root: &Path, package: &str) -> bool {
    let root = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    root.ancestors().any(|dir| {
        dir.join(crate::npm::MODULES)
            .join(package)
            .join("package.json")
            .is_file()
    })
}

/// The helpers for the site: Solid's is the one of the installed version.
fn available(root: &Path) -> impl Iterator<Item = &'static Framework> {
    let other = if solid_2(root) {
        "solid-js"
    } else {
        "@solidjs/web"
    };
    FRAMEWORKS
        .iter()
        .filter(move |framework| framework.package != Some(other))
}

/// Whether the site's Solid is version 2 or newer.
pub(crate) fn solid_2(root: &Path) -> bool {
    let root = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    root.ancestors()
        .find_map(|dir| {
            let file = dir.join(crate::npm::MODULES).join("solid-js/package.json");
            serde_json::from_slice::<Value>(&std::fs::read(file).ok()?).ok()
        })
        .and_then(|manifest| {
            let version = manifest["version"].as_str()?;
            version.split('.').next()?.parse::<u32>().ok()
        })
        .is_some_and(|major| major >= 2)
}

/// Whether the packages of the compiler `kind` (`js/compile.mjs`) are
/// installed; if not, what to do.
pub(crate) fn compiler_installed(root: &Path, kind: &str) -> Result<(), String> {
    let (needed, add): (&[&str], &str) = match kind {
        "vue" => (&["vue"], "`typeset add vue`"),
        "solid" => (
            &["@solidjs/web", "@solidjs/compiler"],
            "`typeset add @solidjs/web` and `typeset add -D @solidjs/compiler`",
        ),
        "solid-babel" => (
            &["solid-js", "@babel/core", "babel-preset-solid"],
            "`typeset add solid-js@1` and `typeset add -D @babel/core@7 babel-preset-solid@1`",
        ),
        _ => (&["svelte"], "`typeset add svelte`"),
    };
    match needed.iter().find(|package| !installed(root, package)) {
        Some(package) => Err(format!(
            "compiling it needs the npm package `{package}`; add it with {add}"
        )),
        None => Ok(()),
    }
}

/// Whether JSX made for this import source is Solid's: `tsc` can check it but
/// not compile it.
pub(crate) fn is_solid(jsx_import_source: &str) -> bool {
    matches!(jsx_import_source, "solid-js" | "@solidjs/web")
}

/// The declarations of the helpers' modules, for `tsc`.
pub(crate) fn types(root: &Path) -> String {
    let mut text = String::from(if installed(root, "vue") {
        "declare module \"*.vue\" {\n  import type { DefineComponent } from \"vue\";\n  \
         const component: DefineComponent<{}, {}, any>;\n  export default component;\n}\n"
    } else {
        "declare module \"*.vue\";\n"
    });
    if !installed(root, "svelte") {
        text += "declare module \"*.svelte\";\n";
    }
    for framework in available(root) {
        let typed = framework
            .types_package
            .or(framework.package)
            .is_none_or(|package| installed(root, package));
        text += &format!(
            "declare module \"{PREFIX}{}\" {{\n  import type {{ Island, IslandContext }} from \
             \"typeset\";\n{}}}\n",
            framework.name,
            if typed {
                framework.types
            } else {
                framework.untyped
            }
        );
    }
    text
}

/// The first line of the declarations: Svelte's own, for its runes and
/// `.svelte` files.
pub(crate) fn references(root: &Path) -> &'static str {
    if installed(root, "svelte") {
        "/// <reference types=\"svelte\" />\n"
    } else {
        ""
    }
}

/// What JSX becomes when `tsconfig.json` does not say: the one framework
/// with JSX among the site's packages, if there is exactly one. A file can
/// choose another with `/** @jsxImportSource preact */`.
pub(crate) fn jsx_import_source(root: &Path) -> Option<&'static str> {
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(root.join("package.json")).ok()?).ok()?;
    let mut found = ["preact", "react", "solid-js"]
        .into_iter()
        .filter(|package| {
            ["dependencies", "devDependencies"]
                .iter()
                .any(|kind| manifest[*kind].get(*package).is_some())
        });
    match (found.next(), found.next()) {
        (Some("solid-js"), None) if solid_2(root) => Some("@solidjs/web"),
        (Some(package), None) => Some(package),
        _ => None,
    }
}

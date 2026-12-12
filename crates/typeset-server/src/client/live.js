// Added to every page by `typeset dev` (never by `typeset build`): reloads the page
// after a successful build and shows the errors of a failed one. When only
// stylesheets or the scripts of islands changed, replaces them in place.
(() => {
  const events = new EventSource("/__typeset/events");
  let host = null;

  events.addEventListener("reload", () => location.reload());

  // Runs `change` with the new version of the page, the page itself staying;
  // loads it again if that cannot be done.
  const inPlace = (change) => async () => {
    try {
      const response = await fetch(location.href, { cache: "no-store" });
      if (!response.ok) return location.reload();
      await change(new DOMParser().parseFromString(await response.text(), "text/html"));
    } catch {
      location.reload();
    }
  };

  // The page's stylesheets. A new one is added before the old one goes, so
  // the page never shows unstyled. Files of this site that keep their name
  // (`static/`) are fetched again.
  const styles = (fresh) => {
    const selector = 'link[rel~="stylesheet"]';
    const links = [...document.querySelectorAll(selector)];
    const next = [...fresh.querySelectorAll(selector)];
    if (links.length !== next.length) return location.reload();
    links.forEach((link, i) => {
      const replacement = document.importNode(next[i]);
      const url = new URL(replacement.getAttribute("href"), location.href);
      const last = new URL(link.href);
      last.searchParams.delete("typeset");
      if (url.href === last.href) {
        if (url.origin !== location.origin) return;
        url.searchParams.set("typeset", Date.now());
        replacement.setAttribute("href", url.href);
      }
      const done = () => link.remove();
      replacement.addEventListener("load", done, { once: true });
      replacement.addEventListener("error", done, { once: true });
      link.after(replacement);
    });
  };
  events.addEventListener("css", inPlace(styles));

  // The islands whose script has a new name: taken down, given their first
  // HTML again and started with the new script. The rest of the page stays
  // as it is. An island that cannot clean up after itself (it returned no
  // function and never asked for `ctx.signal`) needs a new page.
  let replaced = false;
  const islands = (fresh) => {
    styles(fresh);
    const plain = (url) => url.replace(/\.[0-9a-f]{10}\.js$/, "");
    const urls = new Map();
    for (const el of fresh.querySelectorAll("[data-island]")) {
      urls.set(plain(el.dataset.island), el.dataset.island);
    }
    const current = (url) => urls.get(plain(url)) ?? url;
    const replace = async (started, start) => {
      const changed = [...document.querySelectorAll("[data-island]")].filter(
        (el) => current(el.dataset.island) !== el.dataset.island,
      );
      const running = changed.filter((el) => started.has(el));
      const tops = running.filter((el) => !running.some((other) => other !== el && other.contains(el)));
      // Those inside them go too; they come back with the HTML.
      const down = [...started.keys()].filter((el) => tops.some((top) => top.contains(el))).reverse();
      const clean = (el) => {
        const { stop, signal } = started.get(el);
        const failed = el.hasAttribute("data-island-error");
        return failed || (el.hasAttribute("data-island-ready") && (signal || typeof stop === "function"));
      };
      if (!down.every(clean)) return location.reload();
      const first = new Map(tops.map((el) => [el, started.get(el).html]));
      for (const el of down) {
        const { abort, stop } = started.get(el);
        abort.abort();
        await stop?.();
        started.delete(el);
      }
      if (tops.length > 0) {
        replaced = true;
        failed.length = 0;
        host?.remove();
      }
      for (const el of changed) el.dataset.island = current(el.dataset.island);
      for (const el of tops) {
        const html = document.createElement("template");
        html.innerHTML = first.get(el);
        for (const inner of html.content.querySelectorAll("[data-island]")) {
          inner.dataset.island = current(inner.dataset.island);
        }
        el.replaceChildren(html.content);
        el.removeAttribute("data-island-ready");
        el.removeAttribute("data-island-error");
      }
      for (const el of tops) start(el);
    };
    const detail = (started, start) => replace(started, start).catch(() => location.reload());
    document.dispatchEvent(new CustomEvent("typeset:dev", { detail }));
  };
  events.addEventListener("islands", inPlace(islands));
  // A custom element cannot be defined again.
  document.addEventListener("typeset:defined", () => replaced && location.reload());

  events.addEventListener("errors", (event) => show(JSON.parse(event.data)));

  // An island whose script threw (its runtime tells); the others go on.
  const failed = [];
  document.addEventListener("typeset:island-error", (event) => {
    const { target, detail } = event;
    if (replaced && detail?.name === "NotSupportedError") return location.reload();
    const script = target.dataset.island.replace(/\.[0-9a-f]{10}\.js$/, "");
    const name = script + (target.id ? ` (#${target.id})` : "");
    failed.push({
      message: `The island ${name} failed: ${detail?.message ?? detail}`,
      hints: ["the browser's console shows where"],
    });
    show(failed);
  });

  const show = (errors) => {
    if (host) host.remove();
    host = document.createElement("typeset-errors");
    // A shadow root keeps the site's styles out of the panel.
    const root = host.attachShadow({ mode: "open" });
    const element = (tag, text, className) => {
      const node = document.createElement(tag);
      if (text !== undefined) node.textContent = text;
      if (className) node.className = className;
      return node;
    };

    const style = element("style");
    style.textContent = `
      .backdrop { position: fixed; inset: 0; z-index: 2147483647; overflow: auto;
        background: rgba(20, 20, 24, 0.92); color: #f2f2f2; padding: 2rem 1rem;
        font: 14px/1.5 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
      .panel { max-width: 60rem; margin: 0 auto; }
      header { display: flex; justify-content: space-between; align-items: center; gap: 1rem; }
      h2 { margin: 0; font-size: 1.1rem; color: #ff8080; }
      button { font: inherit; padding: 0.3rem 0.8rem; cursor: pointer; }
      .note { color: #b8b8b8; margin: 0.25rem 0 1.5rem; }
      section { border-top: 1px solid #444; padding: 1rem 0; }
      .message { color: #ffb3b3; font-weight: bold; margin: 0 0 0.5rem; white-space: pre-wrap; }
      pre { margin: 0; padding: 0.75rem; background: #000; border-radius: 4px; overflow-x: auto; }
      .marker { color: #ff6666; }
      .hint { color: #9fd3ff; margin: 0.5rem 0 0; white-space: pre-wrap; }`;

    const backdrop = element("div", undefined, "backdrop");
    const panel = element("div", undefined, "panel");
    panel.setAttribute("role", "alertdialog");
    panel.setAttribute("aria-modal", "true");
    const header = element("header");
    const title = element("h2", `${errors.length} ${errors.length === 1 ? "error" : "errors"}`);
    title.id = "title";
    panel.setAttribute("aria-labelledby", "title");
    const close = element("button", "Close");
    close.addEventListener("click", () => host.remove());
    header.append(title, close);
    panel.append(header, element("p", "The page reloads once they are fixed.", "note"));

    for (const error of errors) {
      const section = element("section");
      section.append(element("p", error.message, "message"));
      const location = error.location;
      if (location) {
        const number = String(location.line);
        const pad = " ".repeat(number.length);
        const indent = location.line_text
          .slice(0, location.column - 1)
          .replace(/[^\t]/g, " ");
        const code = element("pre");
        code.append(
          `${location.file}:${location.line}:${location.column}\n`,
          `${number} | ${location.line_text}\n${pad} | ${indent}`,
          element("span", "^".repeat(location.length), "marker"),
        );
        section.append(code);
      }
      for (const hint of error.hints) section.append(element("p", `hint: ${hint}`, "hint"));
      panel.append(section);
    }

    backdrop.append(panel);
    root.append(style, backdrop);
    (document.body || document.documentElement).append(host);
    close.focus();
  };
})();

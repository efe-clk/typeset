// The theme's script, on every page: a copy button on each code block, the
// page's headings beside it on a wide screen, and the boxes of the menu.
import { el, lang } from "./_dom";

const words: Record<string, { copy: string; copied: string }> = {
  tr: { copy: "Kopyala", copied: "Kopyalandı" },
  en: { copy: "Copy", copied: "Copied" },
};

function addCopyButtons(): void {
  const { copy, copied } = words[lang()] ?? words.en!;
  for (const pre of document.querySelectorAll<HTMLPreElement>("pre.hl-code")) {
    const button = el("button", { type: "button", class: "copy" }, copy);
    button.addEventListener("click", async () => {
      await navigator.clipboard.writeText(pre.innerText);
      button.textContent = copied;
      setTimeout(() => (button.textContent = copy), 2000);
    });
    const wrapper = el("div", { class: "code-block" });
    pre.replaceWith(wrapper);
    wrapper.append(pre, button);
  }
}

/** Opens the table of contents while it has its own column. */
function openContents(details: HTMLDetailsElement): void {
  // The same width as in css/_layout.css.
  const wide = window.matchMedia("(min-width: 76rem)");
  const update = (): void => {
    details.open = wide.matches;
  };
  wide.addEventListener("change", update);
  update();
}

/** Marks the link of the heading being read: the last one above the fold. */
function followHeadings(contents: HTMLElement): void {
  const links = new Map<HTMLElement, HTMLAnchorElement>();
  for (const link of contents.querySelectorAll<HTMLAnchorElement>("a[href^='#']")) {
    const heading = document.getElementById(decodeURIComponent(link.hash.slice(1)));
    if (heading) links.set(heading, link);
  }
  const update = (): void => {
    let current: HTMLAnchorElement | undefined;
    for (const [heading, link] of links) {
      if (!current || heading.getBoundingClientRect().top < 120) current = link;
    }
    for (const link of links.values()) {
      if (link === current) link.setAttribute("aria-current", "true");
      else link.removeAttribute("aria-current");
    }
  };
  let waiting = false;
  document.addEventListener(
    "scroll",
    () => {
      if (waiting) return;
      waiting = true;
      requestAnimationFrame(() => {
        waiting = false;
        update();
      });
    },
    { passive: true },
  );
  update();
}

// The clipboard needs a secure page (https or localhost).
if (window.isSecureContext) {
  addCopyButtons();
}
const contents = document.querySelector<HTMLElement>(".page-toc");
if (contents) {
  openContents(contents.querySelector("details")!);
  followHeadings(contents);
}
// The page's place in a long menu.
const current = document.querySelector<HTMLElement>(".sidebar [aria-current='page']");
const sidebar = document.getElementById("sidebar");
if (current && sidebar) {
  sidebar.scrollTop = current.offsetTop - sidebar.clientHeight / 2;
}

// The boxes of the menu close with Escape, and when something else is used.
function closeSubmenus(): void {
  const open = () => document.querySelectorAll<HTMLDetailsElement>(".submenu[open]");
  const closeOthers = (event: Event) => {
    for (const submenu of open()) {
      if (!submenu.contains(event.target as Node)) submenu.open = false;
    }
  };
  document.addEventListener("click", closeOthers);
  document.addEventListener("focusin", closeOthers);
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    for (const submenu of open()) {
      const inside = submenu.contains(document.activeElement);
      submenu.open = false;
      if (inside) submenu.querySelector("summary")?.focus();
    }
  });
}

closeSubmenus();

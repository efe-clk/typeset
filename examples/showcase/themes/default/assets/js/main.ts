// The theme's script, on every page: a copy button on each code block, and
// the boxes of the menu.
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

// The clipboard needs a secure page (https or localhost).
if (window.isSecureContext) {
  addCopyButtons();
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

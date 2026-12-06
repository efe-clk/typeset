// The theme's script, on every page: a copy button on each code block.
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

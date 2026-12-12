// Small DOM helpers shared by the theme's and the site's scripts: Typeset
// publishes them once, as a chunk both scripts load.

/** The page's language, for the few words a script writes. */
export function lang(): string {
  return document.documentElement.lang || "en";
}

/** Creates an element with attributes and children. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, string> = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attrs)) {
    node.setAttribute(name, value);
  }
  node.append(...children);
  return node;
}

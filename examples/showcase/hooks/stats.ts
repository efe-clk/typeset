// A post_build hook: counts the pages of the built site and their words
// and publishes the numbers as /stats.json. Typeset compiles this file and
// runs it with Node.js, Bun or Deno; see docs/extending.md.
import { distFiles, readDist, write } from "typeset/hooks";
import { countWords } from "./words.ts";

interface Language {
  pages: number;
  words: number;
}

const pages = distFiles().filter(
  (file) => file.endsWith(".html") && file !== "404.html",
);
const languages: Record<string, Language> = {};
for (const page of pages) {
  const html = readDist(page);
  const lang = /<html lang="([^"]+)"/.exec(html)?.[1] ?? "?";
  const entry = (languages[lang] ??= { pages: 0, words: 0 });
  entry.pages += 1;
  entry.words += countWords(html);
}

write("stats.json", { pages: pages.length, languages });

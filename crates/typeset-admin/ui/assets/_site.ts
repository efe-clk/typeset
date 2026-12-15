// What follows from the last build, the last check and git.

import type { Change, Finding, FindingOf, Git, LargeFile, Overview, Page } from "./_api";
import { get, useStore } from "./_store";
import { compare } from "./_text";

/** How a page stands; it is drawn and named after this. */
export type Look = "live" | "changed" | "draft" | "later" | "bad";

/** One line of what is to be corrected, or worth a look. */
export type Note = { key: string; isError: boolean } & (
  | { kind: "failed"; findings: Finding[]; pages: Page[] }
  | { kind: "link"; finding: BrokenLink; pages: Page[] }
  | { kind: "other"; finding: Finding }
  | { kind: "alt"; findings: FindingOf<"image_alt" | "missing_alt">[] }
  | { kind: "headings"; findings: FindingOf<"heading_skip">[] }
  | { kind: "nameless"; findings: FindingOf<"nameless_link">[] }
  | { kind: "summary" | "image" | "language"; pages: Page[] }
  | { kind: "translations"; missing: [lang: string, pages: Page[]][] }
  | { kind: "large"; files: LargeFile[] }
);

export interface Facts {
  seen: Overview;
  notes: Note[];
  look(page: Page): Look;
  /** How many pages have an error, and how many errors are of no page. */
  badPages: number;
  otherErrors: number;
  /** What is not published yet: the changes git sees, but for drafts. */
  waiting: Change[];
}

/** What is known of the site; none before its first build. */
export function known(): Facts | undefined {
  const { seen, git } = get();
  if (!seen) return undefined;
  if (last?.seen !== seen || last.git !== git) last = { seen, git, facts: gather(seen, git) };
  return last.facts;
}

let last: { seen: Overview; git: Git | null | undefined; facts: Facts } | undefined;

export function useFacts(): Facts | undefined {
  useStore((state) => state.seen);
  useStore((state) => state.git);
  return known();
}

export const titleOf = (page: Page) => page.title ?? page.path;

/** The order of pages: the newest first, those without a date after them. */
export const newest = (a: Page, b: Page) =>
  (b.date ?? "").localeCompare(a.date ?? "") || compare(a.path, b.path);

/** Whether the published site has the page. */
export const isPublic = (page: Page) => !page.draft && !page.later && !page.failed;

/** Where a link can lead to. */
export interface Goal {
  title: string;
  url: string;
  /** None for a list that typeset makes. */
  path?: string;
}

/** Every page of the published site, and the lists of its collections. */
export function goals({ pages, collections }: Overview): Goal[] {
  const own = pages.filter(isPublic).map((page) => ({ ...page, title: titleOf(page) }));
  const lists = collections
    .filter(({ url }) => !pages.some((page) => page.url === url))
    .map(({ name, title, url }) => ({ title: title ?? (name || url), url }));
  return [...own, ...lists];
}

/** The errors a page has. */
export const errorsOf = (page: Page, notes: Note[]) =>
  notes.filter(
    (note) =>
      note.isError &&
      ("pages" in note
        ? note.pages.includes(page)
        : note.kind === "other" && note.finding.places.some((place) => place.file === page.path)),
  );

function gather(seen: Overview, git: Git | null | undefined): Facts {
  const byUrl = new Map(seen.pages.map((page) => [page.url, page]));
  const findings = [...seen.findings, ...(seen.checked?.findings ?? [])];
  const errors = findings.filter((finding) => finding.severity === "error");

  // An error on every page is in what they share, not in each of them.
  const bad = new Set(seen.pages.filter((page) => page.failed).map((page) => page.url));
  let otherErrors = 0;
  for (const { pages, places } of errors) {
    const its = pagesOf(pages, byUrl).filter((page) =>
      places.length ? places.some((place) => place.file === page.path) : pages.length < 4,
    );
    if (!its.length && !pages.some((url) => bad.has(url))) otherErrors++;
    for (const page of its) bad.add(page.url);
  }

  const drafts = new Set(seen.pages.filter((page) => page.draft).map((page) => page.path));
  const changed = new Set(git?.changes.map((change) => change.path));
  return {
    seen,
    notes: notes(seen, findings, byUrl),
    look: (page) =>
      bad.has(page.url)
        ? "bad"
        : page.draft
          ? "draft"
          : page.later
            ? "later"
            : changed.has(page.from ?? page.path)
              ? "changed"
              : "live",
    badPages: bad.size,
    otherErrors,
    waiting: git?.changes.filter((change) => !drafts.has(change.path)) ?? [],
  };
}

const pagesOf = (urls: string[], byUrl: Map<string, Page>) =>
  urls.map((url) => byUrl.get(url)).filter((page) => page !== undefined);

function notes(seen: Overview, findings: Finding[], byUrl: Map<string, Page>): Note[] {
  const is = <K extends Finding["kind"]>(...kinds: K[]) =>
    findings.filter((finding): finding is FindingOf<K> => kinds.includes(finding.kind as K));
  const notes: Note[] = [];

  // The errors of one page are one thing to correct.
  const failed = new Map<string, Finding[]>();
  for (const finding of is("failed")) {
    const pages = finding.pages.join();
    failed.set(pages, [...(failed.get(pages) ?? []), finding]);
  }
  for (const [urls, findings] of failed) {
    const pages = pagesOf(urls.split(","), byUrl);
    notes.push({ key: `failed ${urls}`, isError: true, kind: "failed", findings, pages });
  }
  for (const finding of is("broken_link", "broken_page_link")) {
    const pages = pagesOf(finding.pages, byUrl);
    notes.push({ key: `link ${finding.target}`, isError: true, kind: "link", finding, pages });
  }
  for (const finding of is("other")) {
    const key = `other ${finding.message} ${finding.places[0]?.file}`;
    notes.push({ key, isError: finding.severity === "error", kind: "other", finding });
  }
  notes.sort((a, b) => Number(b.isError) - Number(a.isError));

  // What is only advice is one line for each kind.
  const advice = { isError: false };
  const alts = is("image_alt", "missing_alt");
  if (alts.length) notes.push({ key: "alt", ...advice, kind: "alt", findings: alts });
  const skips = is("heading_skip");
  if (skips.length) notes.push({ key: "headings", ...advice, kind: "headings", findings: skips });
  const nameless = is("nameless_link");
  if (nameless.length) {
    notes.push({ key: "nameless", ...advice, kind: "nameless", findings: nameless });
  }
  const speechless = pagesOf(
    is("no_language").flatMap((finding) => finding.pages),
    byUrl,
  );
  if (speechless.length)
    notes.push({ key: "language", ...advice, kind: "language", pages: speechless });

  // Pages people find and share: those with a source, published.
  const shown = seen.pages.filter(
    (page) =>
      !page.from && !page.draft && !page.failed && !page.noindex && page.url !== "/404.html",
  );
  const summary = shown.filter((page) => !page.has_summary);
  if (summary.length) notes.push({ key: "summary", ...advice, kind: "summary", pages: summary });
  const image = shown.filter((page) => !page.has_image);
  if (image.length) notes.push({ key: "image", ...advice, kind: "image", pages: image });
  const missing = seen.languages
    .map((lang): [string, Page[]] => [
      lang,
      shown.filter((page) => page.lang !== lang && !page.translations.includes(lang)),
    ])
    .filter(([, pages]) => pages.length);
  if (missing.length) notes.push({ key: "translations", ...advice, kind: "translations", missing });
  if (seen.large_files.length) {
    notes.push({ key: "large", ...advice, kind: "large", files: seen.large_files });
  }
  return notes;
}

export type BrokenLink = FindingOf<"broken_link" | "broken_page_link">;

/** The page that `link` on the page `from` leads to: one that is in the
    panel's build only, as a draft is. */
export function leadsTo(link: BrokenLink, from: Page | undefined, pages: Page[]) {
  if (link.kind === "broken_page_link") {
    const path = /^`(.+)` is /.exec(link.why)?.[1];
    return pages.find((page) => page.path === path);
  }
  const at = (address: string) =>
    new URL(address, `http://site${from?.url ?? "/"}`).pathname.replace(/(index\.html|\/)$/, "");
  return pages.find((page) => !isPublic(page) && at(page.url) === at(link.target));
}

/** How a page link in `file` names the page `path`: from the site's folder or
    from where the file is, as it did with `before`. */
export function pathFrom(file: string, path: string, before: string): string {
  if (before.startsWith("/")) return `/${path}`;
  const from = file.split("/").slice(0, -1);
  const to = path.split("/");
  while (from.length && from[0] === to[0]) {
    from.shift();
    to.shift();
  }
  return [...from.map(() => ".."), ...to].join("/");
}

/** The goal whose address is closest to `target`. */
export function similar(target: string, goals: Goal[]): Goal | undefined {
  const bare = (path: string) =>
    path
      .replace(/[#?].*$/, "")
      .replace(/\.typ$|\.html$|\/$/, "")
      .replace(/^(\.{0,2}\/)*(content\/)?/, "")
      .toLowerCase();
  const wanted = bare(target);
  const last = (path: string) => path.slice(path.lastIndexOf("/") + 1);
  let best: Goal | undefined;
  // More than half of it changed: another page, not another name.
  let least = 0.5;
  for (const goal of goals) {
    const url = bare(goal.url);
    const far = Math.min(
      distance(wanted, url) / Math.max(wanted.length, url.length, 1),
      // The same name in another folder.
      last(wanted) && last(wanted) === last(url) ? 0.2 : 1,
    );
    if (far < least) {
      best = goal;
      least = far;
    }
  }
  return best;
}

/** How many letters to add, drop or change to get from one text to the other. */
function distance(a: string, b: string): number {
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++) {
      const change = (row[j - 1] ?? 0) + (a[i - 1] === b[j - 1] ? 0 : 1);
      next.push(Math.min((row[j] ?? 0) + 1, (next[j - 1] ?? 0) + 1, change));
    }
    row = next;
  }
  return row[b.length] ?? 0;
}

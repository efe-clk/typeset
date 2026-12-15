// The panel's JSON API (`src/api.rs`), typed.

/** A place in a file. Lines and columns start at 1, columns count characters. */
export interface Place {
  file: string;
  line: number;
  column: number;
  line_text: string;
  length: number;
}

/** How the last builds went, the newest first. */
export interface Builds {
  state: "building" | "ready" | "failed";
  /** Whether one went well so far: the site shows that version. */
  served: boolean;
  builds: Build[];
}

export interface Build {
  /** When it ended, in milliseconds since 1970. */
  at: number;
  ms: number;
  /** How many pages the site has, with the lists typeset makes. */
  pages: number;
  /** How many of them were made again. */
  rebuilt: number;
  /** The first of the files that changed before it, and how many did. */
  changed: string[];
  changes: number;
  succeeded: boolean;
}

export interface Status {
  typeset: string;
  typst: string;
  site_url: string;
  build: Builds;
}

/** What the last build and the last check found (`src/overview.rs`). */
export interface Overview {
  /** The site could not be read: the pages are those of the build before. */
  unreadable: boolean;
  title: string;
  /** The language of pages that say none. */
  lang: string;
  languages: string[];
  base_url: string;
  /** `url` is the list of its pages. */
  collections: { name: string; lang: string; title: string | null; url: string }[];
  folders: Folder[];
  pages: Page[];
  findings: Finding[];
  large_files: LargeFile[];
  hooks: HookRun[];
  /** A check of the site as it is published; `findings` are what only that found. */
  checked: { at: number; ms: number; pages: number; findings: Finding[] } | null;
}

/** Where a new page can go; its file is `path/<name><suffix>.typ`. */
export interface Folder {
  collection: string | null;
  lang: string;
  path: string;
  suffix: string;
}

export interface Page {
  path: string;
  /** The data file it is made from, if it is: then `path` is no file. */
  from: string | null;
  url: string;
  lang: string;
  title: string | null;
  collection: string | null;
  date: string | null;
  words: number;
  draft: boolean;
  /** Dated after today. */
  later: boolean;
  /** It does not compile: the site shows its last good version. */
  failed: boolean;
  noindex: boolean;
  has_summary: boolean;
  has_image: boolean;
  translations: string[];
  /** When a draft was last written to, in milliseconds since 1970. */
  modified: number | null;
}

/** Something to correct (an error) or to think about (a warning). */
export type Finding = {
  severity: "error" | "warning";
  /** Typeset's own words, in English. */
  message: string;
  hints: string[];
  /** Where it is written, as far as that is known. */
  places: Place[];
  /** The URLs of the pages that have it. */
  pages: string[];
} & What;

type What =
  | { kind: "failed" }
  | { kind: "other" }
  | { kind: "no_language" }
  | { kind: "image_alt"; written: string | null; image: string | null }
  | { kind: "broken_link" | "broken_page_link"; target: string; why: string }
  | { kind: "missing_alt"; src: string }
  | { kind: "heading_skip"; from: number; to: number; heading: string }
  | { kind: "nameless_link"; target: string };

/** The finding of one kind. */
export type FindingOf<K extends Finding["kind"]> = Extract<Finding, { kind: K }>;

export interface LargeFile {
  path: string;
  bytes: number;
  /** Smaller copies are published in its place. */
  resized: boolean;
}

export interface HookRun {
  stage: string;
  hook: string;
  ms: number;
  succeeded: boolean;
}

/** The site's repository (`src/git.rs`). */
export interface Git {
  branch: string | null;
  /** The remote branch it is published to. */
  upstream: string | null;
  ahead: number;
  behind: number;
  /** What differs from there; without one, from the last commit. */
  changes: Change[];
  /** The last commits that are there, the newest first. */
  releases: { id: string; at: number; note: string; files: number }[];
}

export interface Change {
  path: string;
  kind: "added" | "modified" | "deleted" | "renamed";
  from: string | null;
}

/** A text file; `hash` says which version of it this is. */
export interface TextFile {
  path: string;
  text: string;
  hash: string;
}

/** One correction (`src/edits.rs`). */
export type Edit =
  | { kind: "field"; path: string; name: string; value: string }
  | { kind: "alt"; path: string; image: string; line: number; column: number; value: string }
  | { kind: "text"; path: string; from: string; to: string };

/** How the panel looks (`src/preferences.rs`); `null`: as the browser says. */
export interface Preferences {
  lang: "tr" | "en" | null;
  theme: "light" | "dark" | null;
  /** Whether single letters are shortcuts. */
  letters: boolean;
}

/** A refused request; `code` is one of `src/api.rs`, or `offline`. */
export class ApiError extends Error {
  constructor(
    readonly code: string,
    message: string,
    /** With `conflict`: the file as it is on disk, `null` if it is gone. */
    readonly current: TextFile | null = null,
  ) {
    super(message);
  }
}

const token = document.querySelector<HTMLMetaElement>('meta[name="typeset-token"]')?.content ?? "";

type Method = "GET" | "PUT" | "POST" | "DELETE";

async function request<T>(method: Method, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = { "x-typeset-token": token };
  if (body !== undefined) headers["content-type"] = "application/json";
  let response: Response;
  let answer;
  try {
    response = await fetch(`/api/v1/${path}`, { method, headers, body: JSON.stringify(body) });
    answer = await response.json();
  } catch (error) {
    throw new ApiError("offline", String(error));
  }
  if (!response.ok) {
    const { code, message, current } = answer.error;
    throw new ApiError(code, message, current);
  }
  return answer as T;
}

/** A path as part of an address: a folder's name may hold anything but `/`. */
const encoded = (path: string) => path.split("/").map(encodeURIComponent).join("/");

export const status = () => request<Status>("GET", "status");

/** `null` before the first build ends. */
export const overview = () => request<Overview | null>("GET", "overview");

/** `null` if the site is in no repository. */
export const git = () => request<Git | null>("GET", "git");

export const openFile = (path: string) => request<TextFile>("GET", `files/${encoded(path)}`);

/**
 * Saves `text` over the version `base` of the file (a new file if `null`)
 * and gives the new version's hash. Fails with `conflict` if the file is
 * another version by now.
 */
export async function saveFile(path: string, text: string, base: string | null): Promise<string> {
  const saved = await request<{ hash: string }>("PUT", `files/${encoded(path)}`, { text, base });
  return saved.hash;
}

/** Deletes the version `base` of the file. */
export const deleteFile = (path: string, base: string) =>
  request<object>("DELETE", `files/${encoded(path)}`, { base });

/** The address of a small copy of a picture of the site. */
export const thumbnail = (path: string) => `/api/v1/thumbnail/${encoded(path)}`;

/** Makes a page, a draft, and gives its version. */
export async function newPage(path: string, title: string): Promise<string> {
  return (await request<{ hash: string }>("POST", "pages", { path, title })).hash;
}

/** Makes all the corrections or none, and gives each changed file as it was. */
export async function makeEdits(edits: Edit[]) {
  type Edited = { path: string; hash: string; before: string };
  return (await request<{ files: Edited[] }>("POST", "edits", { edits })).files;
}

/** Builds the site as it is published; `overview` then has what that found. */
export const check = () => request<object>("POST", "check");

export const keepPreferences = (preferences: Preferences) =>
  request<object>("PUT", "preferences", preferences);

/** What the panel is told as it happens. */
export interface News {
  build(builds: Builds): void;
  /** Files of the site changed, whoever changed them. */
  changed(paths: string[]): void;
  /** Whether the panel's program can be reached; `false` with `gone` once
      it refuses: it was started again, and this page is of the time before. */
  connected(connected: boolean, gone?: boolean): void;
}

/** Listens until the returned function is called; reconnects by itself. */
export function listen(news: News): () => void {
  const events = new EventSource("/api/v1/events");
  events.addEventListener("open", () => news.connected(true));
  events.addEventListener("error", () =>
    news.connected(false, events.readyState === EventSource.CLOSED),
  );
  events.addEventListener("build", (event) => news.build(JSON.parse(event.data)));
  events.addEventListener("changed", (event) => news.changed(JSON.parse(event.data)));
  return () => events.close();
}

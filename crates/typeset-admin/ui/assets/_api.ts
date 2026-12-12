// The panel's JSON API (`src/api.rs`), typed.

/** A problem in the site, with its place if known (`typeset_typst::Diagnostic`). */
export interface Diagnostic {
  severity: "error" | "warning";
  message: string;
  hints: string[];
  location: {
    file: string;
    line: number;
    column: number;
    line_text: string;
    length: number;
  } | null;
}

/** How the last build went. */
export interface Build {
  state: "building" | "ready" | "failed";
  elapsed_ms: number;
  pages: number;
  errors: Diagnostic[];
  warnings: Diagnostic[];
}

export interface Status {
  typeset: string;
  typst: string;
  site_url: string;
  build: Build;
}

/** A text file; `hash` says which version of it this is. */
export interface TextFile {
  path: string;
  text: string;
  hash: string;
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

async function request<T>(method: "GET" | "PUT", path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = { "x-typeset-token": token };
  if (body !== undefined) headers["content-type"] = "application/json";
  let response: Response;
  try {
    response = await fetch(`/api/v1/${path}`, { method, headers, body: JSON.stringify(body) });
  } catch (error) {
    throw new ApiError("offline", String(error));
  }
  const answer = await response.json();
  if (!response.ok) {
    const { code, message, current } = answer.error;
    throw new ApiError(code, message, current);
  }
  return answer as T;
}

/** The address of a file: each folder's name may hold anything but `/`. */
const filePath = (path: string) => `files/${path.split("/").map(encodeURIComponent).join("/")}`;

export const status = () => request<Status>("GET", "status");

export const openFile = (path: string) => request<TextFile>("GET", filePath(path));

/**
 * Saves `text` over the version `base` of the file (a new file if `null`)
 * and gives the new version's hash. Fails with `conflict` if the file is
 * another version by now.
 */
export async function saveFile(path: string, text: string, base: string | null): Promise<string> {
  const saved = await request<{ hash: string }>("PUT", filePath(path), { text, base });
  return saved.hash;
}

/** What the panel is told as it happens. */
export interface News {
  build(build: Build): void;
  /** Files of the site changed, whoever changed them. */
  changed(paths: string[]): void;
  /** Whether the panel's program can be reached. */
  connected(connected: boolean): void;
}

/** Listens until the returned function is called; reconnects by itself. */
export function listen(news: News): () => void {
  const events = new EventSource("/api/v1/events");
  events.addEventListener("open", () => news.connected(true));
  events.addEventListener("error", () => news.connected(false));
  events.addEventListener("build", (event) => news.build(JSON.parse(event.data)));
  events.addEventListener("changed", (event) => news.changed(JSON.parse(event.data)));
  return () => events.close();
}

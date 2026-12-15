// What the whole panel knows and does. Every action can be taken back.

import { useEffect, useReducer, useRef } from "preact/hooks";

import {
  ApiError,
  type Builds,
  type Edit,
  type Git,
  type Overview,
  type Preferences,
  check,
  deleteFile,
  git,
  keepPreferences,
  listen,
  makeEdits,
  newPage,
  overview,
  saveFile,
  status,
} from "./_api";

export type Lang = "tr" | "en";

export interface State {
  /** Where the site is served; empty until that is known. */
  site: string;
  builds?: Builds;
  /** `null` while the first build runs. */
  seen?: Overview | null;
  /** `null` without a repository. */
  git?: Git | null;
  /** Why the repository could not be read. */
  gitError?: string;
  /** The panel's program: does not answer, or was started again since. */
  lost?: "offline" | "restarted";
  checking: boolean;
  lang: Lang;
  /** None: as the system is. */
  theme?: "light" | "dark";
  letters: boolean;
  dialog?: "new" | "keys";
  toast?: { text: string; undo: boolean };
  /** The URL of a page whose correction is to be shown. */
  correct?: string;
}

// The server writes the preferences on <html>.
const root = document.documentElement;

let state: State = {
  site: "",
  checking: false,
  lang: root.lang === "tr" ? "tr" : "en",
  theme: root.dataset.theme as State["theme"],
  letters: root.dataset.letters !== "off",
};
const listeners = new Set<() => void>();

export const get = () => state;

export function set(change: Partial<State>) {
  state = { ...state, ...change };
  for (const listener of listeners) listener();
}

/** What `pick` gives of the state; the component is drawn again when that changes. */
export function useStore<T>(pick: (state: State) => T): T {
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const value = pick(state);
  const shown = useRef(value);
  shown.current = value;
  useEffect(() => {
    const look = () => {
      if (!Object.is(pick(state), shown.current)) redraw(undefined);
    };
    listeners.add(look);
    look();
    return () => void listeners.delete(look);
  }, []);
  return value;
}

/** The text in the panel's language. */
export const t = <T = string>(tr: T, en: T) => (state.lang === "tr" ? tr : en);

/** Changes how the panel looks, from now on. */
export function prefer(change: Partial<Pick<State, "lang" | "theme" | "letters">>) {
  set(change);
  const { lang, theme, letters } = state;
  root.lang = lang;
  if (theme) root.dataset.theme = theme;
  root.dataset.letters = letters ? "on" : "off";
  // The language too: from then on it is this, whatever the browser says.
  const preferences: Preferences = { lang, theme: theme ?? null, letters };
  keepPreferences(preferences).catch((error: unknown) => say(explain(error)));
}

// ---- What is said. ----

let timer = 0;

export function say(text: string, undo = false) {
  set({ toast: { text, undo } });
  letGo();
}

/** The notice stays while somebody reads or uses it. */
export const hold = () => clearTimeout(timer);

export function letGo() {
  clearTimeout(timer);
  timer = window.setTimeout(() => set({ toast: undefined }), state.toast?.undo ? 6000 : 4000);
}

/** What went wrong, and what to do about it. */
export function explain(error: unknown): string {
  if (!(error instanceof ApiError)) return String(error);
  switch (error.code) {
    case "offline":
      return t(
        "Program yanıt vermedi; bir şey değişmedi.",
        "The program did not answer; nothing was changed.",
      );
    case "no_session":
      return t(
        "Program yeniden başlatılmış. Gösterdiği yeni bağlantıyı açın.",
        "The program was started again. Open the new link it shows.",
      );
    case "conflict":
      return t(
        "Dosya bu arada değişmiş; üstüne yazılmadı.",
        "The file has changed meanwhile; it was not overwritten.",
      );
    case "not_there":
      return t(
        "Düzeltilecek yer bulunamadı; dosya bu arada değişmiş.",
        "The place to correct was not found; the file has changed meanwhile.",
      );
    case "missing":
      return t("Dosya artık yok.", "The file is gone.");
    default:
      return error.message;
  }
}

// ---- What is done. ----

/** Takes one action back. */
type Back = () => Promise<unknown>;
const past: Back[] = [];

function done(text: string, back: Back) {
  past.push(back);
  say(text, true);
}

let undoing: Promise<void> = Promise.resolve();

export function undo(): Promise<void> {
  const run = undoing.then(async () => {
    const back = past.pop();
    if (!back) return say(t("Geri alınacak bir şey yok.", "There is nothing to undo."));
    try {
      await back();
      say(t("Geri alındı.", "Undone."));
    } catch (error) {
      say(explain(error));
    }
  });
  undoing = run.catch(() => {});
  return run;
}

/** Corrects the site's files, all of `edits` or none, and says `text`.
    Gives whether that worked. */
export async function correct(text: string, edits: Edit[]): Promise<boolean> {
  try {
    const files = await makeEdits(edits);
    done(text, () => Promise.all(files.map((file) => saveFile(file.path, file.before, file.hash))));
    return true;
  } catch (error) {
    say(explain(error));
    return false;
  }
}

/** Makes a page, a draft, and says `text`. Gives what went wrong, if so. */
export async function create(
  text: string,
  path: string,
  title: string,
): Promise<string | undefined> {
  try {
    const hash = await newPage(path, title);
    done(text, () => deleteFile(path, hash));
    return undefined;
  } catch (error) {
    const isTaken = error instanceof ApiError && error.code === "conflict";
    return isTaken
      ? t("Bu adda bir dosya zaten var.", "There is already a file of this name.")
      : explain(error);
  }
}

/** Checks the site as it is published; gives whether that worked. */
export async function inspect(): Promise<boolean> {
  set({ checking: true });
  try {
    await check();
    await refresh();
    return true;
  } catch (error) {
    say(explain(error));
    return false;
  } finally {
    set({ checking: false });
  }
}

// ---- What the program says. ----

/** The answers come in any order: only the last question counts. */
let asked = 0;

async function refresh() {
  const question = ++asked;
  const [seen, repository] = await Promise.all([overview(), readGit()]);
  if (question === asked) set({ seen, ...repository });
}

/** `git status` can fail on its own, with the rest in order. */
async function readGit(): Promise<Pick<State, "git" | "gitError">> {
  try {
    return { git: await git(), gitError: undefined };
  } catch (error) {
    return { git: null, gitError: explain(error) };
  }
}

/** Follows the panel's program for as long as the page is open. */
export function follow() {
  const quietly = () => {};
  listen({
    build(builds) {
      set({ builds });
      if (builds.state !== "building") refresh().catch(quietly);
      else if (state.seen === undefined) set({ seen: null });
    },
    changed() {},
    connected(connected, gone) {
      set({ lost: connected ? undefined : gone ? "restarted" : "offline" });
      if (connected && !state.site) {
        status()
          .then((status) => set({ site: status.site_url }))
          .catch(quietly);
      }
    },
  });
  // Commits are made elsewhere, without a build.
  addEventListener("focus", () => {
    if (state.seen) readGit().then(set).catch(quietly);
  });
}

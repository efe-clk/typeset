// What is around every screen: the top, the column on the left, the line at
// the foot, notices and dialogs.

import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";

import type { Change, Folder, Page } from "./_api";
import { Dialog, keepPlace, Mark, Pop, Said, useSlow } from "./_parts";
import { newest, useFacts } from "./_site";
import { create, get, hold, letGo, prefer, set, t, undo, useStore } from "./_store";
import { clock, digits, language, low, many, slug } from "./_text";

export function Shell({ children }: { children: ComponentChildren }) {
  const title = useStore((state) => state.seen?.title);
  const site = useStore((state) => state.site);
  const lost = useStore((state) => state.lost);
  const sheet = useRef<HTMLElement>(null);
  useKeys();
  useEffect(() => (sheet.current ? keepPlace(sheet.current) : undefined), []);
  return (
    <div class="shell">
      <header class="top">
        <a class="site" href="/">
          {title ?? "Typeset"}
        </a>
        {site && (
          <a class="open" href={site} target="_blank" rel="noopener">
            {t("Siteyi aç", "Open the site")} <span aria-hidden="true">↗</span>
          </a>
        )}
      </header>
      {lost && (
        <p class="lost" role="alert">
          <Said
            text={
              lost === "restarted"
                ? t(
                    "Program yeniden başlatılmış. Panel için gösterdiği yeni bağlantıyı açın.",
                    "The program was started again. Open the new link it shows for the panel.",
                  )
                : t(
                    "Program yanıt vermiyor; `typeset admin` durmuş olabilir. Yapılanlar kaydedilmez.",
                    "The program does not answer; `typeset admin` may have stopped. Nothing is saved.",
                  )
            }
          />
        </p>
      )}
      <nav class="margin" aria-label={t("Panel", "Panel")}>
        <ul>
          <li>
            <a href="/" aria-current="page">
              <span>{t("Pano", "Overview")}</span>
            </a>
          </li>
        </ul>
      </nav>
      <main class="sheet" ref={sheet} tabIndex={-1}>
        {children}
      </main>
      <Slug />
      <Dialogs />
      <Toast />
    </div>
  );
}

// ---- The line at the foot. ----

/** Shows what is to be corrected. */
export const toNotes = () => document.getElementById("notes")?.scrollIntoView({ block: "start" });

function Slug() {
  const facts = useFacts();
  const site = useStore((state) => state.site);
  const lang = useStore((state) => state.lang);
  const isDark = useDark();
  const bad = facts?.notes.filter((note) => note.isError).length ?? 0;
  const more = (facts?.notes.length ?? 0) - bad;
  return (
    <footer class="slug mono">
      <BuildsPart />
      {facts && <span class="part">{many(facts.seen.pages.length, "sayfa", "page", "pages")}</span>}
      {bad > 0 && (
        <button class="part is-red" onClick={toNotes}>
          {many(bad, "hata", "error", "errors")}
        </button>
      )}
      {more > 0 && (
        <button class="part" onClick={toNotes}>
          {many(more, "öneri", "suggestion", "suggestions")}
        </button>
      )}
      <span class="end">
        <GitPart />
        {site && (
          <a class="part" href={site} target="_blank" rel="noopener">
            {new URL(site).host}
          </a>
        )}
        <span role="group" aria-label={t("Dil", "Language")}>
          {(["tr", "en"] as const).map((code) => (
            <button
              key={code}
              class="part"
              lang={code}
              aria-pressed={lang === code}
              aria-label={code === "tr" ? "Türkçe" : "English"}
              onClick={() => prefer({ lang: code })}
            >
              {code.toUpperCase()}
            </button>
          ))}
        </span>
        <span role="group" aria-label={t("Görünüm", "Appearance")}>
          {(["light", "dark"] as const).map((theme) => (
            <button
              key={theme}
              class="part"
              aria-pressed={isDark === (theme === "dark")}
              onClick={() => prefer({ theme })}
            >
              {theme === "light" ? t("açık", "light") : t("koyu", "dark")}
            </button>
          ))}
        </span>
        <button
          class="part"
          aria-label={t("Klavye kısayolları", "Keyboard shortcuts")}
          onClick={() => set({ dialog: "keys" })}
        >
          ?
        </button>
      </span>
    </footer>
  );
}

/** Whether the panel is dark: as somebody chose, else as the system is. */
function useDark(): boolean {
  const theme = useStore((state) => state.theme);
  const [system] = useState(() => matchMedia("(prefers-color-scheme: dark)"));
  const [dark, setDark] = useState(system.matches);
  useEffect(() => {
    const follow = () => setDark(system.matches);
    system.addEventListener("change", follow);
    return () => system.removeEventListener("change", follow);
  }, []);
  return theme ? theme === "dark" : dark;
}

function BuildsPart() {
  const builds = useStore((state) => state.builds);
  const isBuilding = useSlow(builds?.state === "building");
  const last = builds?.builds[0];
  const building = t("derleniyor", "building");
  if (!last) return <span class="part">{building}</span>;
  return (
    <>
      {isBuilding && <span class="run" aria-hidden="true" />}
      <Pop
        kind={`part ${last.succeeded || isBuilding ? "" : "is-red"}`}
        label={
          isBuilding
            ? building
            : last.succeeded
              ? t(
                  `derlendi ${clock(last.at)}, ${last.ms} ms`,
                  `built ${clock(last.at)}, ${last.ms} ms`,
                )
              : t(`derlenemedi ${clock(last.at)}`, `failed ${clock(last.at)}`)
        }
      >
        {() => (
          <div class="slip">
            <h3>{t("Son derlemeler", "Last builds")}</h3>
            <ul class="log builds">
              {builds.builds.map((build) => (
                <li key={build.at}>
                  <span>{clock(build.at)}</span>
                  <span>
                    {build.changed[0] ?? t("panel açıldı", "the panel was opened")}
                    {build.changes > 1 &&
                      t(` ve ${build.changes - 1} dosya`, ` and ${build.changes - 1} more`)}
                  </span>
                  {build.succeeded ? (
                    <span>{many(build.rebuilt, "sayfa", "page", "pages")}</span>
                  ) : (
                    <span class="is-red">{t("hata", "error")}</span>
                  )}
                  <span>{build.ms ? `${digits(build.ms)} ms` : ""}</span>
                </li>
              ))}
            </ul>
            <p class="hint">
              {t(
                "Yalnız değişen sayfalar yeniden derlenir.",
                "Only changed pages are built again.",
              )}
            </p>
          </div>
        )}
      </Pop>
    </>
  );
}

function GitPart() {
  const git = useStore((state) => state.git);
  const error = useStore((state) => state.gitError);
  if (git === undefined) return null;
  const changes = git?.changes.length ?? 0;
  const name = git?.branch ?? "git";
  const label = git
    ? changes
      ? `${name}, ${many(changes, "değişiklik", "change", "changes")}`
      : `${name}, ${t("değişiklik yok", "no changes")}`
    : error
      ? t("git okunamadı", "git: an error")
      : t("git yok", "no git");
  return (
    <Pop kind={`part ${error ? "is-red" : ""}`} end label={label}>
      {() => <Changes />}
    </Pop>
  );
}

/** What git sees: the files that differ, the commits on their way. */
export function Changes() {
  const git = useStore((state) => state.git);
  const error = useStore((state) => state.gitError);
  const drafts = new Set(
    get()
      .seen?.pages.filter((page) => page.draft)
      .map((page) => page.path),
  );
  if (!git) {
    return (
      <div class="slip">
        <h3>{t("Git yok", "No git")}</h3>
        <p class="soft">
          {error ??
            t(
              "Bu site bir git deposunda değil. Panel bu yüzden neyin yayında olduğunu bilemez.",
              "This site is in no git repository, so the panel cannot know what is published.",
            )}
        </p>
      </div>
    );
  }
  const { upstream, ahead, behind, changes } = git;
  return (
    <div class="slip">
      <h3>
        {upstream
          ? t("Yayındakinden farkı", "Different from what is published")
          : t("Son commit'ten farkı", "Different from the last commit")}
      </h3>
      {changes.length ? (
        <ul class="log changes scroll">
          {changes.map((change) => (
            <ChangeLine key={change.path} change={change} isDraft={drafts.has(change.path)} />
          ))}
        </ul>
      ) : (
        <p class="soft">{t("Fark yok.", "No difference.")}</p>
      )}
      {ahead > 0 && (
        <p class="hint">
          {t(
            `${digits(ahead)} commit daha gönderilmedi (${upstream}).`,
            `${many(ahead, "", "commit is", "commits are")} not pushed yet (${upstream}).`,
          )}
        </p>
      )}
      {behind > 0 && (
        <p class="hint">
          {t(
            `Yayında, bu bilgisayarda olmayan ${digits(behind)} commit var (${upstream}).`,
            `${many(behind, "", "commit", "commits")} there that this computer does not have (${upstream}).`,
          )}
        </p>
      )}
    </div>
  );
}

function ChangeLine({ change, isDraft }: { change: Change; isDraft: boolean }) {
  const [sign, what] = {
    added: ["+", t("yeni", "new")],
    modified: ["~", t("değişti", "changed")],
    deleted: ["−", t("silindi", "deleted")],
    renamed: ["→", t("taşındı", "moved")],
  }[change.kind];
  return (
    <li>
      <span class="is-blue" role="img" aria-label={what} title={what}>
        {sign}
      </span>
      <span>
        {change.from && `${change.from} → `}
        {change.path}
        {isDraft && <span class="faint"> {t("(taslak)", "(draft)")}</span>}
      </span>
    </li>
  );
}

// ---- Notices. ----

function Toast() {
  const toast = useStore((state) => state.toast);
  // It fades away with its words.
  const last = useRef(toast);
  if (toast) last.current = toast;
  return (
    <div
      class={`toast ${toast ? "on" : ""}`}
      role="status"
      onPointerEnter={hold}
      onPointerLeave={letGo}
      onFocusIn={hold}
      onFocusOut={letGo}
    >
      <span>{last.current?.text}</span>
      {toast?.undo && <button onClick={() => void undo()}>{t("Geri al", "Undo")}</button>}
    </div>
  );
}

// ---- Dialogs. ----

function Dialogs() {
  const dialog = useStore((state) => state.dialog);
  const close = () => set({ dialog: undefined });
  if (dialog === "new") return <NewPage close={close} />;
  if (dialog === "keys") return <Keys close={close} />;
  return null;
}

function NewPage({ close }: { close: () => void }) {
  const seen = useStore((state) => state.seen);
  const [title, setTitle] = useState("");
  const [lang, setLang] = useState(seen?.lang ?? "");
  // Collections first: most new pages go into one.
  const folders = (seen?.folders ?? [])
    .filter((folder) => folder.lang === lang)
    .sort((a, b) => Number(!a.collection) - Number(!b.collection));
  // Where the newest page is, until somebody chooses.
  const [last] = (seen?.pages ?? [])
    .filter((page) => page.lang === lang && page.collection)
    .sort(newest);
  const [chosen, setChosen] = useState(last?.collection);
  const [wrong, setWrong] = useState<string>();
  const folder = folders.find((folder) => folder.collection === chosen) ?? folders[0];
  if (!seen || !folder) return null;

  const name = title.trim();
  const path = name ? freePath(folder, slug(name, lang), seen.pages) : "";
  const same = seen.pages.find((page) => page.title && low(page.title) === low(name));
  const label = (folder: Folder) =>
    folder.collection === null
      ? t("Sayfalar", "Pages")
      : (seen.collections.find((it) => it.name === folder.collection && it.lang === lang)?.title ??
        folder.collection);
  const save = async (event: Event) => {
    event.preventDefault();
    if (!name) return;
    const text = t(`Taslak oluşturuldu: ${path}`, `Draft made: ${path}`);
    const error = await create(text, path, name);
    setWrong(error);
    if (!error) close();
  };
  return (
    <Dialog close={close} label={t("Yeni yazı", "New page")} kind="ask">
      <form onSubmit={save}>
        <label class="f">
          <span class="l">{t("Başlık", "Title")}</span>
          <input
            class="input big"
            data-first
            value={title}
            lang={lang}
            placeholder={t("Yazının adı", "What it is called")}
            autocomplete="off"
            onInput={(event) => setTitle(event.currentTarget.value)}
          />
        </label>
        {seen.languages.length > 1 && (
          <Picks
            legend={t("Dili", "Language")}
            items={seen.languages.map((lang) => [lang, language(lang)])}
            at={lang}
            pick={setLang}
          />
        )}
        {folders.length > 1 && (
          <Picks
            legend={t("Nereye?", "Where?")}
            items={folders.map((folder) => [folder.collection ?? "", label(folder)])}
            at={folder.collection ?? ""}
            pick={(name) => setChosen(name || null)}
          />
        )}
        <p class="file-name mono">
          {path || (
            <span class="faint">
              {t("Dosyanın adı başlıktan gelir.", "The file is named after the title.")}
            </span>
          )}
        </p>
        {same && (
          <p class="hint">
            <Mark name="caret" />{" "}
            {t("Bu başlıkta bir sayfa daha var:", "There is already a page with this title:")}{" "}
            <span class="mono">{same.path}</span>
          </p>
        )}
        {wrong && (
          <p class="hint bad" role="alert">
            {wrong}
          </p>
        )}
        <div class="row end">
          <button type="button" class="btn quiet" onClick={close}>
            {t("Vazgeç", "Cancel")}
          </button>
          <button class="btn first" disabled={!name}>
            {t("Taslağı oluştur", "Make the draft")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

function Picks({
  legend,
  items,
  at,
  pick,
}: {
  legend: string;
  items: [id: string, label: string][];
  at: string;
  pick: (id: string) => void;
}) {
  return (
    <fieldset class="f">
      <legend class="l">{legend}</legend>
      <div class="picks">
        {items.map(([id, label]) => (
          <label key={id}>
            <input type="radio" name={legend} checked={id === at} onChange={() => pick(id)} />
            {label}
          </label>
        ))}
      </div>
    </fieldset>
  );
}

/** A path in the folder that no page has yet. */
function freePath({ path, suffix }: Folder, name: string, pages: Page[]): string {
  const taken = new Set(pages.map((page) => page.path));
  const base = name || t("yeni-yazi", "new-page");
  for (let n = 1; ; n++) {
    const file = `${path}/${n > 1 ? `${base}-${n}` : base}`;
    // `a.typ` and `a/index.typ` have the same address.
    const same = [`${file}${suffix}.typ`, `${file}/index${suffix}.typ`];
    if (!same.some((path) => taken.has(path))) return `${file}${suffix}.typ`;
  }
}

function Keys({ close }: { close: () => void }) {
  const letters = useStore((state) => state.letters);
  const groups: [name: string, keys: [keys: string, what: string][]][] = [
    [
      t("Her yerde", "Everywhere"),
      [
        ["N", t("Yeni yazı", "New page")],
        ["Ctrl Z", t("Son işlemi geri al", "Undo the last action")],
        ["?", t("Bu liste", "This list")],
        ["Esc", t("Açılanı kapat", "Close what is open")],
      ],
    ],
    [
      t("Sayfaların üstünde", "On the pages"),
      [
        ["← → ↑ ↓", t("Yandaki sayfa", "The page beside it")],
        ["Enter", t("Sayfayı sitede aç", "Open the page on the site")],
      ],
    ],
  ];
  return (
    <Dialog close={close} label={t("Klavye kısayolları", "Keyboard shortcuts")} kind="keys">
      <h2 class="h2">{t("Klavye kısayolları", "Keyboard shortcuts")}</h2>
      <div class="key-lists">
        {groups.map(([name, keys]) => (
          <section key={name}>
            <h3>{name}</h3>
            <dl>
              {keys.map(([combination, what]) => (
                <div key={combination}>
                  <dt>
                    {combination.split(" ").map((key) => (
                      <kbd key={key}>{key}</kbd>
                    ))}
                  </dt>
                  <dd>{what}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
      <div class="row end">
        <label class="switch">
          <input
            type="checkbox"
            role="switch"
            checked={letters}
            onChange={(event) => prefer({ letters: event.currentTarget.checked })}
          />{" "}
          {t("Tek harfli kısayollar açık", "Single-letter shortcuts are on")}
        </label>
        <button class="btn" data-first onClick={close}>
          {t("Kapat", "Close")}
        </button>
      </div>
    </Dialog>
  );
}

// ---- Keys that work everywhere. ----

function useKeys() {
  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      if (document.querySelector("dialog[open], .pop")) return;
      const at = event.target;
      if (
        at instanceof HTMLElement &&
        at.matches("textarea, input:not([type=checkbox], [type=radio])")
      )
        return;
      const key = event.key.toLowerCase();
      if (event.ctrlKey || event.metaKey) {
        if (key !== "z" || event.shiftKey || event.altKey) return;
        event.preventDefault();
        void undo();
      } else if (!event.altKey && get().letters) {
        if (key !== "n" && key !== "?") return;
        event.preventDefault();
        if (key === "?") set({ dialog: "keys" });
        else if (get().seen?.folders.length) set({ dialog: "new" });
      }
    };
    document.addEventListener("keydown", down);
    return () => document.removeEventListener("keydown", down);
  }, []);
}

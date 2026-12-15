// The first screen: what is waiting, every page of the site, what to correct.

import { Fragment } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";

import type { Overview as Seen, Page } from "./_api";
import { Corrections, inShort } from "./_corrections";
import { Mark, Pop, Said, useFlip } from "./_parts";
import { Changes, toNotes } from "./_shell";
import { errorsOf, type Facts, known, type Look, newest, titleOf, useFacts } from "./_site";
import { get, inspect, say, set, t, useStore } from "./_store";
import {
  ago,
  clock,
  day,
  daysTo,
  digits,
  inClock,
  locative,
  many,
  month,
  upper,
  word,
} from "./_text";

export function Overview() {
  const facts = useFacts();
  const isFirst = useStore((state) => state.seen === null);
  if (!facts) {
    return (
      <div class="pad">
        {isFirst && (
          <>
            <h1 class="state">{t("Site derleniyor.", "The site is being built.")}</h1>
            <p class="lead">
              {t(
                "İlk derleme sürüyor. Bitince sitenin sayfaları burada görünür.",
                "The first build is running. When it ends, the site's pages appear here.",
              )}
            </p>
          </>
        )}
      </div>
    );
  }
  return (
    <div class="pad">
      <Sentence facts={facts} />
      <LastBuild />
      <Acts facts={facts} />
      <PageMap facts={facts} />
      <div class="two">
        <Corrections facts={facts} />
        <div class="side">
          <Desk facts={facts} />
          <Tally facts={facts} />
          <Releases />
          <Hooks facts={facts} />
        </div>
      </div>
    </div>
  );
}

// ---- The sentence, and what there is to do. ----

function Sentence({ facts: { seen, waiting, badPages, otherErrors } }: { facts: Facts }) {
  const git = useStore((state) => state.git);
  if (seen.unreadable || (otherErrors && !badPages)) {
    const isConfig =
      seen.unreadable &&
      seen.findings.some((finding) => finding.places.some((place) => place.file === "site.toml"));
    return (
      <h1 class="state" key="broken">
        <span class="whole">
          <button class="pencil red" onClick={toNotes}>
            {t("Site derlenmiyor", "The site does not build")}
          </button>
          :
        </span>{" "}
        <Said
          text={
            isConfig
              ? t("`site.toml` okunamadı.", "`site.toml` cannot be read.")
              : t("bir hata var.", "there is an error.")
          }
        />
      </h1>
    );
  }
  const changes = waiting.length;
  if (!changes && !badPages) {
    return (
      <h1 class="state" key="clean">
        {git?.upstream
          ? t("Her şey yayında.", "Everything is published.")
          : git
            ? t("Her şey git'te.", "Everything is in git.")
            : t("Site hazır.", "The site is ready.")}{" "}
        <Mark name="check" />
      </h1>
    );
  }
  const pages = t(
    `${word(badPages)} sayfa`,
    `${word(badPages)} ${badPages === 1 ? "page" : "pages"}`,
  );
  // A count that changed is underlined anew.
  return (
    <h1 class="state" key="open">
      {changes > 0 && (
        <>
          <Pop
            key={changes}
            kind="pencil"
            label={upper(
              t(
                `${word(changes)} değişiklik`,
                `${word(changes)} ${changes === 1 ? "change" : "changes"}`,
              ),
            )}
          >
            {() => <Changes />}
          </Pop>
          {git?.upstream
            ? t(
                " yayımlanmayı bekliyor",
                ` ${changes === 1 ? "is" : "are"} waiting to be published`,
              )
            : t(
                " git'e alınmayı bekliyor",
                ` ${changes === 1 ? "is" : "are"} waiting to be committed`,
              )}
        </>
      )}
      {changes > 0 && badPages > 0 && ", "}
      {badPages > 0 && (
        <>
          <button key={badPages} class="pencil red second" onClick={toNotes}>
            {changes ? pages : upper(pages)}
          </button>
          {t(" düzeltme istiyor", ` ${badPages === 1 ? "needs" : "need"} correcting`)}
        </>
      )}
      .
    </h1>
  );
}

function LastBuild() {
  const builds = useStore((state) => state.builds);
  const last = builds?.builds[0];
  if (!last) return null;
  const { at, ms, pages, rebuilt, succeeded } = last;
  if (!succeeded) {
    return (
      <p class="lead">
        {builds.served
          ? t(
              `Son derleme saat ${inClock(at)} hatayla bitti; site son sağlam haliyle duruyor.`,
              `The last build ended at ${clock(at)} with errors; the site is still as it was before them.`,
            )
          : t(
              `Son derleme saat ${inClock(at)} hatayla bitti. Hatalar düzeltilince site açılır.`,
              `The last build ended at ${clock(at)} with errors. Once they are corrected, the site opens.`,
            )}
      </p>
    );
  }
  return (
    <p class="lead">
      {t(
        `Son derleme saat ${inClock(at)} bitti ve ${digits(ms)} milisaniye sürdü. `,
        `The last build ended at ${clock(at)} and took ${digits(ms)} milliseconds. `,
      )}
      {rebuilt === 0
        ? t("Hiçbir sayfayı yeniden derlemek gerekmedi.", "No page had to be built again.")
        : rebuilt === pages
          ? t("Bütün sayfalar derlendi.", "Every page was built.")
          : t(
              `${upper(word(rebuilt))} sayfa yeniden derlendi, gerisi olduğu gibi kaldı.`,
              `${upper(word(rebuilt))} ${rebuilt === 1 ? "page was" : "pages were"} built again; the rest stayed as they were.`,
            )}
    </p>
  );
}

function Acts({ facts }: { facts: Facts }) {
  const checking = useStore((state) => state.checking);
  return (
    <div class="acts">
      <button
        class="btn first"
        disabled={!facts.seen.folders.length}
        onClick={() => set({ dialog: "new" })}
      >
        {t("Yeni yazı", "New page")} <kbd>N</kbd>
      </button>
      <button class="btn" disabled={checking} onClick={() => void checkSite()}>
        {checking ? t("Denetleniyor", "Checking") : t("Siteyi denetle", "Check the site")}
      </button>
    </div>
  );
}

async function checkSite() {
  if (!(await inspect())) return;
  const facts = known();
  const pages = facts?.seen.checked?.pages;
  if (!pages) {
    return say(
      t(
        "Site yayımlanacağı gibi derlenemedi; nedeni aşağıda yazıyor.",
        "The site could not be built as it is published; the reason is below.",
      ),
    );
  }
  const errors = facts.notes.filter((note) => note.isError).length;
  const more = facts.notes.length - errors;
  const found = [
    errors
      ? t(`${word(errors)} hata`, `${word(errors)} ${errors === 1 ? "error" : "errors"}`)
      : t("hata yok", "no errors"),
    more && t(`${word(more)} öneri`, `${word(more)} ${more === 1 ? "suggestion" : "suggestions"}`),
  ];
  say(
    t(
      `${digits(pages)} sayfa yayımlanacağı gibi denetlendi: `,
      `${many(pages, "", "page", "pages")} checked as published: `,
    ) + `${found.filter(Boolean).join(", ")}.`,
  );
}

// ---- Every page as a sheet. ----

type Order = "group" | "date" | "length";

interface Row {
  name: string;
  lang?: string;
  pages: Page[];
}

/** How many sheets a row shows at most. */
const MOST = 400;

function arrange(seen: Seen, order: Order): Row[] {
  if (order === "group") {
    return seen.languages.flatMap((lang) => {
      const collections = seen.collections.filter((it) => it.lang === lang);
      return [...collections, { name: null, title: null }].map(({ name, title }) => ({
        name: title || name || t("Sayfalar", "Pages"),
        lang: seen.languages.length > 1 ? lang : undefined,
        pages: seen.pages
          .filter((page) => page.lang === lang && page.collection === name)
          .sort(newest),
      }));
    });
  }
  // Nothing is known of a page that does not compile.
  const built = seen.pages.filter((page) => !page.failed);
  return [
    ...(order === "date" ? byDate(built) : byLength(built)),
    { name: t("Derlenmeyen", "Not built"), pages: seen.pages.filter((page) => page.failed) },
  ];
}

/** This year by quarters, other years whole; the newest first. */
function byDate(pages: Page[]): Row[] {
  const rows = new Map<string, Page[]>();
  for (const page of pages.filter((page) => page.date).sort(newest)) {
    const year = Number(page.date?.slice(0, 4));
    const from = Math.floor((Number(page.date?.slice(5, 7)) - 1) / 3) * 3;
    const isThis = year === new Date().getFullYear();
    const quarter = `${month(from, "short")}–${month(from + 2, "short")} `;
    const name = `${isThis ? quarter : ""}${year}`;
    rows.set(name, [...(rows.get(name) ?? []), page]);
  }
  rows.set(
    t("Tarihsiz", "No date"),
    pages.filter((page) => !page.date),
  );
  return [...rows].map(([name, pages]) => ({ name, pages }));
}

function byLength(pages: Page[]): Row[] {
  const rows: [name: string, from: number, to: number][] = [
    [t("1.000+ sözcük", "1,000+ words"), 1000, Infinity],
    [t("500–1.000", "500–1,000"), 500, 1000],
    ["200–500", 200, 500],
    [t("200'den az", "under 200"), 0, 200],
  ];
  return rows.map(([name, from, to]) => ({
    name,
    pages: pages
      .filter((page) => page.words >= from && page.words < to)
      .sort((a, b) => b.words - a.words),
  }));
}

const LOOKS: Look[] = ["live", "changed", "draft", "later", "bad"];

const lookName = (look: Look) =>
  ({
    // Without a remote branch nobody knows what is published.
    live: get().git?.upstream ? t("Yayında", "Published") : t("Hazır", "Ready"),
    changed: t("Değişti", "Changed"),
    draft: t("Taslak", "Draft"),
    later: t("Zamanlandı", "Scheduled"),
    bad: t("Düzeltme istiyor", "Needs correcting"),
  })[look];

function PageMap({ facts }: { facts: Facts }) {
  const { seen, look } = facts;
  const site = useStore((state) => state.site);
  const lang = useStore((state) => state.lang);
  const checking = useStore((state) => state.checking);
  const [order, setOrder] = useState<Order>("group");
  const [chosen, setChosen] = useState<Look>();
  const [peek, setPeek] = useState<{ page: Page; box: DOMRect }>();
  const [sheets, keep] = useFlip<HTMLDListElement>([order]);
  const timer = useRef(0);

  const counts = useMemo(() => {
    const counts = new Map<Look, number>();
    for (const page of seen.pages) counts.set(look(page), (counts.get(look(page)) ?? 0) + 1);
    return counts;
  }, [facts]);
  const only = chosen && counts.has(chosen) ? chosen : undefined;

  const rows = useMemo(() => {
    let n = 0;
    return arrange(seen, order)
      .filter((row) => row.pages.length)
      .map(({ name, lang, pages }) => (
        <Fragment key={`${name} ${lang}`}>
          <dt>
            {name}
            <b>
              {digits(pages.length)}
              {lang && ` ${lang}`}
            </b>
          </dt>
          <dd>
            <div class="pages" role="group" aria-label={name}>
              {pages.slice(0, MOST).map((page, i) => {
                const its = look(page);
                return (
                  <a
                    key={page.path}
                    data-key={page.path}
                    class={`pg ${its} ${only === its ? "hit" : ""}`}
                    style={`--n:${Math.min(7, 2 + Math.floor(page.words / 150))};--d:${(n++ % 46) * 17}ms`}
                    href={new URL(page.url, site || location.href).href}
                    target="_blank"
                    rel="noopener"
                    tabIndex={i ? -1 : 0}
                    aria-label={`${titleOf(page)}, ${lookName(its)}`}
                  />
                );
              })}
              {pages.length > MOST && (
                <span class="soft">
                  {t(
                    `ve ${digits(pages.length - MOST)} sayfa daha`,
                    `and ${digits(pages.length - MOST)} more`,
                  )}
                </span>
              )}
            </div>
          </dd>
        </Fragment>
      ));
  }, [facts, order, only, site, lang]);

  const pageOf = (el: Element | null | undefined) => {
    const path = el?.closest<HTMLElement>(".pages .pg")?.dataset.key;
    return seen.pages.find((page) => page.path === path);
  };
  const close = () => {
    clearTimeout(timer.current);
    setPeek(undefined);
  };
  const over = (event: PointerEvent | FocusEvent) => {
    if ("pointerType" in event && event.pointerType === "touch") return;
    const el = event.target as Element;
    const page = pageOf(el);
    clearTimeout(timer.current);
    const show = () => setPeek(page && { page, box: el.getBoundingClientRect() });
    // From one to the next there is no wait; the gap between two closes nothing.
    if (page && (peek || event.type === "focusin")) show();
    else timer.current = window.setTimeout(show, page ? 160 : 60);
  };
  const click = (event: MouseEvent) => {
    const page = pageOf(event.target as Element);
    if (!page) return;
    close();
    if (look(page) !== "bad" || event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    set({ correct: page.url });
  };
  useEffect(() => close, []);

  return (
    <section class="forma" aria-labelledby="pages">
      <header>
        <h2 class="h2" id="pages">
          {t("Sitenin bütün sayfaları", "Every page of the site")}
        </h2>
        <div class="order" role="group" aria-label={t("Sıralama", "Order")}>
          {(["group", "date", "length"] as const).map((it) => (
            <button
              key={it}
              aria-pressed={order === it}
              onClick={() => {
                keep();
                close();
                setOrder(it);
              }}
            >
              {
                {
                  group: t("Koleksiyona göre", "By collection"),
                  date: t("Tarihe göre", "By date"),
                  length: t("Uzunluğa göre", "By length"),
                }[it]
              }
            </button>
          ))}
        </div>
        <div class="legend" role="group" aria-label={t("Yalnız bunları göster", "Show only these")}>
          {LOOKS.filter((it) => counts.has(it)).map((it) => (
            <button
              key={it}
              aria-pressed={only === it}
              onClick={() => setChosen(only === it ? undefined : it)}
            >
              <i class={`pg ${it}`} />
              <span>{lookName(it)}</span>
              <span class="n">{digits(counts.get(it) ?? 0)}</span>
            </button>
          ))}
        </div>
      </header>
      <dl
        ref={sheets}
        class={`${checking ? "scan" : ""} ${only ? "only" : ""}`}
        onPointerOver={over}
        onPointerLeave={close}
        onFocusIn={over}
        onFocusOut={close}
        onClick={click}
        onKeyDown={(event) => (event.key === "Escape" ? close() : walk(event, sheets.current))}
      >
        {rows}
      </dl>
      {peek && <Peek {...peek} facts={facts} site={site} />}
    </section>
  );
}

/** The arrow keys go from sheet to sheet; each row is one stop for Tab. */
function walk(event: KeyboardEvent, within: HTMLElement | null) {
  const at = event.target as HTMLElement;
  if (!within || !at.matches(".pg") || !event.key.startsWith("Arrow")) return;
  event.preventDefault();
  const all = [...within.querySelectorAll<HTMLElement>(".pg")];
  let next: HTMLElement | undefined;
  if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
    next = all[all.indexOf(at) + (event.key === "ArrowRight" ? 1 : -1)];
  } else {
    const from = at.getBoundingClientRect();
    let least = Infinity;
    for (const el of all) {
      const box = el.getBoundingClientRect();
      const down = event.key === "ArrowDown" ? box.top - from.top : from.top - box.top;
      const far = down * 100 + Math.abs(box.left - from.left);
      if (down > 4 && far < least) [next, least] = [el, far];
    }
  }
  if (!next) return;
  at.tabIndex = -1;
  next.tabIndex = 0;
  next.focus();
}

/** A look at the page a sheet stands for. */
function Peek({
  page,
  box,
  facts,
  site,
}: {
  page: Page;
  box: DOMRect;
  facts: Facts;
  site: string;
}) {
  const isServed = useStore((state) => state.builds?.served);
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const { offsetWidth: w, offsetHeight: h } = el;
    const x = Math.max(12, Math.min(innerWidth - w - 12, box.left + box.width / 2 - w / 2));
    const isAbove = box.top - h - 12 > 8;
    el.style.left = `${x}px`;
    el.style.top = `${isAbove ? box.top - h - 12 : box.bottom + 12}px`;
  }, [page, box]);
  const its = [
    lookName(facts.look(page)),
    page.date && day(page.date),
    !page.failed && many(page.words, "sözcük", "word", "words"),
  ];
  return (
    <div ref={ref} class="peek" aria-hidden="true">
      {site && isServed && !page.failed && (
        <div class="frame">
          <iframe
            key={page.url}
            src={new URL(page.url, site).href}
            sandbox="allow-same-origin"
            tabIndex={-1}
            onLoad={(event) => event.currentTarget.classList.add("ready")}
          />
        </div>
      )}
      <div class="about">
        <b>{titleOf(page)}</b>
        <span class="mono faint">{its.filter(Boolean).join(", ")}</span>
        {errorsOf(page, facts.notes).map((note) => (
          <p key={note.key} class="why">
            <Mark name="cross" />
            <span>{inShort(note)}</span>
          </p>
        ))}
      </div>
    </div>
  );
}

// ---- Beside: what is being written, the year, the past. ----

const DRAFTS = 8;

function Desk({ facts: { seen } }: { facts: Facts }) {
  const site = useStore((state) => state.site);
  const drafts = seen.pages
    .filter((page) => page.draft)
    .sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0));
  const later = seen.pages.filter((page) => page.later && !page.draft).sort((a, b) => newest(b, a));
  const all = [...later, ...drafts];
  return (
    <section>
      <h2 class="h2">{t("Taslaklar ve zamanlananlar", "Drafts and scheduled")}</h2>
      {!all.length && (
        <p class="none">
          {t(
            "Taslak yok. Yeni yazılar yayımlanana kadar burada durur.",
            "No drafts. New pages stay here until they are published.",
          )}
        </p>
      )}
      <ul class="notes desk">
        {all.slice(0, DRAFTS).map((page) => (
          <li key={page.path}>
            <a
              class="is-blue"
              href={new URL(page.url, site || location.href).href}
              target="_blank"
              rel="noopener"
            >
              {titleOf(page)}
            </a>
            <span class="mono faint">{many(page.words, "sözcük", "word", "words")}</span>
            <span class="soft">{page.draft ? draftLine(page) : laterLine(page.date ?? "")}</span>
          </li>
        ))}
      </ul>
      {all.length > DRAFTS && (
        <p class="soft">
          {t(
            `ve ${digits(all.length - DRAFTS)} yazı daha`,
            `and ${digits(all.length - DRAFTS)} more`,
          )}
        </p>
      )}
      {later.length > 0 && (
        <p class="hint">
          {t(
            "Zamanlanan yazı, site o gün ya da sonra yeniden derlenince yayına girer.",
            "A scheduled page goes out when the site is built on its day or later.",
          )}
        </p>
      )}
    </section>
  );
}

const draftLine = ({ modified }: Page) =>
  modified === null
    ? t("Taslak", "Draft")
    : t(`Taslak, ${ago(modified)} yazıldı`, `Draft, written ${ago(modified)}`);

function laterLine(date: string) {
  const days = daysTo(date);
  const on = `${day(date)}'${locative(Number(date.slice(0, 4)))}`;
  return t(
    `${on} yayımlanacak, ${digits(days)} gün var`,
    `To be published on ${day(date)}, in ${many(days, "", "day", "days")}`,
  );
}

/** The year as tally marks: four strokes and one across. */
function Tally({ facts: { seen } }: { facts: Facts }) {
  const [over, setOver] = useState<number>();
  const [chosen, setChosen] = useState<number>();
  const dated = seen.pages.filter((page) => page.date && !page.draft && !page.later);
  const year = dated.reduce((last, { date }) => Math.max(last, Number(date?.slice(0, 4))), 0);
  if (!year) return null;
  const its = dated.filter((page) => page.date?.startsWith(`${year}-`));
  const months = Array.from({ length: 12 }, (_, m) =>
    its.filter((page) => Number(page.date?.slice(5, 7)) === m + 1),
  );
  const best = months.reduce((best, pages) => (pages.length > best.length ? pages : best));
  const about = (pages: Page[]) => {
    const words = digits(pages.reduce((sum, page) => sum + page.words, 0));
    return t(
      `${digits(pages.length)} yazı, ${words} sözcük`,
      `${many(pages.length, "", "page", "pages")}, ${words} words`,
    );
  };
  const shown = over ?? chosen;
  const now = new Date();
  return (
    <section>
      <h2 class="h2">
        {t(
          `${year}'${locative(year)} ${digits(its.length)} yazı`,
          `${many(its.length, "", "page", "pages")} in ${year}`,
        )}
      </h2>
      <div class="tally" onPointerLeave={() => setOver(undefined)}>
        {months.map((pages, m) => (
          <button
            key={m}
            class={year === now.getFullYear() && m === now.getMonth() ? "now" : ""}
            aria-label={`${month(m, "long")}: ${about(pages)}`}
            aria-pressed={chosen === m}
            onPointerEnter={() => setOver(m)}
            onClick={() => setChosen(chosen === m ? undefined : m)}
          >
            <span class="marks" aria-hidden="true">
              {Array.from({ length: Math.min(4, Math.ceil(pages.length / 5)) }, (_, group) => (
                <Strokes key={group} n={pages.length - group * 5} seed={m * 7 + group} />
              ))}
              {pages.length > 20 && digits(pages.length)}
            </span>
            <span class="m" aria-hidden="true">
              {month(m, "narrow")}
            </span>
          </button>
        ))}
      </div>
      <p class="tally-line">
        {shown === undefined
          ? t(
              `En çok ${month(months.indexOf(best), "long")} ayında yazıldı: ${about(best)}.`,
              `The busiest month was ${month(months.indexOf(best), "long")}: ${about(best)}.`,
            )
          : `${month(shown, "long")}: ${about(months[shown] ?? [])}`}
      </p>
    </section>
  );
}

/** Up to five strokes, none quite straight. */
function Strokes({ n, seed }: { n: number; seed: number }) {
  const shake = (i: number) => (((seed * 31 + i * 17) % 7) - 3) * 0.28;
  return (
    <svg width="23" height="17" viewBox="0 0 23 17">
      {Array.from({ length: Math.min(4, n) }, (_, i) => (
        <path
          key={i}
          d={`M${4 + i * 5 + shake(i)} ${2 + Math.abs(shake(i + 2))}L${3.4 + i * 5 - shake(i + 1)} ${15 - Math.abs(shake(i + 4))}`}
        />
      ))}
      {n > 4 && <path d={`M.8 ${12.5 + shake(5)}L21.6 ${4 + shake(6)}`} />}
    </svg>
  );
}

function Releases() {
  const git = useStore((state) => state.git);
  const error = useStore((state) => state.gitError);
  if (git === undefined) return null;
  return (
    <section>
      <h2 class="h2">
        {git && !git.upstream
          ? t("Son commit'ler", "Last commits")
          : t("Son yayımlar", "Last releases")}
      </h2>
      {!git?.releases.length && (
        <p class="none">
          {error
            ? t("Git okunamadı. Dediği: ", "Git could not be read. It says: ") + error
            : git
              ? t("Daha bir şey yok.", "Nothing yet.")
              : t(
                  "Bu site bir git deposunda değil; ne zaman yayımlandığı bilinmiyor.",
                  "This site is in no git repository; when it was published is not known.",
                )}
        </p>
      )}
      <ul class="notes desk">
        {git?.releases.slice(0, 3).map((release) => (
          <li key={release.id}>
            <b>{release.note}</b>
            <span class="mono faint">{ago(release.at)}</span>
            <span class="soft">{many(release.files, "dosya", "file", "files")}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Hooks({ facts: { seen } }: { facts: Facts }) {
  if (!seen.hooks.length) return null;
  return (
    <section>
      <h2 class="h2">{t("Derlemeyle çalışan komutlar", "Commands that run with the build")}</h2>
      <ul class="notes desk">
        {seen.hooks.map((run, i) => (
          <li key={i}>
            <span class="mono">{run.hook}</span>
            <span class="mono faint">{digits(run.ms)} ms</span>
            <span class={run.succeeded ? "soft" : "is-red"}>
              {run.stage === "pre_build"
                ? t("Derlemeden önce", "Before the build")
                : t("Derlemeden sonra", "After the build")}
              {!run.succeeded && t(", hatayla bitti", ", it failed")}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

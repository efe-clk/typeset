// What needs correcting, corrected where it is said.

import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";

import {
  type Finding,
  type FindingOf,
  type LargeFile,
  openFile,
  type Page,
  type Place,
  thumbnail,
} from "./_api";
import { inWords } from "./_errors";
import { Mark, Pop, Said } from "./_parts";
import {
  type BrokenLink,
  errorsOf,
  type Facts,
  type Goal,
  goals,
  leadsTo,
  newest,
  type Note,
  pathFrom,
  similar,
  titleOf,
} from "./_site";
import { correct, get, set, t, useStore } from "./_store";
import { compare, day, digits, language, low, size, upper, word } from "./_text";

/** How many lines are shown at first, and how many things in a line. */
const FIRST = 12;
const MOST = 8;

/** How long a corrected line stays, struck through. */
const STAYS = 1900;

export function Corrections({ facts }: { facts: Facts }) {
  const { notes, seen } = facts;
  const wanted = useStore((state) => state.correct);
  const [open, setOpen] = useState<string>();
  const [isAll, setAll] = useState(false);
  const [done, setDone] = useState<{ key: string; text: string; at: number }[]>([]);
  const section = useRef<HTMLElement>(null);

  // What was corrected since the last build, which does not know it yet.
  const [corrected, setCorrected] = useState({ seen, keys: [] as string[] });
  const isGone = (key: string) => corrected.seen === seen && corrected.keys.includes(key);
  const hide = (key: string) =>
    setCorrected((before) => ({
      seen,
      keys: before.seen === seen ? [...before.keys, key] : [key],
    }));

  // Somebody chose a page with errors: the first of them opens.
  useEffect(() => {
    const page = seen.pages.find((page) => page.url === wanted);
    const [note] = page ? errorsOf(page, notes) : [];
    if (!note) return;
    set({ correct: undefined });
    setOpen(note.key);
    if (notes.indexOf(note) >= FIRST) setAll(true);
    requestAnimationFrame(() => {
      const row = section.current?.querySelector(`[data-note="${CSS.escape(note.key)}"]`);
      row?.scrollIntoView({ block: "center" });
      row?.querySelector<HTMLElement>(".act")?.focus({ preventScroll: true });
    });
  }, [wanted]);

  const left = notes.filter((note) => !isGone(note.key));
  useEffect(() => {
    if (open && !left.some((note) => note.key === open)) setOpen(undefined);
  }, [open, seen, corrected]);
  const shown = left.slice(0, isAll ? undefined : FIRST);
  const rows = shown.map((note, at) => (
    <Line
      key={note.key}
      note={note}
      isOpen={open === note.key}
      toggle={() => setOpen(open === note.key ? undefined : note.key)}
      words={describe(note, {
        facts,
        isGone,
        hide,
        finish(text) {
          hide(note.key);
          setOpen((now) => (now === note.key ? undefined : now));
          const item = { key: note.key, text, at };
          setDone((done) => [...done.filter(({ key }) => key !== note.key), item]);
          setTimeout(() => setDone((done) => done.filter((it) => it !== item)), STAYS);
        },
      })}
    />
  ));
  for (const { key, text, at } of done) {
    if (left.some((note) => note.key === key)) continue;
    rows.splice(
      at,
      0,
      <li key={`done ${key}`} class="done">
        <Mark name="check" />
        <p>{text}</p>
      </li>,
    );
  }
  return (
    <section id="notes" ref={section}>
      <h2 class="h2">
        {left.some((note) => note.isError)
          ? t("Düzeltme isteyenler", "Needs correcting")
          : t("Bir bakmaya değer", "Worth a look")}
      </h2>
      {rows.length ? (
        <ul class="notes">{rows}</ul>
      ) : (
        <p class="none">
          {t(
            "Kırık bağlantı, hata ya da eksik alt metin yok.",
            "No broken links, errors or missing alt texts.",
          )}
        </p>
      )}
      {shown.length < left.length && (
        <button class="act" onClick={() => setAll(true)}>
          {t(
            `Kalan ${digits(left.length - shown.length)} satırı göster`,
            `Show ${digits(left.length - shown.length)} more`,
          )}
        </button>
      )}
    </section>
  );
}

/** What a line says, and what it opens. */
interface Words {
  said: ComponentChildren;
  where?: string;
  /** What the button says; what it opens is drawn only then. */
  action: string;
  help: () => ComponentChildren;
}

function Line({
  note,
  isOpen,
  toggle,
  words: { said, where, action, help },
}: {
  note: Note;
  isOpen: boolean;
  toggle: () => void;
  words: Words;
}) {
  return (
    <li
      data-note={note.key}
      onKeyDown={(event) => {
        if (!isOpen || event.key !== "Escape") return;
        if (document.querySelector("dialog[open], .pop")) return;
        event.stopPropagation();
        toggle();
        event.currentTarget.querySelector<HTMLElement>(".act")?.focus({ preventScroll: true });
      }}
    >
      <Mark name={note.isError ? "cross" : "caret"} />
      <p>{said}</p>
      <button class="act" aria-expanded={isOpen} onClick={toggle}>
        {isOpen ? t("Kapat", "Close") : action}
      </button>
      {where && <p class="where mono faint">{where}</p>}
      {isOpen && <div class="fixit">{help()}</div>}
    </li>
  );
}

/** What the help of a line works with. */
interface Desk {
  facts: Facts;
  /** Whether a part of the line is corrected already, and that it is now. */
  isGone: (key: string) => boolean;
  hide: (key: string) => void;
  /** The whole line is corrected. */
  finish: (text: string) => void;
}

const whereOf = ([first, ...more]: Place[]) =>
  first &&
  `${first.file}:${first.line}${more.length ? t(` ve ${more.length} yer daha`, ` and ${more.length} more`) : ""}`;

/** "Üç sayfa"; "One page", "Three pages". */
const counted = (n: number, tr: string, one: string, more: string) =>
  upper(`${word(n)} ${t(tr, n === 1 ? one : more)}`);

function describe(note: Note, desk: Desk): Words {
  const show = t("Göster", "Show");
  const onlyPublished = (finding: Finding) =>
    desk.facts.seen.checked?.findings.includes(finding) ?? false;
  switch (note.kind) {
    case "failed": {
      const { findings, pages } = note;
      const message = findings[0]?.message ?? "";
      const words = inWords(message);
      const one = pages.length === 1 && pages[0];
      return {
        said: (
          <>
            {one ? <b>{titleOf(one)}</b> : counted(pages.length, "sayfa", "page", "pages")}
            {t(" derlenmiyor: ", one ? " does not build: " : " do not build: ")}
            <span lang={words ? undefined : "en"}>
              <Said text={words ?? message} />
            </span>
            .
          </>
        ),
        where: whereOf(findings.flatMap((finding) => finding.places)),
        action: show,
        help: () =>
          findings.map((finding, i) => (
            <Detail
              key={i}
              finding={finding}
              said={i === 0 && words !== undefined && words !== message ? undefined : i === 0}
            />
          )),
      };
    }
    case "link": {
      const { finding, pages } = note;
      const isMenu = finding.places.some((place) => place.file === "site.toml");
      const one = pages.length === 1 && pages[0];
      const tr = onlyPublished(finding) ? "yayımlanan sitede boşa gidecek" : "boşa gidiyor";
      const en = onlyPublished(finding)
        ? "will lead nowhere on the published site"
        : "leads nowhere";
      return {
        said: isMenu ? (
          t(`Menüdeki bir bağlantı ${tr}.`, `A link in the menu ${en}.`)
        ) : one ? (
          <>
            <b>{titleOf(one)}</b>
            {t(` sayfasındaki bir bağlantı ${tr}.`, `: a link ${en}.`)}
          </>
        ) : (
          t(
            `${upper(word(pages.length))} sayfadaki bir bağlantı ${tr}.`,
            `A link on ${word(pages.length)} pages ${en}.`,
          )
        ),
        where: whereOf(finding.places) ?? finding.target,
        action: finding.places.length ? t("Düzelt", "Correct") : show,
        help: () => <LinkHelp finding={finding} pages={pages} desk={desk} />,
      };
    }
    case "other": {
      const { finding } = note;
      const where = whereOf(finding.places);
      const published = t("yalnızca yayımlanan sitede", "only on the published site");
      return {
        said: (
          <span lang="en">
            <Said text={finding.message} />
          </span>
        ),
        where: onlyPublished(finding) ? (where ? `${where}, ${published}` : published) : where,
        action: show,
        help: () => <Detail finding={finding} said />,
      };
    }
    case "alt": {
      const n = note.findings.length;
      return {
        said: t(
          `${upper(word(n))} görselin alt metni yok. Ekran okuyucu kullananlar onları göremez.`,
          `${counted(n, "", "picture has", "pictures have")} no alt text. People who use a screen reader cannot see them.`,
        ),
        action: t("Alt metin yaz", "Write alt text"),
        help: () => <AltHelp findings={note.findings} desk={desk} />,
      };
    }
    case "summary": {
      const n = note.pages.length;
      return {
        said: t(
          `${upper(word(n))} sayfanın özeti yok; arama sonuçlarında ne yazacağını arama motoru seçiyor.`,
          `${counted(n, "", "page has", "pages have")} no summary; the search engine chooses what its results say.`,
        ),
        action: t("Özet yaz", "Write summaries"),
        help: () => <SummaryHelp pages={note.pages} desk={desk} />,
      };
    }
    case "image":
      return {
        said: t(
          `${upper(word(note.pages.length))} sayfanın paylaşım görseli yok; bağlantısı paylaşılınca görselsiz görünüyor.`,
          `${counted(note.pages.length, "", "page has", "pages have")} no picture for sharing; a shared link shows none.`,
        ),
        action: show,
        help: () => (
          <>
            <p>
              <Said
                text={t(
                  "`site.toml` dosyasında `[build]` altına `og_images = true` yazılırsa her sayfanın görseli başlığından kendiliğinden yapılır.",
                  "With `og_images = true` under `[build]` in `site.toml`, each page gets a picture made from its title.",
                )}
              />
            </p>
            <Names pages={note.pages} />
          </>
        ),
      };
    case "headings":
      return {
        said: t(
          `${upper(word(note.findings.length))} başlıkta düzey atlanıyor. Sayfayı başlıklarla gezenler arada bir bölüm eksik sanır.`,
          `${counted(note.findings.length, "", "heading skips", "headings skip")} a level. People who go through a page by its headings think a part is missing.`,
        ),
        action: show,
        help: () => (
          <List
            items={note.findings.map(({ heading, from, to, pages }) => (
              <>
                “{heading}”:{" "}
                {t(`${from}. düzeyden sonra ${to}. düzey`, `level ${to} right after level ${from}`)}{" "}
                <Addresses urls={pages} />
              </>
            ))}
          />
        ),
      };
    case "nameless":
      return {
        said: t(
          `${upper(word(note.findings.length))} bağlantının yazısı yok; ekran okuyucu nereye gittiğini söyleyemiyor.`,
          `${counted(note.findings.length, "", "link has", "links have")} no text; a screen reader cannot say where it leads.`,
        ),
        action: show,
        help: () => (
          <List
            items={note.findings.map(({ target, pages }) => (
              <>
                {t("Gittiği yer ", "It leads to ")}
                <code>{target}</code>
                {t(", bulunduğu sayfa ", ", and is on ")}
                <Addresses urls={pages} />
              </>
            ))}
          />
        ),
      };
    case "language":
      return {
        said: t(
          `${counted(note.pages.length, "sayfa", "", "")} dilini söylemiyor; ekran okuyucu yanlış dilde okuyabilir.`,
          `${counted(note.pages.length, "", "page does", "pages do")} not say its language; a screen reader may read it in the wrong one.`,
        ),
        action: show,
        help: () => (
          <p>
            <Said
              text={t(
                "Sayfanın şablonunda `<html>` etiketine `lang` yazılmalı.",
                "The page's template has to give `<html>` a `lang`.",
              )}
            />
          </p>
        ),
      };
    case "translations": {
      const [first, ...more] = note.missing;
      const n = first?.[1].length ?? 0;
      const name = language(first?.[0] ?? "");
      return {
        said: more.length
          ? t("Bazı sayfaların çevirisi eksik.", "Some pages are missing translations.")
          : t(
              `${upper(word(n))} sayfanın ${name} çevirisi yok.`,
              `${counted(n, "", "page is", "pages are")} not translated into ${name}.`,
            ),
        action: show,
        help: () =>
          note.missing.map(([lang, pages]) => (
            <div key={lang}>
              {more.length > 0 && (
                <p>
                  {t(
                    `${language(lang)} çevirisi olmayanlar:`,
                    `Not translated into ${language(lang)}:`,
                  )}
                </p>
              )}
              <Names pages={pages} />
            </div>
          )),
      };
    }
    case "large":
      return {
        said: t(
          `${upper(word(note.files.length))} dosya çok büyük.`,
          `${counted(note.files.length, "", "file is", "files are")} very large.`,
        ),
        action: show,
        help: () => <List items={note.files.map(largeFile)} />,
      };
  }
}

const largeFile = ({ path, bytes, resized }: LargeFile) => (
  <>
    <span class="mono">{path}</span>, {size(bytes)}.{" "}
    {resized
      ? t(
          "Sitede küçültülüyor, ama git deposunu büyütüyor.",
          "The site gets smaller copies, but the git repository grows.",
        )
      : t("Olduğu gibi yayımlanıyor.", "It is published as it is.")}
  </>
);

/** The reason in one line, for where there is no room. */
export function inShort(note: Note): string {
  if (note.kind === "link") {
    const { target } = note.finding;
    return t(`Boşa giden bağlantı: ${target}`, `A link that leads nowhere: ${target}`);
  }
  const message = note.kind === "failed" ? note.findings[0]?.message : undefined;
  const words = message
    ? (inWords(message) ?? message)
    : note.kind === "other"
      ? note.finding.message
      : "";
  return upper(words.replaceAll("`", ""));
}

// ---- What the lines open. ----

function List({ items }: { items: ComponentChildren[] }) {
  const more = items.length - MOST;
  return (
    <ul>
      {items.slice(0, MOST).map((item, i) => (
        <li key={i}>{item}</li>
      ))}
      {more > 0 && (
        <li class="soft">{t(`ve ${digits(more)} tane daha`, `and ${digits(more)} more`)}</li>
      )}
    </ul>
  );
}

const onSite = (url: string) => new URL(url, get().site || location.href).href;

/** Pages to look at, the newest first. */
const Names = ({ pages }: { pages: Page[] }) => (
  <p class="names">
    {[...pages]
      .sort(newest)
      .slice(0, MOST)
      .map((page) => (
        <a key={page.path} class="act" href={onSite(page.url)} target="_blank" rel="noopener">
          {titleOf(page)}
        </a>
      ))}
    {pages.length > MOST && (
      <span class="soft">
        {t(
          `ve ${digits(pages.length - MOST)} sayfa daha`,
          `and ${digits(pages.length - MOST)} more`,
        )}
      </span>
    )}
  </p>
);

const Addresses = ({ urls: [first = "/", ...more] }: { urls: string[] }) => (
  <a class="act mono" href={onSite(first)} target="_blank" rel="noopener">
    {first}
    {more.length > 0 &&
      t(` ve ${digits(more.length)} sayfa daha`, ` and ${digits(more.length)} more`)}
  </a>
);

/** Where it is, and what the program says: `said` if the line did already. */
function Detail({ finding, said }: { finding: Finding; said?: boolean }) {
  return (
    <>
      {finding.places.slice(0, 3).map((place, i) => (
        <Excerpt key={i} place={place} />
      ))}
      {!said && (
        <p class="mono faint" lang="en">
          {finding.message}
        </p>
      )}
      {finding.hints.map((hint) => (
        <p key={hint} class="hint" lang="en">
          <Said text={hint} />
        </p>
      ))}
      {!finding.places.length && !finding.hints.length && (
        <p class="hint">{t("Nerede olduğu bilinmiyor.", "Where it is, is not known.")}</p>
      )}
    </>
  );
}

/** A line of a file. The place in it is marked or, with `to`, corrected. */
function Excerpt({ place, from, to }: { place: Place; from?: string; to?: string }) {
  const line = [...place.line_text];
  const end = place.column - 1 + place.length;
  const before = line
    .slice(0, place.column - 1)
    .join("")
    .trimStart();
  const at = line.slice(place.column - 1, end).join("");
  const after = line.slice(end).join("").trimEnd();
  // The place is a text with its quotes.
  const quote = at.charAt(0);
  return (
    <p class="src mono">
      {shorter(before, true)}
      {to === undefined ? (
        <span class="at">{at || " "}</span>
      ) : (
        <>
          {quote}
          <span class="del">{from}</span> <span class="ins">{to}</span>
          {quote}
        </>
      )}
      {shorter(after, false)}
    </p>
  );
}

function shorter(text: string, isStart: boolean): string {
  const letters = [...text];
  if (letters.length <= 44) return text;
  return isStart ? `…${letters.slice(-42).join("")}` : `${letters.slice(0, 42).join("")}…`;
}

function LinkHelp({
  finding,
  pages,
  desk: { facts, finish },
}: {
  finding: BrokenLink;
  pages: Page[];
  desk: Desk;
}) {
  const { target, why, places } = finding;
  const [chosen, choose] = useState<Goal | string>();
  const isPageLink = finding.kind === "broken_page_link";
  const [address = "", part] = target.split("#");
  // A page link names a file.
  const all = goals(facts.seen).filter((goal) => goal.path || !isPageLink);
  const hidden = leadsTo(finding, pages[0], facts.seen.pages);
  const isPartLost = why.startsWith("no element");
  const guess = hidden || isPartLost ? undefined : similar(target, all);

  /** The link as it is to be in `file`. */
  const corrected = (file: string): string | undefined => {
    const to = chosen ?? guess;
    if (typeof to === "string") return to;
    if (!to) return isPartLost && address ? address : undefined;
    const path = isPageLink && to.path ? pathFrom(file, to.path, address) : to.url;
    return !chosen && part ? `${path}#${part}` : path;
  };
  const [first] = places;
  if (!first) {
    return (
      <>
        <p>
          {t(
            "Bu bağlantı yazıda değil; şablondan, temadan ya da bir veri dosyasından geliyor.",
            "This link is not in the text; it comes from a template, the theme or a data file.",
          )}
        </p>
        <Names pages={pages} />
      </>
    );
  }
  const to = corrected(first.file);
  const apply = async () => {
    const files = [...new Set(places.map((place) => place.file))];
    const edits = files.map((path) => {
      return { kind: "text" as const, path, from: target, to: corrected(path) ?? target };
    });
    if (await correct(t("Bağlantı düzeltildi.", "The link was corrected."), edits)) {
      finish(t(`Bağlantı düzeltildi: ${to}`, `Link corrected: ${to}`));
    }
  };
  return (
    <>
      <Excerpt place={first} from={target} to={to} />
      {!chosen && (
        <p class="hint">
          {hidden
            ? hidden.draft
              ? t(
                  `“${titleOf(hidden)}” bir taslak. Yayımlanana kadar bu bağlantı boşa gider.`,
                  `“${titleOf(hidden)}” is a draft. Until it is published, this link leads nowhere.`,
                )
              : t(
                  `“${titleOf(hidden)}” için gün verilmiş: ${day(hidden.date ?? "")}. O güne kadar bu bağlantı boşa gider.`,
                  `“${titleOf(hidden)}” is to be published on ${day(hidden.date ?? "")}. Until then this link leads nowhere.`,
                )
            : isPartLost
              ? t(
                  `Sayfa yerinde, ama içinde “${part}” diye bir yer yok.`,
                  `The page is there, but it has no place called “${part}”.`,
                )
              : guess
                ? t(
                    `“${guess.title}” sayfası denmek istenmiş olabilir.`,
                    `It may have meant “${guess.title}”.`,
                  )
                : t(
                    "Böyle bir sayfa yok. Doğrusunu seçebilirsiniz.",
                    "There is no such page. You can choose the right one.",
                  )}
        </p>
      )}
      <div class="row">
        <button class="btn first small" disabled={to === undefined} onClick={() => void apply()}>
          {isPartLost && !chosen
            ? t("Sayfanın başına bağla", "Link to the top of the page")
            : t("Bağlantıyı düzelt", "Correct the link")}
        </button>
        <Pop
          kind="btn quiet small"
          label={
            to === undefined
              ? t("Sayfa seç", "Choose a page")
              : t("Başka sayfa seç", "Choose another page")
          }
        >
          {(close) => (
            <PagePicker
              goals={all}
              take={(to) => {
                choose(to);
                close();
              }}
              onlyPages={isPageLink}
            />
          )}
        </Pop>
      </div>
    </>
  );
}

/** Finds a page by its title or address; or takes the address written. */
function PagePicker({
  goals,
  take,
  onlyPages,
}: {
  goals: Goal[];
  take: (to: Goal | string) => void;
  onlyPages: boolean;
}) {
  const [text, setText] = useState("");
  const wanted = low(text.trim());
  const starts = (goal: Goal) => Number(low(goal.title).startsWith(wanted));
  const found = goals
    .filter(({ title, url }) => low(`${title} ${url}`).includes(wanted))
    .sort((a, b) => starts(b) - starts(a) || compare(a.title, b.title))
    .slice(0, 30);
  const address = !onlyPages && /^(https?:\/\/|mailto:|\/)\S+$/.test(text.trim()) && text.trim();
  return (
    <form
      class="picking"
      onSubmit={(event) => {
        event.preventDefault();
        const to = address || found[0];
        if (to) take(to);
      }}
    >
      <input
        class="input"
        value={text}
        placeholder={
          onlyPages
            ? t("Sayfanın adı", "The page's name")
            : t("Sayfanın adı ya da bir adres", "A page's name, or an address")
        }
        aria-label={t("Nereye?", "Where to?")}
        autocomplete="off"
        onInput={(event) => setText(event.currentTarget.value)}
      />
      <div class="scroll">
        {address && (
          <button type="button" class="item" onClick={() => take(address)}>
            {t("Bu adrese bağla", "Link to this address")}
          </button>
        )}
        {found.map((goal) => (
          <button key={goal.url} type="button" class="item" onClick={() => take(goal)}>
            {goal.title}
            <br />
            <span class="mono faint">{goal.url}</span>
          </button>
        ))}
        {!address && !found.length && (
          <p class="soft">{t("Böyle bir sayfa yok.", "There is no such page.")}</p>
        )}
      </div>
    </form>
  );
}

type AltFinding = FindingOf<"image_alt" | "missing_alt">;

function AltHelp({ findings, desk }: { findings: AltFinding[]; desk: Desk }) {
  const { facts, isGone, hide, finish } = desk;
  const own: { key: string; image: string; written: string; place: Place }[] = [];
  const others: string[] = [];
  for (const finding of findings) {
    const [place] = finding.places;
    if (finding.kind === "missing_alt") others.push(finding.src);
    else if (!place || !finding.image || !finding.written)
      others.push(whereOf(finding.places) ?? "");
    else {
      const key = `alt ${place.file}:${place.line}:${place.column}`;
      own.push({ key, image: finding.image, written: finding.written, place });
    }
  }
  const left = own.filter(({ key }) => !isGone(key));
  return (
    <>
      {left.slice(0, MOST).map(({ key, ...picture }, i) => (
        <AltField
          key={key}
          {...picture}
          page={facts.seen.pages.find((page) => page.path === picture.place.file)}
          isFirst={i === 0}
          done={() => {
            hide(key);
            if (left.length === 1 && others.length === 0) {
              finish(
                own.length === 1
                  ? t("Alt metin yazıldı.", "Alt text written.")
                  : t("Alt metinler yazıldı.", "Alt texts written."),
              );
            }
          }}
        />
      ))}
      {left.length > MOST && (
        <p class="soft">
          {t(
            `ve ${digits(left.length - MOST)} görsel daha`,
            `and ${digits(left.length - MOST)} more`,
          )}
        </p>
      )}
      {others.length > 0 && (
        <div>
          <p>
            {t(
              "Bunlar şablondan, temadan ya da bir işlevden geliyor; alt metinleri orada yazılır:",
              "These come from a template, the theme or a function; their alt text is written there:",
            )}
          </p>
          <List
            items={others.map((where) => (
              <span class="mono">{where}</span>
            ))}
          />
        </div>
      )}
    </>
  );
}

function AltField({
  image,
  written,
  place,
  page,
  isFirst,
  done,
}: {
  image: string;
  written: string;
  place: Place;
  page?: Page;
  isFirst: boolean;
  done: () => void;
}) {
  const [text, setText] = useState("");
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (isFirst) field.current?.focus({ preventScroll: true });
  }, []);
  const value = text.trim();
  const name = image.slice(image.lastIndexOf("/") + 1);
  const save = async (event: Event) => {
    event.preventDefault();
    if (!value) return;
    const { file: path, line, column } = place;
    const said = t(`Alt metin yazıldı: ${name}`, `Alt text written: ${name}`);
    if (await correct(said, [{ kind: "alt", path, image: written, line, column, value }])) done();
  };
  return (
    <form class="altfield" onSubmit={(event) => void save(event)}>
      <img src={thumbnail(image)} alt="" loading="lazy" />
      <label>
        <span class="soft">
          <span class="mono">{name}</span>
          {page && `, ${titleOf(page)}`}
        </span>
        <input
          ref={field}
          class="input"
          value={text}
          placeholder={t("Görselde ne var?", "What is in the picture?")}
          autocomplete="off"
          onInput={(event) => setText(event.currentTarget.value)}
        />
      </label>
      <button class="btn small" disabled={!value}>
        {t("Kaydet", "Save")}
      </button>
    </form>
  );
}

/** What search results have room for. */
const SUMMARY = 160;

/** One page after the other. */
function SummaryHelp({
  pages,
  desk: { facts, isGone, hide, finish },
}: {
  pages: Page[];
  desk: Desk;
}) {
  const [skipped, skip] = useState(0);
  const left = pages.filter((page) => !isGone(`summary ${page.path}`));
  const page = left[skipped % left.length];
  if (!page) return null;
  return (
    <SummaryForm
      key={page.path}
      page={page}
      host={new URL(facts.seen.base_url).host}
      done={() => {
        hide(`summary ${page.path}`);
        if (left.length === 1) {
          finish(
            pages.length === 1
              ? t("Özet yazıldı.", "Summary written.")
              : t("Özetler yazıldı.", "Summaries written."),
          );
        }
      }}
      skip={left.length > 1 ? () => skip(skipped + 1) : undefined}
    />
  );
}

function SummaryForm({
  page,
  host,
  done,
  skip,
}: {
  page: Page;
  host: string;
  done: () => void;
  skip?: () => void;
}) {
  const [text, setText] = useState("");
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    field.current?.focus({ preventScroll: true });
    openFile(page.path)
      .then((file) => setText((text) => text || firstWords(file.text)))
      .catch(() => {});
  }, []);
  const value = text.trim().replace(/\s+/g, " ");
  const save = async (event: Event) => {
    event.preventDefault();
    if (!value) return;
    const said = t(`Özet kaydedildi: ${titleOf(page)}`, `Summary saved: ${titleOf(page)}`);
    if (await correct(said, [{ kind: "field", path: page.path, name: "summary", value }])) done();
  };
  return (
    <form class="fixit" onSubmit={(event) => void save(event)}>
      <label class="f">
        <b>{titleOf(page)}</b>
        <textarea
          ref={field}
          class="input"
          rows={3}
          value={text}
          lang={page.lang}
          placeholder={t("Bu sayfada ne var?", "What is on this page?")}
          onInput={(event) => setText(event.currentTarget.value)}
        />
      </label>
      <div class="serp" lang={page.lang}>
        <b>{titleOf(page)}</b>
        <span class="mono faint">{[host, ...page.url.split("/").filter(Boolean)].join(" › ")}</span>
        <span class="soft">{value || "…"}</span>
      </div>
      <div class="row">
        <button class="btn first small" disabled={!value}>
          {skip ? t("Kaydet, sıradaki", "Save, next") : t("Kaydet", "Save")}
        </button>
        {skip && (
          <button type="button" class="btn quiet small" onClick={skip}>
            {t("Atla", "Skip")}
          </button>
        )}
        <span class={`mono ${value.length > SUMMARY ? "is-red" : "faint"}`}>
          {value.length}/{SUMMARY}
        </span>
      </div>
    </form>
  );
}

/** What the page says first, as far as a summary has room for it. */
function firstWords(source: string): string {
  const paragraph = source
    .slice(source.indexOf("<frontmatter>") + 1)
    .split(/\n\s*\n/)
    .map((text) => text.trim().replace(/\s+/g, " "))
    .map((text) => text.replace(/#link\("[^"]*"\)\[([^\]]*)\]/g, "$1"))
    .find((text) => /^\p{L}.*[.!?…]/u.test(text) && !/[#@$\\<]/.test(text));
  let words = "";
  for (const sentence of (paragraph ?? "").replace(/[*_`]/g, "").split(/(?<=[.!?…])\s/)) {
    if (words && words.length + sentence.length >= SUMMARY) break;
    words = `${words} ${sentence}`.trim();
  }
  return words;
}

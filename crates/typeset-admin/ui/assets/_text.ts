// Numbers, dates and names in the panel's language.

import { get, t } from "./_store";

const locale = () => t("tr-TR", "en-GB");

const TR = "sıfır bir iki üç dört beş altı yedi sekiz dokuz on on_bir on_iki".split(" ");
const EN = "zero one two three four five six seven eight nine ten eleven twelve".split(" ");

/** `n` as a word, from 13 on in digits. */
export const word = (n: number) => t(TR, EN)[n]?.replace("_", " ") ?? digits(n);
export const digits = (n: number) => n.toLocaleString(locale());
export const upper = (text: string) => text.charAt(0).toLocaleUpperCase(get().lang) + text.slice(1);

/** `3 sayfa`; `1 page`, `3 pages`. */
export const many = (n: number, tr: string, one: string, more: string) =>
  `${digits(n)} ${t(tr, n === 1 ? one : more)}`;

/** The end of "in" after a number as it is read aloud: 14.33'te, 2026'da. */
export function locative(n: number): string {
  const ones = ["", "de", "de", "te", "te", "te", "da", "de", "de", "da"][n % 10];
  const tens = ["", "da", "de", "da", "ta", "de", "ta", "te", "de", "da"][Math.floor(n / 10) % 10];
  return ones || tens || (n ? "de" : "da");
}

/** 14.32; 14:32. */
export function clock(at: number): string {
  const time = new Date(at);
  const two = (n: number) => String(n).padStart(2, "0");
  return two(time.getHours()) + t(".", ":") + two(time.getMinutes());
}
export const inClock = (at: number) => `${clock(at)}'${locative(new Date(at).getMinutes())}`;

/** The day of a page (`2026-12-03`, with or without a time) in words. */
export const day = (date: string) =>
  onDay(date).toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric" });

const onDay = (date: string) => new Date(`${date.slice(0, 10)}T12:00:00`);

export const month = (m: number, style: "long" | "short" | "narrow") =>
  new Date(2026, m, 15).toLocaleDateString(locale(), { month: style });

/** How many days it is until `date`. */
export const daysTo = (date: string) =>
  Math.round((onDay(date).getTime() - new Date().setHours(12, 0, 0, 0)) / 864e5);

/** "2 saat önce", "dün"; "2 hours ago", "yesterday". */
export function ago(at: number): string {
  const format = new Intl.RelativeTimeFormat(get().lang, { numeric: "auto" });
  const minutes = Math.max(0, (Date.now() - at) / 6e4);
  if (minutes < 1) return t("az önce", "just now");
  if (minutes < 60) return format.format(-Math.floor(minutes), "minute");
  const then = new Date(at).setHours(12, 0, 0, 0);
  const days = Math.round((new Date().setHours(12, 0, 0, 0) - then) / 864e5);
  if (days < 1) return format.format(-Math.floor(minutes / 60), "hour");
  if (days < 30) return format.format(-days, "day");
  if (days < 365) return format.format(-Math.floor(days / 30.4), "month");
  return format.format(-Math.floor(days / 365.2), "year");
}

export const size = (bytes: number) =>
  `${(bytes / 1024 / 1024).toLocaleString(locale(), { maximumFractionDigits: 1 })} MB`;

/** "Türkçe", "İngilizce"; "Turkish", "English". */
export function language(code: string): string {
  try {
    return new Intl.DisplayNames(get().lang, { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}

export const compare = (a: string, b: string) => a.localeCompare(b, get().lang);
export const low = (text: string) => text.toLocaleLowerCase(get().lang);

/** The name of a page's file, from its title in the language `lang`. */
export const slug = (title: string, lang: string) =>
  title
    .toLocaleLowerCase(lang)
    .normalize("NFD")
    .replace(/[̀-ͯ'’]/g, "")
    .replace(/[ıßæøœđłðþ]/g, (letter) => LETTERS[letter] ?? letter)
    .replace(/[^\p{L}\p{M}\p{N}]+/gu, "-")
    .replace(/^-+|-+$/g, "");

const LETTERS: Record<string, string> = {
  ı: "i",
  ß: "ss",
  æ: "ae",
  ø: "o",
  œ: "oe",
  đ: "d",
  ł: "l",
  ð: "d",
  þ: "th",
};

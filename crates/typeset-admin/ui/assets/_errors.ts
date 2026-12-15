// What Typst says most often, in Turkish: an end for "… derlenmiyor:".

import { get } from "./_store";

// The first that fits counts.
const SAID: [RegExp, string][] = [
  [/^unclosed delimiter$/, "açılan bir ayraç kapanmamış"],
  [/^unclosed string$/, "açılan bir tırnak kapanmamış"],
  [/^unclosed raw text$/, "açılan bir kod parçası kapanmamış"],
  [/^unclosed label$/, "bir etiketin sonundaki `>` eksik"],
  [/^unexpected closing .*$/, "açılmamış bir ayraç kapanmış"],
  [/^unexpected end of block comment.*$/, "başlamamış bir açıklama bitmiş"],
  [/^expected expression.*$/, "bir değer ya da işlev eksik"],
  [/^expected (.+), found (.+)$/, "`$1` beklenirken `$2` bulundu"],
  [/^expected (.+)$/, "bir şey eksik: `$1`"],
  [/^(?:the character )?`(.+)` is not valid in code$/, "burada `$1` yazılamaz"],
  [/^unexpected argument: (.+)$/, "bir işleve tanımadığı bir değer verilmiş: `$1`"],
  [/^unexpected argument$/, "bir işleve fazladan bir değer verilmiş"],
  [/^missing argument: (.+)$/, "bir işlevin değeri eksik: `$1`"],
  [/^unexpected (.+)$/, "olmaması gereken bir şey var: `$1`"],
  [/^unknown variable: (.+)$/, "tanınmayan bir ad var: `$1`"],
  [/^file not found.*?([^/)]+)\)?$/, "bir dosya yerinde yok: `$1`"],
  [/^label `(.+)` does not exist in the document$/, "olmayan bir yere gönderme var: `$1`"],
  [/^failed to decode image.*$/, "bir görsel açılamadı, dosyası bozuk olabilir"],
  [/^failed to load file.*$/, "bir dosya açılamadı"],
  [/^package not found.*$/, "bir paket bulunamadı"],
  [/^failed to download package.*$/, "bir paket indirilemedi, bağlantı kopuk olabilir"],
  [/^dictionary does not contain key "?(.+?)"?$/, "verilerde olmayan bir ad isteniyor: `$1`"],
];

/** `message` in the panel's language; none if that is not known. */
export function inWords(message: string): string | undefined {
  if (get().lang === "en") return message;
  const known = SAID.find(([said]) => said.test(message));
  return known && message.replace(...known);
}

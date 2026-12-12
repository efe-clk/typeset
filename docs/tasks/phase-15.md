# Faz 15 — Bileşen modeli: island'lar

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 13. Faz 14'ten bağımsızdır; tema şablonları island kullanabilsin diye ondan sonra yapılır.

## Bağlam ve sınır

- Faz 9'da tamamlananlar:
  - TS/TSX, npm, `script()`, `data()`.
  - Kod bölme, `modulepreload`, tür denetimi (`tsc`).
  - Sanal `typeset` modülü (`import { data } from "typeset"`).
- Eksik olan: etkileşimli bir bileşeni sayfadaki belirli bir yere bağlamanın kısa, standart ve denetimli yolu.
- **SSR/hydration yok.** Yer tutucunun ilk HTML'i Typst'ten gelir (betik yüklenmeden de anlamlıdır); bileşen tarayıcıda bağlanır.
- CSP kuralı korunur: çalıştırılan satır içi betik yok. Bugünkü Caddy CSP'si `script-src 'self'`; JSON taşıyan `<script type="application/json">` çalıştırılmadığı için serbesttir.

## Sahibin kararları (12.12.2026)

1. **Çerçeve yardımcıları:** Preact, React, Solid, Vue, Svelte ve Web Components (`customElements`), hepsi tam destekle: örnek, tür denetimi, sıcak yenileme ve tarayıcı testi. Vue, Svelte ve Solid kendi derleyicilerini ister; derleyici ayrı süreçte çalışır (KR-15).
2. **Dev'de island düzeyinde sıcak yenileme:** evet (15.7).
3. **Sayfa başına JS boyutu uyarısı:** evet (15.8). Varsayılan kapalı, `site.toml`'da açılır; açılmadıkça hiçbir sınır yoktur.

## Hedef kullanım

```typst
#import "@typeset/web:0.1.0": island

#island("islands/counter.tsx", props: (start: 3), load: "visible")[
  Sayaç yükleniyor… (betik yoksa bu metin görünür)
]
```

```tsx
// assets/islands/counter.tsx
import { mount } from "typeset/islands/preact";

export interface Props { start: number }

function Counter({ start }: Props) { /* … */ }

export default mount(Counter);
```

```tsx
// Çerçevesiz: düz TypeScript
import type { Island } from "typeset";
export interface Props { start: number }
const init: Island<Props> = (el, props, ctx) => {
  const button = el.querySelector("button")!;
  const on = () => { /* … */ };
  button.addEventListener("click", on, { signal: ctx.signal });
};
export default init;
```

Şablonlarda (temalar için):

```jinja
{{ island("islands/search.tsx", props={"lang": page.lang}, load="idle") }}
```

## Adımlar

### 15.1 `island()`: Typst ve şablon

- [x] `@typeset/web` imzası: `island(script, props: (:), load: "load", id: none, class: none, tag: "div", body)`.
- [x] Çıktı:
  ```html
  <div data-island="<n>" data-src="/assets/islands/counter.<özet>.js" data-load="visible">…body…</div>
  <script type="application/json" data-island-props="<n>">{…}</script>
  ```
  `<n>` sayfa içinde sıra numarasıdır (deterministik). JSON kaçışlama mevcut `data()` koduyla yapılır.
- [x] Props kuralları:
  - Typst değerinden JSON'a çevrilir; `datetime` ISO metni olur.
  - İçerik (`content`) ve işlev JSON'a çevrilemez: konumlu hata.
  - Aynı props birden çok island'da kullanılırsa tek JSON bloğunda paylaşılır (büyük veride boyut tasarrufu).
- [x] Betik yolu `script()` ile aynı kurallarla çözülür; olmayan betik konumlu hata verir.
- [x] Şablon işlevi `island(...)` aynı HTML'i üretir. Tema ve site şablonları kullanabilir.
- [x] Island içeren sayfa betiği ve runtime'ı otomatik ekler; aynı betiği kullanan birden çok island tek kez yükler.
- [x] PDF ve paylaşım görseli çıktısında yalnızca `body` görünür.
- [x] İlk iş, teknik risk: Typst'teki `island()` çağrısının **kaynak satırını** HTML öğesine taşımak (15.5'teki hata konumu için).
  - `html.elem` üzerinden gelen öğenin `span`'ı `lib.typ`'yi gösterebilir.
  - Çözüm denenir: çağıranın `span`'ı, ya da `metadata` + `location`.
  - Olmazsa props hatası sayfa dosyası ve island sırasıyla gösterilir ("3. island").
  - Bu sonuç ARCHITECTURE'a yazılır.

**Yapılan (15.1–15.3, 12.12.2026); tanımdan farkları:**

- Teknik risk çözüldü: `island(..args)`'ın Typst `arguments` değeri her argümanın kaynak yerini taşır; hatalar yazarın satırını gösterir.
- Çıktı: `<div data-island="<betik>" data-load="…" data-props="<özet>">`, önünde `<script type="application/json" id="typeset-props-<özet>">`. Sıra numarası yerine props'un özeti kullanılır: aynı props kendiliğinden paylaşılır, şablon ve sayfa island'ları karışmaz.
- Props'taki içerik (`content`) `data()`'da olduğu gibi düz metin olur; yalnızca JSON karşılığı olmayan değerler (işlev…) hatadır.
- Runtime ayrı bir modül adı değildir (`typeset/islands`); `hydrate` `typeset` modülündedir.
- `ctx`'te `initialHtml` de var (15.4'ten).

### 15.2 Runtime

- [x] Gömülü TypeScript modülü `typeset/islands` (runtime):
  - Küçültülmüş ve gzip'li boyutu < 1,5 KB; boyut testle denetlenir.
  - Yalnızca island içeren sayfalara eklenir; diğer sayfalarda sıfır bayt.
- [x] Sözleşme: betiğin `default` dışa aktarımı `init(el, props, ctx)`.
  - `ctx` içeriği: `signal` (AbortSignal, island sökülünce iptal olur), `lang`, `baseUrl`, `id`.
  - `init` isteğe bağlı olarak bir temizleme işlevi döndürür.
  - `init` `Promise` döndürebilir.
- [x] Hata yalıtımı:
  - `init` hatası yakalanır, `console.error`'a öğe ve betik adıyla yazılır; diğer island'lar etkilenmez.
  - Hata alan öğeye `data-island-error` eklenir (stil için).
  - `typeset dev`'de hata ekranına gider (mevcut canlı yenileme kanalı).
- [x] Bağlanan öğeye `data-island-ready` eklenir: CSS ile yükleme durumu gösterilebilir, testler bekleyebilir.
- [x] İç içe island: içteki, dıştakinin `init`'i bittikten sonra bağlanır.

### 15.3 Yükleme stratejileri

| `load` | Ne zaman | Not |
|---|---|---|
| `"load"` | DOM hazır olunca | betiğe `modulepreload` yazılır |
| `"idle"` | `requestIdleCallback` (yoksa `setTimeout`) | `idle-timeout` ms ile üst sınır |
| `"visible"` | ekrana girince (IntersectionObserver) | `margin: "200px"` ile erken yükleme |
| `"media(<sorgu>)"` | medya sorgusu tutunca (`matchMedia`) | ör. `media((min-width: 800px))` |
| `"interaction"` | ilk `pointerenter`, `focusin` ya da `click`'te | ilk tıklama kaybolmaz, bağlandıktan sonra yeniden gönderilir |
| `"manual"` | sayfa betiği `hydrate(el)` çağırınca | `typeset` modülünden |

- [x] Yalnızca `load` stratejisinde `modulepreload` yazılır; diğerleri ağ trafiğini erteler.
- [x] Frontmatter `islands_load` ile sayfanın varsayılan stratejisi değiştirilebilir.
- [x] Geçersiz strateji ya da medya sorgusu: konumlu hata.

### 15.4 Çerçeve yardımcıları (karar 1)

- [x] Sanal modüller:
  - `typeset/islands/preact`, `react`, `solid`, `vue`, `svelte`: `mount(Component)`, `init` döndürür; temizlemede bileşeni söker.
  - `typeset/islands/element`: `define("benim-sayac", init)` bir `customElements` sınıfı üretir.
- [x] Kütüphanenin kendisi sitenin `node_modules`'undan gelir; Typeset paketlemez.
  - Kütüphane kurulu değilse açık bir hata verilir ("`typeset add preact` ile kurun").
- [x] Türler `env.d.ts`'e eklenir; kullanılmayan yardımcı paketlere girmez (kullanmayan siteye maliyeti sıfır).
- [x] Children: Typst `body`'si `props.children` olarak geçmez (SSR yok). Bileşen `el`'in ilk HTML'ini okuyabilir: `ctx.initialHtml`.
- [x] `.vue` ve `.svelte` dosyaları doğrudan island olur (`island("islands/Sayac.svelte")`); `_` ile başlayanlar yalnızca içe aktarılır. `.svelte.ts` rune modülleri ve npm'deki `.svelte` bileşen kütüphaneleri de çalışır.
- [x] Solid'in JSX'i: Solid 2 (`@solidjs/compiler`) ve Solid 1 (`babel-preset-solid`). Hangi `.tsx`'in Solid olduğunu `jsxImportSource` söyler; sitede tek JSX kütüphanesi varsa kendiliğinden seçilir.
- [x] Bileşen stilleri (`scoped`, `module`, `v-bind`, `lang="scss"`) CSP'ye uyan `adoptedStyleSheets` ile sayfaya girer; `url(…)` site varlıklarına çevrilir.
- [x] Derleyici hataları ve Svelte'nin uyarıları dosya ve satırıyla gösterilir; eksik paket ya da çalıştırıcı için ne yapılacağı yazılır.
- [x] Tarayıcı testi: altı aracın hepsi gerçek npm paketleriyle (`typeset-cli/tests/islands.rs`).

**Bilinen sınır:** `.vue`/`.svelte` dosyalarının içindeki betiğin türleri denetlenmez (`tsc` bu dosyaları okuyamaz); yalnızca içe aktardıkları `.ts` dosyaları denetlenir. `<script src>`, `<template src>` ve Vue'da `lang="tsx"` desteklenmez.

### 15.5 Props tür denetimi

- [x] `typeset check` ve `typeset build` (tür denetimi açıkken): Typst'ten gelen props, betiğin beklediği türe karşı denetlenir.
  - Yöntem: her island için, props'u betiğin `default` dışa aktarımının türüne atayan küçük bir `.ts` dosyası üretilir (`typeset-assets/src/props.rs`).
  - Hata, Typst dosyasının satırına eşlenir (15.1'deki risk sonucuna göre).
- [x] Betik tür söylemiyorsa (`any`) denetim bir şey bulmaz; `default` dışa aktarım yoksa hata verilir.
- [x] Denetim önbelleğe girer: props ve betik değişmediyse yeniden yapılmaz.

**Plandan farklar:**
- `Props` dışa aktarmak gerekmez: tür, `default` dışa aktarımın ikinci parametresinden okunur (`mount(Sayac)` bileşenin props türünü taşır).
- `tsc` bu denetim için ayrıca, hiçbir şey yazmadan bir kez daha çalışır: props, sayfalar derlendikten (şablonlar işlendikten) sonra belli olur, betikler ise önce derlenir.
- `.vue` ve `.svelte`: tür dosyanın içinden okunur (`defineProps<…>()`, `let { … }: … = $props()`; `lang="ts"`). Çalışma zamanı bildirimleri (`defineProps({ … })`) ve eski Svelte'nin `export let`'i denetlenmez.
- Şablondaki `island()` da denetlenir; hata, satır yerine sayfanın adresini gösterir.
- `typeset dev`'de uyarıdır (`[scripts] typecheck`).

### 15.6 Island'lar arası iletişim (küçük)

- [x] `typeset` modülünde `channel<T>(ad)`: sayfa içinde yayın ve dinleme (`send`, `listen`). `last` son gönderilen değeri verir: sonradan yüklenen island (`visible`…) önceki değeri kaçırmaz.
  - Örnek: sepete ekle düğmesi ile sepet sayacı.
- [x] Durum yönetimi kütüphanesi yazılmaz; kanal yalnızca olay taşır.

### 15.7 `typeset dev`'de island sıcak yenileme (karar 2)

- [x] Island betiği değişince tarayıcıya `islands` olayı gider; değişenleri sayfanın yeni sürümündeki betik adlarından bulur. `live.js` (runtime'a yalnızca bir bağlantı noktası eklendi):
  1. İlgili island'ların temizleme işlevlerini çağırır ve `signal`'ı iptal eder.
  2. Öğenin ilk HTML'ini geri yükler.
  3. Yeni modülü yükleyip yeniden bağlar.
- [x] Temizleme işlevi döndürmeyen ve `ctx.signal`'ı kullanmayan island'da tam sayfa yenilemeye düşülür. Özel öğe (`customElements`) tanımlayan betikte de: tarayıcı bir adı ikinci kez tanımlatmaz.
- [x] Sayfa betiklerinde (`script()`) davranış bugünkü gibi kalır: tam yenileme.
- [x] Sayfanın geri kalanı (form alanları, kaydırma, öteki island'lar) olduğu gibi kalır; değişen bileşenin içindeki durum (ör. sayacın değeri) baştan başlar.

### 15.8 Betik bütçesi ve rapor (karar 3)

- [x] `typeset build --report` (`check`'te de) sayfa başına JS boyutunu (gzip) ve island sayısını raporlar: en ağır 10 sayfa.
- [x] `site.toml` `[scripts] budget_kb = 50`: aşan sayfa için uyarı, `--strict`'te hata. `typeset dev`'de bakılmaz (betikler küçültülmez).

### 15.9 Belgeler

- [x] `docs/islands.md` (yeni), bölümler:
  - Neden ve ne zaman (sayfa betiğiyle karşılaştırma).
  - `island()`, stratejiler, sözleşme (`init`, `ctx`, temizleme).
  - Çerçeve yardımcıları, props türleri, iletişim kanalı.
  - Erişilebilirlik: yer tutucu içerik anlamlı olmalı; yüklenirken `aria-busy`.
  - Hata ayıklama.
- [x] `docs/scripts.md` ve `docs/templates.md` buna bağlanır.
- [x] `docs/reference/surface.md`: `island()`, şablon işlevi, `typeset/islands/*` modülleri, runtime sözleşmesi, `data-island*` öznitelikleri kararlı yüzeye girer.

## Testler

- [x] Anlık görüntü testleri: `island()` HTML çıktısı (her strateji, paylaşılan props, şablon işlevi).
- [x] Hata testleri: olmayan betik, geçersiz strateji, JSON'a çevrilemeyen props, `Props` uyumsuzluğu ve konumu.
- [x] Runtime boyut testi (< 1,5 KB gzip).
- [x] Chromium uçtan uca testi (`showcase.rs`'deki mevcut Chromium düzeniyle):
  - Her strateji doğru anda bağlanıyor; `visible`, kaydırmadan önce ağdan betik istemiyor.
  - `interaction` ilk tıklamayı kaybetmiyor.
  - Bir island'ın hatası diğerini durdurmuyor.
  - CSP ihlali yok (`securitypolicyviolation` olayı dinlenir).
  - Preact, React ve Solid yardımcılarının her biri bir island bağlıyor.
- [x] Dev testi: island betiği değişince sayfa yenilenmeden yeniden bağlanıyor.
- [x] Tekrarlanabilirlik: island'lı sayfa üç derlemede bayt bayt aynı.
- [x] Showcase:
  - `visible` ile yüklenen Preact bileşeni.
  - `interaction` ile yüklenen düz TS bileşeni.
  - `channel` ile konuşan iki island.

**Testlerin yeri:** HTML çıktısı, hatalar ve tekrarlanabilirlik `typeset-site/tests/islands.rs`; çalıştırıcının boyutu `typeset-site/src/islands.rs`; stratejiler, hata yalıtımı, CSP, altı araç ve `typeset dev` gerçek tarayıcıda `typeset-cli/tests/islands.rs`; showcase'in örnekleri `typeset-cli/tests/showcase.rs`. HTML testleri `insta` yerine doğrudan karşılaştırmadır (dosya adlarındaki özetler çıkarılarak).

## Çıkış kriteri

Hepsi karşılandı (12.12.2026).


- Birkaç satırla TS/TSX bileşeni island olarak bağlanıyor.
- Seçilen stratejiyle yükleniyor ve hata yalıtılıyor.
- Props türü `typeset check`'te denetleniyor.
- Dev'de island sayfa yenilenmeden güncelleniyor.
- Hiçbir sayfada CSP ihlali yok.

## Kapsam dışı

- SSR, sunucuda bileşen çalıştırma, kısmi hydration.
- Durum yönetimi kütüphanesi.
- Island'ları istemci tarafı yönlendirmeyle (SPA) değiştirmek.

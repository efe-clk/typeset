# Etkileşimli parçalar

Bir Typeset sayfası düz HTML'dir: hızlı açılır, betik olmadan da okunur. Bazı yerler ise bir şey yapmalıdır: bir sayaç, bir sınav, bir hesap makinesi, bir sepet. `island()` bir TypeScript betiğini ya da bir Preact, React, Solid, Vue, Svelte bileşenini sayfanın o yerine bağlar ve betiğini ancak gerektiğinde yükletir. Sayfanın geri kalanı düz HTML kalır.

Canlı örnek: [`examples/showcase/`](../examples/showcase/) sitesinin "Etkileşimli parçalar" bölümü (`content/rehber/etkilesimli-parcalar.typ`, `assets/islands/`).

## Ne zaman?

| İhtiyaç | Yol |
|---|---|
| Her sayfada çalışan küçük bir davranış (menü, kopyalama düğmesi) | [Şablonda `script()`](scripts.md#şablonda-script) |
| Bir sayfanın tek bir betiği | [Sayfada `script` ve `data`](scripts.md#sayfada-script-ve-data) |
| Sayfanın belirli bir yerinde duran, değer alan, birden çok kez konabilen parça | `island()` |
| Kullanıcı oraya gelene kadar indirilmemesi gereken ağır kod | `island()`, `load: "visible"` ya da `"interaction"` |

Bileşen derlemede çalıştırılmaz, yalnızca tarayıcıda çalışır (sunucuda çizim, SSR, yoktur). Betik gelene kadar görünen içeriği siz Typst ile yazarsınız.

## İlk parça

1. Betiği `assets/islands/counter.ts`'e yazın:

   ```ts
   import type { Island } from "typeset";

   const init: Island<{ start: number }> = (el, props, { signal }) => {
     let count = props.start;
     const button = document.createElement("button");
     button.textContent = String(count);
     button.addEventListener("click", () => (button.textContent = String(++count)), { signal });
     el.replaceChildren(button);
   };

   export default init;
   ```

2. Sayfaya koyun:

   ```typst
   #import "@typeset/web:0.1.0": island

   #island("islands/counter.ts", props: (start: 3), load: "visible")[
     Sayaç yükleniyor…
   ]
   ```

3. `typeset dev` sayfayı yeniler; sayaç ekrana girince çalışır.

Gövde (`[Sayaç yükleniyor…]`) betik bağlanana kadar görünür. Betik çalışmazsa, PDF'te ve beslemelerde (RSS, Atom, JSON Feed) yalnızca o vardır.

## `island()`

```typst
#island(
  "islands/quiz.tsx",     // assets/ altındaki betik: .ts, .tsx, .vue, .svelte
  props: (level: 2),      // betiğe verilen değerler
  load: "visible",        // ne zaman yükleneceği
  margin: "200px",        // "visible" için: ekrana bu kadar kala yükle
  timeout: 2000,          // "idle" için: en çok bu kadar milisaniye bekle
  id: "quiz",             // öğenin id'si ve sınıfı
  class: "box",
  tag: "section",         // yazılmazsa <div>
  inline: false,          // true: satırın içinde, <span>
)[Betikten önce görünen içerik]
```

Şablonda aynı işlev, aynı adlarla (`inline` yerine `tag="span"`):

```jinja
{{ island("islands/search.tsx", props={"lang": page.lang}, load="idle") }}

{% set body %}<p>Yükleniyor…</p>{% endset %}
{{ island("islands/news.ts", load="visible", body=body) }}
```

`body`'ye düz bir metin verilirse HTML sayılmaz, olduğu gibi yazılır.

- Aynı betik bir sayfada istediğiniz kadar kullanılabilir; bir kez indirilir. Aynı `props` da sayfada bir kez yazılır.
- Parça içinde parça olabilir: içteki, dıştaki hazır olunca başlar.
- Parçası olmayan sayfaya hiçbir şey eklenmez; parçası olana 1,5 KB'tan küçük bir çalıştırıcı girer.

### Ne zaman yüklenir: `load`

| `load` | Betik ne zaman iner ve çalışır | Uygun olduğu yer |
|---|---|---|
| `"load"` (varsayılan) | Sayfa hazır olunca, hemen | Sayfanın üstünde, hemen kullanılacak parça |
| `"idle"` | Tarayıcı boş kalınca, en geç `timeout` milisaniyede | Önemli ama acil olmayan |
| `"visible"` | Ekrana girince, `margin` kadar önce | Sayfanın aşağısındaki grafik, yorumlar |
| `"interaction"` | Fare üstüne gelince, odaklanınca ya da tıklanınca; ilk tıklama kaybolmaz | Düğmeler, açılır kutular |
| `"media((min-width: 800px))"` | Medya sorgusu tutunca | Yalnızca geniş ekranda olan parça |
| `"manual"` | Bir betik `hydrate(el)` çağırınca (`import { hydrate } from "typeset"`) | Kendi koşulunuz |

Bir sayfadaki bütün parçaların varsayılanını frontmatter değiştirir: `#metadata((title: "…", islands_load: "visible"))<frontmatter>`.

### Değerler: `props`

Typst'teki her veri verilebilir: sayı, metin, `true`/`false`, `none` (`null` olur), dizi, sözlük. Tarihler ISO metni (`"2026-12-12"`), içerik (`[…]`) düz metin olur. İşlev gibi karşılığı olmayan bir değer, satırıyla birlikte hatadır.

Betik hangi türü bekliyorsa Typst'ten gelen değer ona karşı denetlenir; `typeset check` ve `typeset build` yanlış bir adı, eksik bir değeri ya da yanlış türü `.typ` dosyasındaki `island()` satırında gösterir. `typeset dev`'de bu bir uyarıdır. Denetim türü şuradan okur:

- `.ts`, `.tsx`: `Island<{ start: number }>` ya da `mount()`'a verilen bileşenin değerleri.
- `.vue`: `defineProps<{ start: number }>()`, `lang="ts"` ile.
- `.svelte`: `let { start }: { start: number } = $props()`, `lang="ts"` ile.

Tür yazılmamışsa denetim yapılmaz. Şablondaki parçalarda hata satırı değil sayfanın adresini gösterir.

## Betiğin sözleşmesi

Betiğin `default` dışa aktarımı bir işlevdir: `init(el, props, ctx)`.

| Ad | Ne |
|---|---|
| `el` | Parçanın öğesi. İçinde Typst'ten gelen içerik vardır; değiştirmek ya da üstüne eklemek size kalmış |
| `props` | `island()`'a verilen değerler; verilmediyse `{}` |
| `ctx.signal` | Parça sökülünce iptal olan `AbortSignal`: `addEventListener`, `fetch` ve `channel().listen`'e verin |
| `ctx.lang` | Parçanın çevresindeki dil (`"tr"`) |
| `ctx.baseUrl` | Sitenin yayınlandığı yol (`/` ya da `/blog/`) |
| `ctx.id` | Öğenin `id`'si, yoksa `""` |
| `ctx.initialHtml` | Öğenin betikten önceki HTML'i |

İşlev `async` olabilir ve bir **temizleme işlevi** döndürebilir: parça sökülürken (`typeset dev` betiği yenilerken) çağrılır. Zamanlayıcı, harita gibi `signal` almayan şeyleri orada durdurun:

```ts
const init: Island = (el) => {
  const timer = setInterval(() => (el.textContent = new Date().toLocaleTimeString()), 1000);
  return () => clearInterval(timer);
};
```

`init` hata verirse yalnızca o parça durur; sayfa ve öteki parçalar çalışmaya devam eder.

## Bileşen kütüphaneleri

Her kütüphanenin `typeset/islands/<ad>` modülünde bir `mount()` işlevi vardır; bileşeni parçaya çevirir. Kütüphanenin kendisi sitenin npm paketidir ([npm paketleri](scripts.md#npm-paketleri)).

| Kütüphane | Kurulum | Derlemede Node.js, Bun ya da Deno |
|---|---|---|
| Preact | `typeset add preact` | gerekmez |
| React | `typeset add react react-dom` ve `typeset add -D @types/react @types/react-dom` | gerekmez |
| Web Components | yok | gerekmez |
| Solid 2 | `typeset add solid-js @solidjs/web` ve `typeset add -D @solidjs/compiler` | gerekir |
| Solid 1 | `typeset add solid-js@1` ve `typeset add -D @babel/core@7 babel-preset-solid@1` | gerekir |
| Vue | `typeset add vue` | gerekir |
| Svelte | `typeset add svelte` | gerekir |

Son dördünün kendi derleyicisi vardır; Typeset onu ayrı bir süreçte çalıştırır. Hangi çalıştırıcının kullanılacağı [`[hooks] runtime`](configuration.md#hooks) ile seçilir; Typeset'in Docker imajında Node.js hazırdır.

Bir karar veremiyorsanız: küçük parçalar için düz TypeScript ya da Preact en hafif olanlardır.

### Preact, React, Solid

```tsx
// assets/islands/counter.tsx
import { useState } from "preact/hooks";
import { mount } from "typeset/islands/preact";

function Counter({ start }: { start: number }) {
  const [count, setCount] = useState(start);
  return <button onClick={() => setCount(count + 1)}>{count}</button>;
}

export default mount(Counter);
```

React'te `"react"` ve `"typeset/islands/react"`, Solid'de `"solid-js"` ve `"typeset/islands/solid"` içe aktarılır.

`package.json`'da bu üçünden yalnızca biri varsa JSX kendiliğinden onundur. Birden çoğu varsa dosyanın başına yazın: `/** @jsxImportSource preact */` (`react`, `solid-js`, Solid 2'de `@solidjs/web`), ya da `tsconfig.json`'daki `jsxImportSource`'u verin.

### Vue ve Svelte

Dosyanın kendisi parçadır, `mount()` yazmak gerekmez:

```vue
<!-- assets/islands/Counter.vue -->
<script setup lang="ts">
import { ref } from "vue";
const props = defineProps<{ start: number }>();
const count = ref(props.start);
</script>
<template><button @click="count++">{{ count }}</button></template>
<style scoped>button { font-weight: bold; }</style>
```

```svelte
<!-- assets/islands/Counter.svelte -->
<script lang="ts">
  let { start }: { start: number } = $props();
  let added = $state(0);
</script>
<button onclick={() => added++}>{start + added}</button>
<style>button { font-weight: bold; }</style>
```

```typst
#island("islands/Counter.svelte", props: (start: 3))[3]
```

- Yalnızca başka bileşenlerin kullandığı dosyanın adı `_` ile başlar (`_Label.vue`); ayrıca yayınlanmaz.
- Stiller sayfaya [güvenlik ayarlarına](deploy.md) uyan yoldan girer. `lang="scss"` için: `typeset add -D sass`.
- `url(…)` ile verilen dosyalar `assets/`'te aranır, yayınlanan adlarına çevrilir.

### Web Components

Tarayıcının kendi öğeleri; paket gerekmez:

```ts
// assets/islands/counter.ts
import { mount } from "typeset/islands/element";

class Counter extends HTMLElement {
  start = 0;
  connectedCallback() {
    const button = document.createElement("button");
    button.textContent = String(this.start);
    button.addEventListener("click", () => (button.textContent = String(++this.start)));
    this.append(button);
  }
}
customElements.define("my-counter", Counter);

export default mount<{ start: number }>("my-counter");
```

`mount()` öğeyi oluşturur ve değerleri özellik olarak verir. `define("my-note", init)` ise bir `init` işlevinden öğe yapar; değerleri öğenin `data-` öznitelikleridir.

### Değerleri bileşene uydurmak

`mount()`'un ikinci argümanı `island()`'ın değerlerinden bileşeninkileri üretir; `ctx` de oradadır:

```tsx
export default mount(Chart, (props: { day: string }, ctx) => ({
  day: new Date(props.day),
  lang: ctx.lang,
}));
```

## Parçaların birbiriyle konuşması: `channel`

```ts
// assets/islands/_cart.ts: iki parçanın da içe aktardığı dosya
import { channel } from "typeset";
export const cart = channel<number>("cart");
```

```ts
// gönderen
cart.send((cart.last ?? 0) + 1);

// dinleyen
const show = (count: number) => (el.textContent = `${count} ürün`);
if (cart.last !== undefined) show(cart.last);
cart.listen(show, { signal });
```

- Aynı adı kullanan bütün parçalar ve sayfa betikleri aynı kanaldadır.
- `last` son gönderilen değerdir: sonradan yüklenen bir parça (`"visible"`, `"interaction"`) önceki değeri böyle öğrenir.
- `listen` dinlemeyi bitiren bir işlev döndürür; `{ once: true }` bir kez dinler.
- Kanal yalnızca açık sayfadadır; sayfa değişince ya da yenilenince boşalır.

## Erişilebilirlik ve görünüş

- **Gövde anlamlı olsun.** "Yükleniyor…" yerine, olabiliyorsa içeriğin kendisini yazın: grafik için tablo, sınav için sorular ve yanıtlar. Betik çalışmasa da okur bir şey kaybetmez.
- **Yüklenirken.** Gövdede yalnızca bir bekleme yazısı varsa onu `aria-busy` ile işaretleyin; bileşen yerine geçince işaret de gider:

  ```typst
  #island("islands/chart.ts", load: "visible")[
    #html.elem("p", attrs: ("aria-busy": "true"))[Grafik yükleniyor…]
  ]
  ```
- **Değişeni duyurun.** Kendiliğinden değişen yazının öğesine `role="status"` verin; ekran okuyucular yeni değeri okur.
- **Gerçek düğme kullanın** (`<button>`, `<input>`); klavyeyle de çalışırlar.
- **Yer ayırın.** Bileşen gövdeden büyükse sayfa kayar; CSS ile `min-height` verin.

Parçanın durumu CSS'te seçilebilir:

```css
[data-island]:not([data-island-ready], [data-island-error]) { opacity: 0.6; } /* henüz hazır değil */
[data-island-error] { outline: 1px solid red; } /* betiği hata verdi */
```

## `typeset dev`'de

Parçanın betiğini değiştirince yalnızca o parça yenilenir: sayfa, kaydırma yeri, form alanları ve öteki parçalar olduğu gibi kalır. Değişen parça baştan başlar (sayaç ilk değerine döner).

Bunun için parça kendini temizleyebilmelidir: temizleme işlevi döndürür ya da `ctx.signal`'ı kullanır (`mount()` bunu kendisi yapar). İkisi de yoksa, ya da betik bir özel öğe tanımlıyorsa (`customElements.define`), bütün sayfa yenilenir.

## Hata ayıklama

| Belirti | Bakılacak yer |
|---|---|
| Yalnızca gövde görünüyor | Öğeye bakın: `data-island-ready` yoksa betik henüz yüklenmedi (`load`'a bakın), `data-island-error` varsa hata verdi |
| `data-island-error` | Tarayıcının konsolunda betiğin adı ve hata yazar; `typeset dev`'de hata sayfanın üstünde de görünür |
| `"manual"` parça hiç başlamıyor | Sayfada `hydrate(el)` çağıran bir betik olmalı |
| "needs the npm package" | Hata, yazılması gereken `typeset add` komutunu söyler |
| Node.js, Bun ya da Deno bulunamadı | Vue, Svelte ve Solid için biri kurulu olmalı |
| Sayfa ağırlaştı | `typeset build --report` sayfa sayfa betik boyutunu gösterir ([Betik raporu](commands.md#betik-raporu)); [`[scripts] budget_kb`](configuration.md#scripts) sınır koyar |

## Sınırlar

- Bileşenler yalnızca tarayıcıda çalışır; derlemede HTML'e çevrilmezler (SSR yoktur).
- `.vue` ve `.svelte` dosyalarının **içindeki** kodun türleri denetlenmez; `island()`'dan gelen değerler ve içe aktarılan `.ts` dosyaları denetlenir.
- Vue'nun `defineProps({ … })` biçimi ve eski Svelte'nin `export let`'i için değer denetimi yoktur.
- `<script src>`, `<template src>` ve Vue'da `lang="tsx"` desteklenmez.

# TypeScript betikleri

Sitenin tarayıcıda çalışan kodu (bir düğme, bir grafik, bir harita) TypeScript ile yazılır. Typeset betikleri TypeScript'in kendi derleyicisiyle (`tsc` 7) denetler, JavaScript'e çevirir, içe aktardıklarını (`import`) birleştirir, kullanılmayan kodu atar ve `minify` açıksa küçültür. Node.js gerekmez.

Örnek: [`examples/showcase/`](../examples/showcase/) sitesinin teması her kod bloğuna "Kopyala" düğmesi ekler (`themes/default/assets/js/main.ts`), "TypeScript betikleri" bölümü de Typst'ten aldığı veriden bir grafik çizer (`content/rehber/betikler.typ`, `assets/js/grafik.ts`).

## İlk betik

1. Betiği `assets/` altına yazın, örneğin `assets/js/main.ts`:

   ```ts
   const yil = new Date().getFullYear();
   document.querySelector("footer")?.append(` · ${yil}`);
   ```

2. Şablonda bağlayın (`templates/base.html` ya da temanın şablonu, `<head>` içinde):

   ```jinja
   {{ script('js/main.ts') }}
   ```

3. `typeset dev` sayfayı yeniler; betik çalışır.

`typeset create` ile kurulan sitelerde kökte bir `tsconfig.json` hazırdır; düzenleyiciler (VS Code gibi) betikleri Typeset gibi görür, hataları yazarken gösterir. Eski bir sitede yoksa aşağıdaki [`tsconfig.json`](#tsconfigjson) örneğini kopyalayın.

## Şablonda: `script()`

```jinja
{{ script('js/main.ts') }}
```

şunu yazar:

```html
<link rel="modulepreload" href="/assets/chunks/_ortak.8e21c0f4a1.js">
<script type="module" src="/assets/js/main.4f1c2a9b7d.js"></script>
```

- Şablonda `.ts` adıyla bağlanır, adres `.js` olur ve içerik özetini taşır: `js/main.ts` → `/assets/js/main.4f1c2a9b7d.js`. Dosya değişince adı da değişir; tarayıcılar dosyayı gönül rahatlığıyla uzun süre saklayabilir. Yalnızca adresi gerekirse `{{ asset('js/main.ts') }}`.
- Sitenin `assets/` klasörü ile temanın `themes/<ad>/assets/` klasörü birlikte okunur; sitenin dosyası temanın aynı yoldaki dosyasının yerine geçer.
- Bir sayfa aynı betiği ya da parçayı iki kez isterse (şablon ve sayfa) bir kez yüklenir.

## Sayfada: `script` ve `data`

Bir betik yalnızca bazı sayfalarda gerekiyorsa (bir grafik, bir harita) şablona değil sayfaya eklenir. Typst'teki veri de betiğe böyle verilir:

```typst
#import "@typeset/web:0.1.0": script, data

#data("grafik", (baslik: "Satışlar", degerler: (3, 1, 4)))
#script("js/grafik.ts")
```

- `script("js/grafik.ts")`: `assets/js/grafik.ts`'i bu sayfaya ekler, çağrıldığı yere; şablondaki `script()` gibi yazılır. Aynı betik sayfaya bir kez eklenir. Frontmatter'daki `scripts: "js/grafik.ts"` (ya da bir liste) de aynısını yapar, sayfanın sonuna.
- `data("grafik", değer)`: değeri sayfaya JSON olarak yazar (`<script type="application/json" id="typeset-data-grafik">`). Değer metin, sayı, `true`/`false`, `none`, dizi ve sözlük olabilir; içerik düz metne, `datetime` `2026-12-01` gibi metne dönüşür (frontmatter'daki gibi). Ad harf, rakam, `-` ve `_`'dir; bir sayfada her ad bir kez kullanılır.
- Betik veriyi Typeset'in verdiği `typeset` modülüyle, türüyle okur:

  ```ts
  import { data } from "typeset";

  const grafik = data<{ baslik: string; degerler: number[] }>("grafik");
  ```

  Sayfada o adla veri yoksa `data()` hata fırlatır. Worker'larda sayfa olmadığı için kullanılamaz.
- Sayfaya koleksiyondan veri verirseniz türü hazırdır: `#data("yazilar", collection("yazilar"))` için

  ```ts
  import { data, type CollectionPage } from "typeset";

  const yazilar = data<CollectionPage<"yazilar">[]>("yazilar");
  console.log(yazilar[0]?.title, yazilar[0]?.frontmatter.seviye);
  ```

  `frontmatter`'ın alanları koleksiyonun [şemasından](content.md#şemalar-alanları-denetlemek) gelir; şeması yoksa türleri `unknown`'dır. Koleksiyonda olmayan sayfalar (`page()`, `pages()`) için `PageData`.
- Aynı modül temanın ayarlarını da verir, temanın şemasından gelen türleriyle: `import { theme } from "typeset"`; `theme.options.sidebar`. Site tema kullanmıyorsa `theme` `null`'dır ([Temalar](themes.md#ayarları-kullanmak)).
- Betik sayfanın bir öğesini doldurabilir; Typst'in `html` modülüyle ona bir `id` verin. Betik çalışmazsa içindeki kalır:

  ```typst
  #html.elem("div", attrs: (id: "grafik"))[#table(...)]
  ```
- Beslemelerde (RSS, Atom, JSON Feed) betikler yer almaz; PDF'te `script` ve `data`'nın etkisi yoktur.
- Olmayan bir betik dosyası ya da bir sayfada aynı adla iki `data` derlemeyi durdurur.

## Veri dosyaları: `typeset/data/…`

`data/` klasöründeki [veri dosyaları](content.md#veri-dosyaları-data-file) betiklere adlarıyla içe aktarılır:

```ts
import ekip from "typeset/data/ekip"; // data/ekip.toml

const adlar = ekip.uyeler.map((uye) => uye.ad);
```

- Veri derlemede betiğin içine yazılır; tarayıcı ayrıca bir dosya indirmez. Büyük bir dosyanın tamamı sayfaya iner: yalnızca birkaç değer gerekiyorsa onları sayfadan [`data()`](#sayfada-script-ve-data) ile verin. İçe aktarılan her şey ziyaretçilere açıktır.
- Türü dosyanın [şemasından](content.md#veri-dosyası-şeması), şeması yoksa verinin kendisinden çıkarılır: `uye.adi` gibi yanlış bir alan, satırıyla tür hatasıdır. Bazı öğelerde olmayan bir alan isteğe bağlıdır (`gorev?: string`).
- Alt klasör adın parçasıdır: `typeset/data/kurum/birimler`. Tarihler `2024-03-01` gibi metindir; CSV'de şemasız her değer metindir.
- Olmayan bir dosya hatadır ve var olan adları listeler.

## Dosyalar ve içe aktarma

- **Yalnızca içe aktarılan dosyalar:** adı `_` ile başlayan (`_yardimci.ts`) ve `.d.ts` dosyaları ayrıca yayınlanmaz, onları içe aktaran betiklere girer.
- **Ortak parçalar:** birden çok betiğin kullandığı kod bir kez, ayrı bir parça olarak yayınlanır (`/assets/chunks/`); `script()` bu parçaları `modulepreload` ile önceden yükletir, tarayıcı hepsini aynı anda indirir.
- **Sonradan yüklenen kod:** `await import("./_agir.ts")` ile yazılan kod ayrı bir parçadır ve yalnızca o satır çalışınca indirilir.
- **Worker'lar:** `new Worker(new URL("./_is.ts", import.meta.url), { type: "module" })`. `_is.ts` kendi başına bir betik olarak derlenir, adres yayınlanan adı olur.
- **JSON:** `import ayarlar from "./_ayarlar.json"` veriyi betiğin içine koyar (türleriyle).
- **WebAssembly:** `new URL("../wasm/_topla.wasm", import.meta.url)` dosyayı yayınlar ve adresini verir: `WebAssembly.instantiateStreaming(fetch(url))`. Adı `_` ile başlamazsa dosya bir de olduğu gibi yayınlanır.
- İçe aktarmada uzantı yazılabilir de yazılmayabilir de: `import { x } from "./_y"` ya da `"./_y.ts"`.
- **TSX:** `.tsx` dosyaları da derlenir (`{{ script('js/uygulama.tsx') }}`). JSX'in hangi kütüphaneyle çalışacağını `tsconfig.json`'daki `jsx` ve `jsxImportSource` söyler; `"jsx": "react-jsx"` kullanılır (`"preserve"` olmaz, çünkü JSX'i Typeset'in kendisi derler). Örneğin Preact için `typeset add preact` ve `"jsxImportSource": "preact"`; React ve Solid de böyle. Bileşeni sayfaya yerleştirmenin hazır yolu, Vue ve Svelte dahil: [Etkileşimli parçalar](islands.md). Kütüphane olmadan `paths` ile sitedeki bir dosya da gösterilebilir.
- **Bilinçli olarak yalnızca TypeScript:** `.js` dosyaları derlenmez, diğer dosyalar gibi olduğu gibi yayınlanır.

## Tür hataları

- **Tür hataları `typeset check` ve `typeset build`'i durdurur**, dosya ve satırla: `assets/js/main.ts:2:24: Argument of type 'number' is not assignable to parameter of type 'string'. (TS2345)`.
- `typeset dev`'de aynı hata uyarı olarak görünür, betik yine çalışır; yazarken sayfa bozulmaz.
- Bu, `site.toml`'daki [`[scripts] typecheck`](configuration.md#scripts) ile değişir: `"always"` `typeset dev`'de de durdurur, `"off"` türleri hiç denetlemez.
- Sözdizimi hatası ya da bulunamayan bir dosya her zaman durdurur.

## `tsconfig.json`

Sitenin kökünde bir `tsconfig.json` varsa Typeset onu TypeScript'in okuduğu gibi okur (yorumlar, `extends`, sondaki virgüller dahil). Yazılmayan ayarlarda Typeset'in varsayılanları geçerlidir: `"strict": true`, `"target": "es2022"`, `"lib": ["es2023", "dom", "dom.iterable"]`. Ayarlardaki bir yanlış dosya ve satırla derlemeyi durdurur.

`typeset create`'in yazdığı başlangıç dosyası: Typeset'in ayarları ve düzenleyicinin betikleri Typeset gibi görmesi için gerekenler.

```jsonc
{
  "compilerOptions": {
    "target": "es2022",
    "lib": ["es2023", "dom", "dom.iterable"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "resolveJsonModule": true,
    "rewriteRelativeImportExtensions": true,
    "noEmit": true,
    "strict": true,
    "skipLibCheck": true,
    "forceConsistentCasingInFileNames": true,
    "types": []
  },
  "include": ["assets", "themes/*/assets", ".typeset/scripts/env.d.ts"]
}
```

- **`paths` kısayolları** çalışır: `"paths": { "@/*": ["./assets/js/*"] }` ile `import { x } from "@/_yardimci"`. Yollar `assets/`'e ya da temanın `assets/`'ine gösterebilir; sitenin dosyası temanınkinin yerine geçtiği için ikisi de aynı yerdir.
- Dosyaların nerede bulunduğunu ve nereye yazıldığını Typeset belirler; şu ayarlar yok sayılır: `module`, `moduleResolution`, `rootDir`, `outDir`, `outFile`, `noEmit`, `baseUrl`, `rootDirs`, `declaration…`, `sourceMap…`, `composite`, `incremental`, `allowImportingTsExtensions`. Bu sayede editör için yazılan `"noEmit": true` gibi ayarlar sorun çıkarmaz.
- `include`'daki `.typeset/scripts/env.d.ts`: Typeset her derlemede `import.meta.env`'in ve `typeset` modülünün türlerini bu dosyaya yazar; düzenleyici de onları böylece tanır.

## `import.meta.env`

`site.toml`'daki `[scripts] env` değerleri ve Typeset'in verdikleri (`TYPESET_ENV`, `DEV`, `BASE_URL`), türleriyle:

```ts
if (import.meta.env.DEV) {
  console.log("typeset dev'de çalışıyor");
}
const adres = import.meta.env.API_URL;
```

Değerler derlemede betiğe yazılır; yayında kullanılmayan dallar hiç yer almaz. Ayrıntılar ve profil başına değerler: [yapılandırma](configuration.md#scripts).

## npm paketleri

```sh
typeset add canvas-confetti
typeset add -D @types/canvas-confetti
```

```ts
import confetti from "canvas-confetti";
```

- Node.js gerekmez: `typeset add`, `typeset remove` ve `typeset install` ([komutlar](commands.md#typeset-install)) paketleri npm deposundan indirir, `package.json`'a ve npm'in kilit dosyasına (`package-lock.json`) yazar.
- Paketin tarayıcı için olan sürümü seçilir (`package.json`'daki `exports` ve `browser` alanları), CommonJS paketler de çalışır, kullanılmayan kodu atılır. Paketlerin geliştirme kodu (`process.env.NODE_ENV`) yayında yer almaz.
- Türler paketin kendisinden ya da `@types/…`'tan gelir.
- npm, pnpm, yarn ya da bun ile kurulmuş bir `node_modules/` da olduğu gibi kullanılır.
- **Lisanslar:** betiklere giren paketlerin adı, sürümü, lisansı ve lisans metni `/assets/scripts-licenses.txt`'de toplanır; sitenin altbilgisinden bağlantı verilebilir.

## `typeset dev`'de

- Betikler yalnızca kendileri, ayarları ya da paketleri değişince yeniden derlenir; yalnızca bir sayfa değiştiyse TypeScript hiç çalışmaz.
- Betik değişince sayfa kendiliğinden yenilenir ([etkileşimli parçalarda](islands.md#typeset-devde) yalnızca parça); derleme hatası tarayıcıdaki hata ekranında dosya ve satırıyla görünür.
- **Kaynak haritası (source map):** tarayıcının geliştirici araçları hatayı ve adım adım çalıştırmayı `.js`'te değil `.ts` dosyasında, kendi satırında gösterir (`/assets/js/main.ts` gibi). `typeset build`'de kaynak haritası yazılmaz.

## Güvenlik

- Betikler hazır yayın ayarlarındaki `Content-Security-Policy` ile çalışır ([yayına almak](deploy.md)): hepsi sitenin kendi dosyasıdır, sayfada çalıştırılan satır içi betik yoktur, `data()` yalnızca okunan JSON'dur.
- **`integrity`:** `[scripts] integrity = true` ile her betik ve önceden yüklenen parçası `integrity="sha384-…"` taşır; tarayıcı yolda değiştirilmiş bir dosyayı çalıştırmaz ([yapılandırma](configuration.md#scripts)).
- Sayfaya `raw-html` ya da `html.elem` ile yazılan `<script>` bu ayarlarla çalışmaz; betiği `assets/`'e koyup `script()` ile ekleyin.

## Hız ve tekrarlanabilirlik

- Aynı kaynaklar, nerede ve kaç kez derlenirse derlensin bayt bayt aynı dosyaları verir (aynı adlar, aynı içerik).
- Derlenen betikler `.typeset/cache/scripts/`'te saklanır; kaynaklar, ayarlar ve paketler değişmedikçe bir sonraki `typeset build` TypeScript'i hiç çalıştırmaz. `--no-cache` bunu kapatır, `typeset clean` siler.

## TypeScript'in kendisi

- TypeScript ilk gerektiğinde Microsoft'un npm'deki resmi paketinden bir kez indirilir (yaklaşık 28 MB, özeti denetlenir) ve `~/.cache/typeset/typescript/`'e konur.
- `--offline` derlemede indirilmez; önceden bir kez ağla derleyin.
- `.ts` dosyası olmayan sitede hiçbir şey indirilmez.
- Typeset'in Docker imajında TypeScript hazırdır, hiç indirilmez ([yayına almak](deploy.md)).

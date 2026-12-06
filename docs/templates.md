# Şablonlar ve temalar

Typst sayfanın **içeriğini** üretir; şablonlar onu bir sayfa iskeletinin (üst bilgi, menü, alt bilgi) içine koyar; CSS de görünüşü belirler. Şablon yazmadan da site çalışır: `tfw`'nin içinde sade, erişilebilir şablonlar vardır.

## `default` teması

[`examples/showcase/themes/default/`](../examples/showcase/themes/default/) her sitede kullanılabilecek hazır bir temadır:

- açık ve koyu renk şeması (ziyaretçinin sistemine göre);
- bütün renklerde WCAG AA okunabilirlik karşıtlığı;
- Türkçe ve İngilizce arayüz metinleri;
- etiketler, sayfalama, yazarlar, içindekiler ve çeviri bağlantıları.

Kullanmak için klasörü sitenize kopyalayın ve `site.toml`'a yazın:

```sh
mkdir -p themes
cp -r <typst-for-web>/examples/showcase/themes/default themes/
```

```toml
theme = "default"
```

Temalar şimdilik böyle kopyalanır; `tfw new --theme` ileride gelecek.

## Şablonlar nerede aranır?

Bir şablon sırasıyla şu yerlerde aranır; ilk bulunan kullanılır:

1. sitenin `templates/` klasörü,
2. temanın `themes/<ad>/templates/` klasörü,
3. `tfw`'nin içindeki şablonlar.

Böylece temanın tek bir dosyasını değiştirmek için aynı adla `templates/`'e kendi dosyanızı koymanız yeter. Örnek: `templates/partials/footer.html` yalnızca alt bilgiyi değiştirir.

| Şablon | Hangi sayfalar |
|---|---|
| `page.html` | Bütün sayfalar (frontmatter'da başka `template` yoksa) |
| `collection.html` | Koleksiyon liste sayfaları |
| `taxonomy.html` | Bir taksonominin bütün terimleri (`/tags/`) |
| `term.html` | Bir terimin sayfaları (`/tags/typst/`) |
| `404.html` | Üretilen 404 sayfası |
| `og.typ` | Paylaşım görselleri (Typst; [aşağıda](#paylaşım-görselleri-ogtyp)) |
| `base.html` | Diğerlerinin genişlettiği iskelet |

## Şablon dili

Şablonlar [Jinja](https://jinja.palletsprojects.com/en/stable/templates/) dilindedir (Rust'taki karşılığı minijinja).

```jinja
{% extends "base.html" %}
{% block main %}
<article>
  <h1>{{ page.title }}</h1>
  {% if page.date %}
  <time datetime="{{ page.date }}">{{ page.date | date("[day].[month].[year]") }}</time>
  {% endif %}
  {{ page.content }}
</article>
{% endblock %}
```

- Değerler HTML için güvenli hale getirilir (`<` → `&lt;`). Sayfanın içeriği `page.content` olduğu gibi yazılır.
- Tanımsız bir değeri kullanmak hatadır (yazım hatası gözden kaçmasın diye). İsteğe bağlı değerler için `{% if page.summary %}`, `x is defined` ya da `x | default("...")` kullanın.
- Şablon hataları derlemenin başında, dosya ve satırla gösterilir.

### Kendi `base.html`'iniz

`<head>`'in SEO bölümünü (açıklama, kanonik adres, Open Graph, Twitter, JSON-LD, besleme bağlantıları, `hreflang`) ve matematik içeren sayfalarda matematik fontunu `tfw` yazar. Kendi `base.html`'inizde bunu içeri alın:

```jinja
<head>
<meta charset="utf-8">
<title>{{ page.title }} · {{ site.title }}</title>
<link rel="stylesheet" href="{{ asset('css/main.css') }}">
{% include "tfw/head.html" %}
</head>
```

Böylece `tfw`'ye eklenen yeni SEO özellikleri temanıza kendiliğinden gelir.

## Şablonlarda kullanılabilenler

| Ad | İçinde ne var |
|---|---|
| `site` | `title`, `author`, `base_url`, `default_lang`, `languages`, `menus`, `extra`, `taxonomies`; `title` ve `menus` sayfanın dilindekilerdir |
| `page` | `title`, `url`, `permalink` (tam adres), `date`, `updated`, `summary`, `authors`, `lang`, `terms` ve `term_links` (taksonomiye göre: `page.term_links.tags` → `name`, `url`), `translation_key`, `translations` (öteki dillerdeki sürümler: `lang`, `url`, `title`), `alternates` (`hreflang` için bütün diller), `frontmatter` (serbest alanlar dahil), `content` (sayfanın HTML'i), `toc` (başlıklar), `canonical`, `seo`, `json_ld`, `pdf` (sayfanın PDF sürümünün adresi; yoksa boş), `math` (sayfada MathML varsa matematik fontunun ve stilinin adresi: `font`, `css`; `tfw/head.html` bunları yükler) |
| `pages` | Bütün sayfalar (her biri `page` gibi; `content` hariç) |
| `lang` | Sayfanın dili |
| `home` | Sayfanın dilindeki ana sayfanın adresi (`/en/`); o dilin ana sayfası yoksa `/` |
| `collections` | Sayfanın dilindeki koleksiyonların sıralı sayfaları: `{% for p in collections.yazilar %}` |
| `taxonomies` | Taksonomiler: `taxonomies.tags.terms` (`name`, `slug`, `url`, `count`) |
| `feeds` | Bu sayfayla ilgili beslemeler: `title`, `type`, `format`, `url` |
| `collection` | Liste sayfasında: `name`, `title`, `url`, `pages` |
| `paginator` | Sayfalanmış listede: `number`, `total`, `pages` (bu sayfadakiler), `previous`, `next`, `urls` |
| `taxonomy`, `term` | Taksonomi ve terim sayfalarında |

`page.toc` iç içe başlık listesidir: her biri `level`, `id`, `title`, `number`, `children`.

### Fonksiyonlar ve filtreler

| Yazım | Ne yapar |
|---|---|
| `url("/hakkinda/")` | Site alt yoldaysa yolu ekler (`/blog/hakkinda/`) |
| `url("/hakkinda/", absolute=true)` | Tam adres |
| `asset("css/main.css")` | `assets/`'teki dosyanın yayın adresi (`/assets/css/main.d784ff6b8f.css`). Olmayan dosya hatadır |
| `x \| date("[day].[month].[year]")` | Tarih biçimi; Typst'in `display` biçimiyle aynı. Biçimsiz: `2026-12-01` |
| `x \| date("[day padding:none] [month repr:long] [year]")` | `3 Aralık 2026`: `padding:none` baştaki sıfırı atar; `[month repr:long]` ve `[month repr:short]` ay adını sayfanın dilinde yazar |
| `t("next")` | Arayüz sözcüğü, sayfanın dilinde (aşağıda) |

### Arayüz sözcükleri: `i18n/`

Şablonlardaki sabit sözcükler ("Sonraki", "İçindekiler") her dil için bir dosyada durur:

```toml
# i18n/tr.toml
next = "Sonraki"
count = "{n} yazı"
date = "[day padding:none] [month repr:long] [year]"

[nav]
home = "Ana sayfa"
```

```jinja
{{ t("next") }}  {{ t("nav.home") }}  {{ t("count", n=3) }}  {{ page.date | date(t("date")) }}
```

- Sözcük önce sitenin `i18n/<dil>.toml`'unda, sonra temanın `themes/<tema>/i18n/<dil>.toml`'unda aranır. Temanın sözcüklerinden birini değiştirmek için sitenin dosyasına yalnızca onu yazın.
- `en-GB` gibi bir dil, kendi dosyasında bulunamayan sözcüğü `en.toml`'da arar.
- Bulunamayan sözcük derlemeyi durdurur ve hangi dosyaya ekleneceğini söyler. Yeni bir dil eklediğinizde temanın sözcüklerini o dil için yazmanız gerekir.
- Ay adları (`months.long`, `months.short`) ve hazır 404 sayfasının sözcükleri (`not_found.title`, `not_found.text`, `not_found.home`) Türkçe ve İngilizce olarak `tfw`'de hazırdır. Başka bir dilde ay adı kullanıyorsanız on iki adı listeleyin: `months.long = ["Januar", "Februar", …]`.

## Site içi arama

`tfw build` her derlemede sitenin arama indeksini [Pagefind](https://pagefind.app) ile üretir (`[build] search = false` kapatır). Arama ziyaretçinin tarayıcısında çalışır; sunucu gerekmez.

- **Arama kutusu:** `{% include "tfw/search.html" %}` arama kutusunu koyar (`default` teması başlıkta gösterir). Kutunun yazıları sayfanın diline göre kendiliğinden çevrilir (`Araştır`, `Search`). Arama kapalıysa bu parça bir şey yazmaz; şablonlarda `search` değişkeni de boştur.
- **Neler aranır:** Sayfa olarak yazılmış her `.typ` dosyası. Liste, etiket ve 404 sayfaları, `noindex: true` olan sayfalar ve kanonik adresi başka yeri gösteren sayfalar aranmaz.
- **Her dil ayrı aranır:** Türkçe sayfadaki kutu Türkçe sayfaları, İngilizce sayfadaki İngilizceleri bulur. Türkçe ekler de tanınır: "tablolarda" araması "Tablolar" başlıklı sayfayı bulur.
- **Sayfanın hangi kısmı:** `data-pagefind-body` işaretli öğenin içi (gömülü `base.html` ve `default` teması bunu `<main>`'e koyar); işaret yoksa bütün `<body>`. İçindekiler tablosu gibi aranmaması gereken kısımlara `data-pagefind-ignore` ekleyin.
- **Görünüm:** Kutu, `--pf-` ile başlayan CSS değişkenleriyle temaya uydurulur (`--pf-text`, `--pf-background`, `--pf-border`…). Örnek: `default` temasının `_layout.css` dosyası.

## Paylaşım görselleri: `og.typ`

Bağlantı paylaşıldığında (WhatsApp, X, LinkedIn) görünen görsel her sayfa için ayrı çizilebilir. `site.toml`'da açın:

```toml
[build]
og_images = true
```

- **Hangi sayfalar:** Kendi `image`'ı olmayan her sayfa. `image` yazılmış sayfa onu kullanır. Liste, etiket ve 404 sayfaları `[seo] image`'ı kullanır.
- **Şablon:** Önce sitenin `templates/og.typ` dosyasına, sonra temanın `templates/og.typ` dosyasına bakılır. İkisi de yoksa tfw'nin kendi sade şablonu kullanılır: açık zeminde site adı, sayfa başlığı, özet ve alan adı.
- **Şablon nasıl yazılır:** Sıradan bir Typst dosyasıdır. Sayfayı, bir sayfanın yaptığı gibi `@tfw/web` ile okur. Sayfa 600 × 315 pt'dir ve 1200 × 630 piksel PNG olarak kaydedilir. `#set page(...)` ile boyutu ya da zemini değiştirebilirsiniz; görsel her zaman sayfa boyutunun iki katı piksel olur. Yalnızca ilk sayfa kullanılır.

  ```typst
  // `page` adı Typst'in kendi `page` fonksiyonunu örteceği için paketi bir adla alın.
  #import "@tfw/web:0.1.0" as tfw

  #set page(fill: rgb("#16181d"))
  #set text(fill: white, size: 14pt)

  #text(weight: "bold", tfw.site.title)
  #v(1fr)
  #text(size: 34pt, weight: "bold", tfw.page().title)
  ```

  Şablon dosya da okuyabilir: `image("../assets/images/logo.svg")`, `read(...)`. `default` temasının `templates/og.typ` dosyası etiketleri ve tarihi de gösteren tam bir örnektir.
- **Nereye yazılır:** `/og/` altına, sayfanın adresiyle ve içeriğe göre bir özetle: `/og/yazilar/matematik.03088be430.png`. Görsel değişince adı da değişir; sunucular dosyayı uzun süre saklayabilir.
- **Hız:** Görseller `.tfw/cache/og/`'de saklanır. Bir görsel yalnızca sayfanın bilgileri, site ayarları ya da şablonun okuduğu bir dosya değişince yeniden çizilir.

## PDF sürümleri: `pdf.typ`

Her sayfanın PDF'i, Typst'in kendi PDF çıktısıyla üretilebilir. Web sayfası temanın CSS'iyle görünür; PDF ise Typst'in dizgisiyle: sayfanın `#set text(...)`, `#set page(...)` gibi ayarları PDF'te geçerlidir. `site.toml`'da açın:

```toml
[build]
pdf = true
```

- **Hangi sayfalar:** 404 sayfaları dışındaki her sayfa. Bir sayfa frontmatter'da `pdf: false` ile çıkabilir; `[build] pdf` kapalıyken `pdf: true` yazan sayfa yine PDF alır. Liste ve etiket sayfalarının PDF'i yoktur.
- **Nereye yazılır:** sayfanın yanına, adresinin son parçasıyla: `/yazilar/ilk/` → `/yazilar/ilk/ilk.pdf`, ana sayfa → `/index.pdf`. Şablonlar adresi `page.pdf` ile bulur; tfw'nin kendi `page.html`'i "PDF olarak" bağlantısını gösterir (sözcük: `t("pdf.link")`):

  ```jinja
  {% if page.pdf %}<a href="{{ page.pdf }}" type="application/pdf">{{ t("pdf.link") }}</a>{% endif %}
  ```

- **Düzen:** Önce sitenin `templates/pdf.typ` dosyasına, sonra temanın `templates/pdf.typ` dosyasına bakılır. İkisi de yoksa tfw'nin kendi düzeni kullanılır: A4, başlık, tarih, özet, sayfa numaraları. `pdf.typ` sayfayı saran bir `template(body)` fonksiyonu tanımlar (Typst şablonlarının bilinen biçimi); sayfanın bilgilerini `@tfw/web` ile okur:

  ```typst
  #import "@tfw/web:0.1.0" as tfw

  #let template(body) = {
    set page(paper: "a5", numbering: "1")
    set text(font: "New Computer Modern", size: 10pt)
    text(size: 18pt, weight: "bold", tfw.page().title)
    body
  }
  ```

  tfw'nin düzeninden başlamak için `tfw.pdf-template(body)` çağırın; `default` temasının `templates/pdf.typ` dosyası bunu yapar ve başlıklara temanın rengini verir.
- **Bağlantılar:** `page-link`'ler ve `/` ile başlayan bağlantılar PDF'te tam adres olur (`https://ornek.com/hakkinda/`). Yayınlanmayan bir sayfaya giden bağlantının yalnızca metni kalır.
- **Belge bilgileri:** PDF'in başlığı, yazarları, anahtar sözcükleri (sayfanın terimleri) ve tarihi sayfadan gelir. PDF etiketlidir (ekran okuyucular için yapısı vardır) ve aynı sayfa her derlemede aynı dosyayı verir.
- **Web'e özel işaretler:** `class`, `raw-html`, `as-svg` gibi `@tfw/web` işaretleri PDF'te yalnızca içerikleriyle görünür; `raw-html`'in HTML'i PDF'e girmez.
- **Hız:** PDF'ler `.tfw/cache/pdf/`'de saklanır. Bir PDF yalnızca sayfa, site ayarları, sayfanın ya da şablonun okuduğu bir dosya değişince yeniden üretilir.

## CSS ve tasarım dosyaları: `assets/`

Temanın `themes/<ad>/assets/` klasörü ve sitenin `assets/` klasörü işlenerek yayınlanır:

- Dosya adlarına içerik özeti eklenir: `css/main.css` → `/assets/css/main.d784ff6b8f.css`. Dosya değişince adı da değişir; tarayıcılar dosyayı gönül rahatlığıyla uzun süre saklayabilir.
- CSS'teki `@import "_layout.css";` satırları tek dosyada birleştirilir; eski tarayıcılar için gereken önekler eklenir ve CSS küçültülür.
- Adı `_` ile başlayan dosyalar yalnızca içe aktarılır, ayrıca yayınlanmaz.
- CSS'teki `url(../images/logo.svg)` gibi bağlantılar varlığın yeni adına çevrilir; olmayan dosya hatadır.
- **Site kazanır:** Sitenin `assets/css/_variables.css` dosyası temanın aynı yoldaki dosyasının yerine geçer. Böylece temanın yalnızca renklerini ya da tek bir parçasını değiştirebilirsiniz. `default` temasındaki boş `_site.css` sitenin kendi kuralları içindir.

### TypeScript

`assets/` içindeki `.ts` ve `.tsx` dosyaları TypeScript'in kendi derleyicisiyle (`tsc` 7) denetlenir ve JavaScript'e çevrilir; içe aktardıkları (`import`) tek dosyada birleştirilir, kullanılmayan kod atılır, `minify` açıksa küçültülür. Şablonda `.ts` adıyla bağlanır, adres `.js` olur:

```jinja
{{ script('js/main.ts') }}
```

Bu satır şunu yazar:

```html
<link rel="modulepreload" href="/assets/chunks/_ortak.8e21c0f4a1.js">
<script type="module" src="/assets/js/main.4f1c2a9b7d.js"></script>
```

- `js/main.ts` → `/assets/js/main.4f1c2a9b7d.js`. Yalnızca adresi gerekirse `{{ asset('js/main.ts') }}` da olur. Adı `_` ile başlayan (`_yardimci.ts`) ve `.d.ts` dosyaları yalnızca içe aktarılır, ayrıca yayınlanmaz. Sitenin dosyası temanın aynı yoldaki dosyasının yerine geçer.
- **Parçalar:** birden çok betiğin ortak kullandığı kod bir kez, ayrı bir parça olarak yayınlanır (`/assets/chunks/`); `script()` bu parçaları `modulepreload` ile önceden yükletir, tarayıcı hepsini aynı anda indirir. `await import("./_agir.ts")` ile yazılan kod ayrı bir parçadır ve yalnızca o satır çalışınca indirilir.
- **Worker'lar:** `new Worker(new URL("./_is.ts", import.meta.url), { type: "module" })`. `_is.ts` kendi başına bir betik olarak derlenir, adres yayınlanan adı olur.
- **JSON:** `import ayarlar from "./_ayarlar.json"` veriyi betiğin içine koyar (türleriyle).
- **WebAssembly:** `new URL("../wasm/_topla.wasm", import.meta.url)` dosyayı yayınlar ve adresini verir: `WebAssembly.instantiateStreaming(fetch(url))`. Adı `_` ile başlamazsa dosya bir de olduğu gibi yayınlanır.
- İçe aktarmada uzantı yazılabilir de yazılmayabilir de: `import { x } from "./_y"` ya da `"./_y.ts"`.
- **Tür hataları `tfw check` ve `tfw build`'i durdurur**, dosya ve satırla: `assets/js/main.ts:2:24: Argument of type 'number' is not assignable to parameter of type 'string'. (TS2345)`. `tfw dev`'de aynı hata uyarı olarak görünür, betik yine çalışır; yazarken sayfa bozulmaz. Bu `[scripts] typecheck` ile değişir ([yapılandırma](configuration.md#scripts)). Sözdizimi hatası ya da bulunamayan bir dosya her zaman durdurur.
- **TSX:** `.tsx` dosyaları da derlenir (`{{ script('js/uygulama.tsx') }}`). JSX'in hangi kütüphaneyle çalışacağını `tsconfig.json`'daki `jsx` ve `jsxImportSource` söyler; `"jsx": "react-jsx"` kullanılır (`"preserve"` olmaz, çünkü JSX'i tfw'nin kendisi derler). Örneğin Preact için `tfw add preact` ve `"jsxImportSource": "preact"`; React, Solid ve diğerleri de böyle. Kütüphane olmadan `paths` ile sitedeki bir dosya da gösterilebilir.
- **`import.meta.env`:** `site.toml`'daki `[scripts] env` değerleri ve tfw'nin verdikleri (`TFW_ENV`, `DEV`, `BASE_URL`), türleriyle: [yapılandırma](configuration.md#scripts). tfw bu türleri her derlemede `.tfw/scripts/env.d.ts`'e de yazar; `tsconfig.json`'ın `include`'unda bu dosya varsa düzenleyici de `import.meta.env`'i tanır.
- **`tsconfig.json`:** Sitenin kökünde bir `tsconfig.json` varsa tfw onu TypeScript'in okuduğu gibi okur (yorumlar, `extends`, sondaki virgüller dahil). Yazılmayan ayarlarda tfw'nin varsayılanları geçerlidir: `"strict": true`, `"target": "es2022"`, `"lib": ["es2023", "dom", "dom.iterable"]`. Ayarlardaki bir yanlış dosya ve satırla derlemeyi durdurur.
  - **`paths` kısayolları** çalışır: `"@/*": ["./assets/js/*"]` ile `import { x } from "@/_yardimci"`. Yollar `assets/`'e ya da temanın `assets/`'ine gösterebilir; sitenin dosyası temanınkinin yerine geçtiği için ikisi de aynı yerdir.
  - Dosyaların nerede bulunduğunu ve nereye yazıldığını tfw belirler; şu ayarlar yok sayılır: `module`, `moduleResolution`, `rootDir`, `outDir`, `outFile`, `noEmit`, `baseUrl`, `rootDirs`, `declaration…`, `sourceMap…`, `composite`, `incremental`, `allowImportingTsExtensions`. Bu sayede editör için yazılan `"noEmit": true` gibi ayarlar sorun çıkarmaz.
  - `tfw new` yeni sitede bir başlangıç `tsconfig.json`'u yazar: tfw'nin ayarları ve düzenleyicinin (VS Code gibi) betikleri tfw gibi görmesi için gerekenler. Örnek:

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
        "paths": { "@/*": ["./assets/js/*"] }
      },
      "include": ["assets", "themes/*/assets", ".tfw/scripts/env.d.ts"]
    }
    ```
- **npm paketleri:** `tfw add canvas-confetti` ([komutlar](commands.md#tfw-install)) sonra `import confetti from "canvas-confetti"`. Node.js gerekmez. Paketin tarayıcı için olan sürümü seçilir (`package.json`'daki `exports` ve `browser` alanları), CommonJS paketler de çalışır, kullanılmayan kodu atılır. Paketlerin geliştirme kodu (`process.env.NODE_ENV`) yayında yer almaz. Türler paketin kendisinden ya da `@types/…`'tan gelir (`tfw add -D @types/canvas-confetti`). npm, pnpm, yarn ya da bun ile kurulmuş bir `node_modules/` da olduğu gibi kullanılır.
- **Lisanslar:** betiklere giren paketlerin adı, sürümü, lisansı ve lisans metni `/assets/scripts-licenses.txt`'de toplanır; sitenin altbilgisinden bağlantı verilebilir.
- **`tfw dev`'de:** betikler yalnızca kendileri, ayarları ya da paketleri değişince yeniden derlenir; yalnızca bir sayfa değiştiyse TypeScript hiç çalışmaz. Betik değişince sayfa kendiliğinden yenilenir, derleme hatası tarayıcıdaki hata ekranında dosya ve satırıyla görünür. Betiklerde kaynak haritası (source map) vardır: tarayıcının geliştirici araçları hatayı ve adım adım çalıştırmayı `.js`'te değil `.ts` dosyasında, kendi satırında gösterir (`/assets/js/main.ts` gibi). `tfw build`'de kaynak haritası yazılmaz.
- **Sayfaya özel betikler** ve Typst'ten betiğe veri: sayfada `script("js/grafik.ts")` ve `data(...)` ([içerik yazmak](content.md#betikler-ve-veri-script-ve-data)). Betikler `import { data } from "tfw"` ile bu veriyi okur.
- **Güvenlik:** betikler hazır yayın ayarlarındaki `Content-Security-Policy` ile çalışır: hepsi sitenin kendi dosyasıdır, sayfada çalıştırılan satır içi betik yoktur (`data()` yalnızca okunan JSON'dur). İsteğe bağlı `integrity` öznitelikleri: [`[scripts] integrity`](configuration.md#scripts).
- **Tekrarlanabilir:** aynı kaynaklar, nerede ve kaç kez derlenirse derlensin bayt bayt aynı dosyaları verir (aynı adlar, aynı içerik). Derlenen betikler `.tfw/cache/scripts/`'te saklanır; kaynaklar, ayarlar ve paketler değişmedikçe bir sonraki `tfw build` TypeScript'i hiç çalıştırmaz. `--no-cache` bunu kapatır, `tfw clean` siler.
- **Bilinçli olarak yalnızca TypeScript:** `.js` dosyaları derlenmez, diğer dosyalar gibi olduğu gibi yayınlanır.
- Node.js gerekmez. TypeScript ilk gerektiğinde Microsoft'un npm'deki resmi paketinden bir kez indirilir (yaklaşık 28 MB, özeti denetlenir) ve `~/.cache/tfw/typescript/`'e konur; `--offline` derlemede indirilmez. `.ts` dosyası olmayan sitede hiçbir şey indirilmez. tfw'nin Docker imajında TypeScript hazırdır, hiç indirilmez.

`static/` klasörü ise hiç işlenmez, olduğu gibi kopyalanır: `static/favicon.ico` → `/favicon.ico`.

## Kod renkleri

Kod blokları sınıflarla işaretlenir; renkleri CSS verir. Temanın renkleri yerine başka bir renk şeması için:

```sh
tfw highlight-css --list                          # şemalar
tfw highlight-css --light InspiredGitHub --dark OneHalfDark > assets/css/_code.css
```

Koyu şema, ziyaretçinin sistemi koyu temadaysa kullanılır.

## HTML'de sınıf adları

Temanın biçimlendirebileceği yapılar:

| HTML | Nereden |
|---|---|
| `<div class="math">`, `<span class="math">` | Matematik |
| `<div class="frame">` | Çizimler ve SVG'ye çevrilen öğeler |
| `<div class="grid" data-columns="2">` | `grid` |
| `<div class="columns" data-count="2">` | `columns` |
| `<section class="footnotes">` | Dipnotlar |
| `<section class="bibliography">` | Kaynakça |
| `<nav class="toc">` | `outline()` |
| `<pre class="hl-code">`, `hl-keyword`… | Kod |
| `<span class="smallcaps">`, `underline`, `overline` | Metin süsleri |
| `#class("ad")` ile verilenler | `@tfw/web` |

Bütün liste: [ARCHITECTURE.md §10.5](ARCHITECTURE.md#105-eleman--html-eşleme-tablosu).

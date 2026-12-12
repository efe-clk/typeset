# Yapılandırma: `site.toml`

Sitenin bütün ayarları kök klasördeki `site.toml` dosyasındadır. Yazım biçimi [TOML](https://toml.io)'dur. Bilinmeyen ya da yanlış yazılmış bir anahtar hata verir; yazım hatası sessizce yok sayılmaz.

## Tam örnek

```toml
schema_version = 1
title = "Sitemin Adı"
author = "Ad Soyad"
base_url = "https://ornek.com"
default_lang = "tr"
languages = ["tr", "en"]
theme = "default"

[menu]
main = [
  { title = "Yazılar", url = "/yazilar/" },
  { title = "Hakkında", url = "/hakkinda/" },
]
main_en = [
  { title = "Posts", url = "/en/posts/" },
]

[taxonomies]
tags = { feed = true, paginate = 20 }
categories = {}
series = {}

[build]
minify = true
drafts = false
future = false
sitemap = true
robots = true
not_found = true

[images]
widths = [480, 800, 1200, 1600, 2000]
avif = true
quality = 70

[feeds]
formats = ["atom", "rss", "json"]
limit = 20

[seo]
image = "/images/kart.png"
twitter = "@hesabim"

[scripts]
minify = true
typecheck = "auto"
env = { API_URL = "https://api.ornek.com" }

[extra]
github = "https://github.com/hesabim"

[env.development]
build = { drafts = true, future = true }
```

## Sitenin kendisi

| Anahtar | Gerekli mi | Ne işe yarar |
|---|---|---|
| `schema_version` | evet | Dosyanın biçim sürümü; şimdilik `1` |
| `title` | evet | Sitenin adı: sayfa başlıkları, beslemeler, paylaşım kartları |
| `base_url` | evet | Sitenin yayınlanacağı tam adres: `https://ornek.com` ya da alt yolda `https://ornek.com/blog/`. Bütün tam adresler bundan yazılır |
| `author` | hayır | Kendi `author`'ı olmayan sayfaların yazarı. Yoksa yazar gereken yerlerde site adı kullanılır |
| `default_lang` | hayır | Sitenin dili (`tr`, `en`, `en-US`). Varsayılan `en` |
| `languages` | hayır | Çok dilli sitede bütün diller; `default_lang`'ı içermelidir. Ayrıntı: [İçerik yazmak](content.md#çok-dilli-siteler) |
| `theme` | hayır | `themes/` altındaki bir temanın klasör adı; ayarlarıyla birlikte tablo olarak da yazılabilir (aşağıda) |

## Temanın ayarları: `[theme.options]`

Temanın ayarları varsa (`theme.toml`'daki `[options]`, bkz. [Temalar](themes.md#temanın-ayarları)), `theme` tablo olarak yazılır:

```toml
[theme]
name = "default"

[theme.options]
accent = "#0F766E"
list = "cards"
```

- Yazılmayan ayar temanın varsayılanını alır.
- Tema bilmediği ya da türü yanlış bir ayarı kabul etmez: derleme durur ve satırı gösterir, yazım hatasında doğrusunu önerir.
- Bir profilde (`[env.<ad>]`) ayar değiştirmek için `theme`'yi tablo olarak yazın; profil yalnızca değişeni yazar: `[env.development.theme.options]`.

## `[menu]`

Şablonların gösterdiği menüler. Her menü bir bağlantı listesidir; adı serbesttir (`main`, `footer`).

```toml
[menu]
main = [
  { title = "Yazılar", url = "/yazilar/" },
  { title = "Rehber", url = "/rehber/", children = [
    { title = "Kurulum", url = "/rehber/kurulum/" },
  ] },
  { title = "Kaynak kodu", url = "https://example.org/kod", weight = 100 },
]
```

| Anahtar | Varsayılan | Açıklama |
|---|---|---|
| `title` | — | Bağlantının yazısı |
| `url` | — | `/` ile başlayan adres ya da tam adres |
| `weight` | `0` | Sırası: küçük olan önce. Aynı ağırlıktakiler yazdığınız sırada kalır |
| `children` | yok | Altındaki öğeler; aynı anahtarlarla, iç içe olabilir |

Bir sayfa kendini menüye ekleyebilir: frontmatter'ına `menu: "main"` yazın ([docs/content.md](content.md#sayfayı-menüye-eklemek)). O zaman `site.toml`'a dokunmanız gerekmez.

`default` ve `docs` temaları `main` menüsünü gösterir; alt öğesi olan öğe tıklanınca açılan bir kutu olur. Başka dillerin menüleri `[lang.<dil>]` bölümüne yazılır (aşağıda).

## Dillere özel ayarlar: `[lang.<dil>]`

Çok dilli sitede bir dilin kendi site adı ve menüleri:

```toml
default_lang = "tr"
languages = ["tr", "en"]

[menu]
main = [{ title = "Yazılar", url = "/yazilar/" }]

[lang.en]
title = "My Site"
menu.main = [{ title = "Posts", url = "/en/posts/" }]
```

- O dildeki sayfalarda site adı (sayfa başlıkları, beslemeler, paylaşım kartları) ve menüler bunlardır.
- Dilin yazdığı menü, aynı adlı menünün yerine geçer. Dilin yazmadığı menüler (ör. `footer`) `[menu]`'den gelir.
- `<dil>`, `languages`'taki dillerden biri olmalıdır.

## `[taxonomies]`

Sayfaları gruplayan sınıflandırmalar. Bu bölüm hiç yazılmazsa `tags` ve `categories` vardır; yazılırsa yalnızca içindekiler vardır.

```toml
[taxonomies]
tags = { feed = true, paginate = 20, title = "Etiketler" }
series = { title = { tr = "Seriler", en = "Series" } }
```

- Her taksonominin adı frontmatter'daki alanın adıdır: `series = {}` → `series: "Temeller"`.
- `feed = true`: her terimin kendi beslemesi olur (`/tags/typst/atom.xml`).
- `paginate = N`: terim sayfaları N'er yazıyla bölünür.
- `title`: sayfalarda görünen adı (`/tags/` sayfasının başlığı, gezinti yolu, dil bağlantıları). Tek bir metin her dilde geçerlidir; `{ tr = "…", en = "…" }` her dile ayrı ad verir, yazılmayan dilde taksonominin adı (`tags`) kalır. Yazılmazsa taksonominin adı görünür.
- Sayfalar: `/<taksonomi>/` (bütün terimler), `/<taksonomi>/<terim>/`.

## `[build]`

| Anahtar | Varsayılan | Ne işe yarar |
|---|---|---|
| `minify` | `true` | HTML ve CSS küçültülür (boşluklar atılır) |
| `drafts` | `false` | Taslaklar (`draft: true`) da yayınlanır |
| `future` | `false` | Tarihi gelecekte olan sayfalar da yayınlanır |
| `sitemap` | `true` | `sitemap.xml` üretilir |
| `robots` | `true` | `robots.txt` üretilir (`static/robots.txt` yoksa; site alt yoldaysa üretilmez, çünkü tarayıcılar onu yalnızca alan adının kökünde okur) |
| `not_found` | `true` | Bir dilin 404 sayfası yoksa (`content/404.typ`, `static/404.html`; diğer dillerde `content/en/404.typ`…) o dilde sade bir 404 sayfası üretilir |
| `search` | `true` | Site içi arama: arama indeksi `/pagefind/` altına yazılır, şablonlar arama kutusunu gösterebilir ([Şablonlar](templates.md#site-içi-arama)) |
| `math` | `"mathml"` | Denklemler nasıl yazılır: `"mathml"` tarayıcının kendi matematik dili MathML (metin seçilebilir, ekran okuyucular okur, yazı boyutuyla büyür; matematik içeren sayfalar `typeset`'in matematik fontunu yükler), `"svg"` her denklem bir çizim ([İçerik](content.md#matematik)) |
| `og_images` | `false` | Kendi `image`'ı olmayan her sayfanın paylaşım görseli bir Typst şablonundan (`og.typ`) çizilir ([Şablonlar](templates.md#paylaşım-görselleri-ogtyp)) |
| `pdf` | `false` | Her sayfanın PDF sürümü, Typst'in kendi PDF çıktısıyla sayfanın yanına yazılır (`/yazilar/ilk/ilk.pdf`). Sayfa frontmatter'da `pdf: true`/`false` ile ayrıca seçebilir ([Şablonlar](templates.md#pdf-sürümleri-pdftyp)) |
| `related` | `{ limit = 3 }` | [İlgili sayfalar](content.md#ilgili-sayfalar): `by` hangi taksonomilerin sayılacağı (`["tags", "categories"]`; yazılmazsa `series` dışında hepsi), `limit` en fazla kaç sayfa (`0` kapatır) |
| `reading_speed` | `200` | Okuma süresi için dakikadaki sözcük sayısı. Tek sayı her dilde geçerlidir; `{ tr = 180, en = 230 }` dile göre ayrı (yazılmayan dilde 200) |

## `[images]`

Sayfalarda kullanılan JPEG ve PNG görsellerin küçük sürümleri.

| Anahtar | Varsayılan | Ne işe yarar |
|---|---|---|
| `widths` | `[480, 800, 1200, 1600, 2000]` | Üretilecek genişlikler (piksel, 16–8192). Görselin kendisinden büyük olanlar atlanır |
| `avif` | `true` | Her boyutun AVIF biçimi de üretilir; çok daha küçüktür |
| `quality` | `70` | AVIF kalitesi, 1–100 |

Üretilen görseller `.typeset/cache/images/`'te saklanır; ikinci derleme hızlıdır.

## `[feeds]`

Koleksiyonların (`_collection.toml`'da `feed = true`) ve taksonomilerin (`feed = true`) beslemeleri.

| Anahtar | Varsayılan | Ne işe yarar |
|---|---|---|
| `formats` | `["atom", "rss", "json"]` | Üretilecek biçimler: `atom.xml`, `rss.xml`, `feed.json` |
| `limit` | `20` | Beslemedeki en yeni yazı sayısı |

## `[seo]`

Bağlantı paylaşıldığında (WhatsApp, X, LinkedIn) görünen önizleme.

| Anahtar | Ne işe yarar |
|---|---|
| `image` | Kendi `image`'ı olmayan sayfaların önizleme görseli: site yolu (`/images/kart.png`, ör. `static/images/kart.png`) ya da tam adres. 1200×630 piksel önerilir. `[build] og_images` açıksa yalnızca liste, etiket ve 404 sayfalarında kullanılır |
| `twitter` | Sitenin X (Twitter) hesabı: `@hesabim` |

Sayfa başlığı, açıklama (`summary`), yazarlar, tarihler ve etiketler kendiliğinden yazılır. Arama motorları için JSON-LD de üretilir.

## `[scripts]`

`assets/`'teki TypeScript betikleri için (ayrıntılar: [TypeScript betikleri](scripts.md)).

| Anahtar | Varsayılan | Ne işe yarar |
|---|---|---|
| `minify` | `[build] minify` | Betikler küçültülsün mü; yazılmazsa `[build] minify` geçerlidir |
| `env` | `{}` | Betiklere verilen değerler: `import.meta.env.API_URL`. Yalnızca metin, sayı ve `true`/`false`; ad harf, rakam ve `_`'dir |
| `integrity` | `false` | `true` ise `script()` ve sayfa betikleri `integrity="sha384-…"` (Subresource Integrity) taşır: tarayıcı, dosya yolda değiştirilmişse çalıştırmaz. Betiğin ve önceden yüklenen parçalarının etiketlerine yazılır; `import()` ile sonradan yüklenen parçalar ve worker'lar için tarayıcıların böyle bir yolu yoktur |
| `budget_kb` | yok | Bir sayfanın betikleri sıkıştırılmış hâliyle (gzip) bu kadar KB'ı aşarsa uyarır (`--strict`'te derleme durur). Yazılmazsa hiçbir sınır yoktur. Ne sayıldığı: [`--report`](commands.md#betik-raporu). `typeset dev`'de bakılmaz: orada betikler küçültülmez |
| `typecheck` | `"auto"` | Tür hataları ne zaman derlemeyi durdurur. `"auto"`: `typeset check` ve `typeset build`'de durdurur, `typeset dev`'de uyarıdır ve betik yine çalışır. `"always"`: `typeset dev`'de de durdurur. `"off"`: türler hiç denetlenmez (yalnızca sözdizimi), derleme biraz hızlanır |

Typeset her betiğe kendisi de üç değer verir: `import.meta.env.TYPESET_ENV` (profilin adı: `production`, `development`…), `import.meta.env.DEV` (`typeset dev`'deki `development` profilinde `true`) ve `import.meta.env.BASE_URL` (sitenin yolu: `/` ya da `/belgeler/`). Bu adlar `env`'de kullanılamaz. Değerler derlemede betiğe yazılır; `if (import.meta.env.DEV) { … }` gibi bir dal yayında hiç yer almaz.

Profil başına değer verilebilir:

```toml
[env.development.scripts.env]
API_URL = "http://localhost:8080"
```

Derleyici ayarları `site.toml`'da değil, sitenin kökündeki `tsconfig.json`'dadır (editörler de onu okur).

## `[hooks]`

Derleme kancaları: derlemeden önce ya da sonra çalışan kendi programlarınız (bir betik, bir derlenmiş araç, `node` ya da `python` ile çalışan bir dosya). Her kanca ayrı bir süreçtir; kabuk (`sh`) kullanılmaz, Typeset'in içine hiçbir şey yüklenmez. Kanca Typeset'le yalnızca dosyalar ve `TYPESET_*` değişkenleri üzerinden konuşur ([liste](reference/surface.md#kancalar)).

```toml
[hooks]
pre_build = ["scripts/fetch-data.sh"]
post_build = ["hooks/stats.ts", "scripts/check-links"]
timeout = 60
runtime = "auto"
```

| Anahtar | Varsayılan | Ne işe yarar |
|---|---|---|
| `pre_build` | `[]` | Sayfalar derlenmeden önce, yazılış sırasıyla çalışan kancalar |
| `post_build` | `[]` | Site hatasız derlendikten sonra, dosyalar yazılmadan önce çalışan kancalar. Derlenmiş siteyi `TYPESET_DIST` klasöründe görür |
| `timeout` | `60` | Bir kancanın en çok kaç saniye çalışabileceği; aşan kanca durdurulur ve derleme hatayla biter |
| `runtime` | `"auto"` | TypeScript ve JavaScript kancalarını ne çalıştırır: `"auto"` sırayla Node.js, Bun ve Deno'yu arar; `"node"`, `"bun"` ya da `"deno"` birini seçer |

Her kanca ya bir program (`"scripts/build.sh"`) ya da program ve argümanlarıdır (`["node", "scripts/stats.mjs"]`). İçinde `/` olan bir yol sitenin klasörüne göredir; olmayan bir ad (`node`) `PATH`'te aranır. Betiğin çalıştırılabilir olması gerekir (`chmod +x`).

- Kanca `TYPESET_OUT` klasörüne ne yazarsa sitenin çıktısına eklenir: `TYPESET_OUT/stats.json` → `dist/stats.json`. `.html` dosyaları sayfa sayılır: bağlantıları denetlenir (Typeset onları küçültmez). Typeset'in ya da önceki bir kancanın ürettiği bir dosyanın üzerine yazmak, sitede klasör olan bir yere dosya (ya da dosya olan bir yere klasör) yazmak hatadır. Dosyalar her derlemede aynı sırayla (kanca sırası, sonra dosya yolu) eklenir.
- Bir kanca başarısız olursa (sıfır olmayan çıkış kodu, zaman aşımı) derleme durur ve hiçbir dosya yazılmaz; hata mesajında kancanın stderr'e yazdığı son satırlar görünür. Sonraki kancalar çalışmaz.
- Kanca bittiğinde başlattığı ve arkada bıraktığı süreçler de durdurulur; kancadan sonra siteye hiçbir şey yazılamaz. Kanca çökerse (örneğin bir sinyalle) bu da derleme hatasıdır; Typeset etkilenmez.
- `typeset dev`'de kancalar her yeniden derlemede çalışır; `TYPESET_CHANGED` hangi dosyaların değiştiğini söyler. Kanca çalışırken sitenin klasörüne yazdığı dosyalar yeni bir derleme başlatmaz.
- `--no-hooks` kancaları atlar. Profille de ayarlanabilir: `[env.development.hooks]` ile `typeset dev`'de başka kancalar çalıştırılabilir.
- `typeset doctor` ve `typeset vendor` kancaları çalıştırmaz.

### TypeScript ve JavaScript kancaları

Programı `.ts` (ya da `.mts`) ile biten bir kanca TypeScript'tir: Typeset onu derler, türlerini denetler ve sistemde kurulu Node.js, Bun ya da Deno ile çalıştırır (`runtime`). `.js`, `.mjs` ve `.cjs` kancaları derlenmeden çalıştırılır. Docker imajında (`ghcr.io/efe-clk/typeset`) Node.js hazırdır.

```ts
// hooks/stats.ts
import { distFiles, readDist, write } from "typeset/hooks";

const pages = distFiles().filter((file) => file.endsWith(".html"));
write("stats.json", { pages: pages.length });
```

`typeset/hooks`, Typeset'in kancalara verdiği küçük modüldür; üç çalıştırıcıda da aynı çalışır:

| Ad | Ne verir |
|---|---|
| `write(yol, veri)` | Siteye dosya ekler (`TYPESET_OUT`'a yazar). Metin ve baytlar olduğu gibi, başka değerler JSON olarak yazılır |
| `distFiles()` | Derlenmiş sitenin bütün dosyaları (`post_build`'de) |
| `readDist(yol)` | Derlenmiş siteden bir dosya, metin olarak (`post_build`'de) |
| `changed()` | `typeset dev`'de değişen dosyalar; tam derlemede `null` |
| `root`, `outDir`, `distDir`, `baseUrl`, `env`, `dev` | `TYPESET_*` değişkenlerinin değerleri |

- Kanca başka `.ts` dosyalarını göreli yolla alabilir (`import { say } from "./lib.ts"`); hepsi tek dosyada birleştirilir. npm paketleri (`typeset add` ile) ve `node:fs` gibi modüller çalıştırıcıdan gelir.
- Türler `tsc` ile denetlenir. Kancalar tarayıcıda çalışmadığından sitenin `tsconfig.json`'u değil, Typeset'in kendi ayarları kullanılır. `node:fs` gibi modüllerin türleri için `typeset add -D @types/node` (Bun için `@types/bun`). Tür hataları betiklerdeki gibi `[scripts] typecheck`'e uyar: `typeset dev`'de uyarıdır.
- Düzenleyicinin `typeset/hooks`'u tanıması için kanca klasörüne bir `tsconfig.json`:

```jsonc
// hooks/tsconfig.json
{
  "compilerOptions": {
    "target": "es2022",
    "lib": ["es2023"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "noEmit": true,
    "strict": true,
    "types": ["node"]
  },
  "include": [".", "../.typeset/cache/hooks/typeset-hooks.d.ts"]
}
```

## `[extra]`

Şablonlarda kullanmak istediğiniz serbest değerler: `{{ site.extra.github }}`. Typst'ten de okunur: `site.extra.github`.

## Profiller: `[env.<ad>]`

Bir profil, seçildiğinde dosyadaki ayarların üzerine yazar. Yalnızca yazdığı anahtarları değiştirir; `build = { drafts = true }` öteki `[build]` ayarlarını silmez.

```toml
[env.development]
base_url = "http://localhost:1111"
build = { drafts = true, future = true }

[env.staging]
base_url = "https://deneme.ornek.com"
```

- `typeset build` varsayılan olarak `production`, `typeset dev` ise `development` profilini kullanır. Bu ikisinin `site.toml`'da yazılı olması gerekmez.
- Başka bir profil: `typeset build --env staging` ya da `TYPESET_ENV=staging typeset build`.
- Var olmayan bir profili seçmek hatadır; seçilmeyen profiller de her derlemede denetlenir.
- `typeset dev`'de `base_url` her zaman sunucunun kendi adresidir.

## Ortam değişkenleri

Her ayar `TYPESET_` ile başlayan bir ortam değişkeniyle de verilebilir. Tablo düzeyleri `__` (iki alt çizgi) ile ayrılır:

```sh
TYPESET_BASE_URL=https://deneme.ornek.com typeset build
TYPESET_BUILD__MINIFY=false typeset build
```

Değer TOML gibi okunur (`true`, `3`, `["a", "b"]`); okunamazsa düz metin sayılır.

## Hangi ayar kazanır?

Komut satırı seçeneği (`--base-url`, `--drafts`) > ortam değişkeni > profil > `site.toml` > varsayılan.

Bir ayar hatalıysa mesaj nereden geldiğini söyler: `site.toml:7:1`, `[env.staging] in site.toml`, `environment variable TYPESET_BASE_URL` ya da `option --base-url`.

## Koleksiyon ayarları: `_collection.toml`

Her koleksiyon klasöründeki `_collection.toml` dosyası [İçerik yazmak](content.md#koleksiyonlar-blog-haberler-notlar)'ta anlatılıyor. Anahtarları: `title`, `sort_by` (`date`, `weight`, `title`), `order` (`asc`, `desc`), `paginate`, `template`, `feed`. `[schema]` bölümü yazıların alanlarını denetler ([şemalar](content.md#şemalar-alanları-denetlemek)).

Aynı klasörde `_from_data.toml` varsa bir veri dosyasındaki her kayıt için sayfa üretilir ([veriden sayfa](content.md#veriden-sayfa-_from_datatoml)).

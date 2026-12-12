# Şablonlar ve temalar

Typst sayfanın **içeriğini** üretir; şablonlar onu bir sayfa iskeletinin (üst bilgi, menü, alt bilgi) içine koyar; CSS de görünüşü belirler. Şablon yazmadan da site çalışır: `typeset`'in içinde sade, erişilebilir şablonlar vardır.

## `default` teması

Typeset iki hazır temayla gelir: `default` (blog ve rehber) ve `docs` (belge sitesi). Kurmak için ağ gerekmez:

```sh
typeset create sitem --theme docs     # yeni siteyle birlikte
typeset theme add default             # var olan siteye
```

İkisi de açık ve koyu renk şemalıdır, renkleri WCAG AA karşıtlığını sağlar, arayüzleri Türkçe ve İngilizcedir. Ayarları: [Temalar](themes.md#hazır-temalar).

## Şablonlar nerede aranır?

Bir şablon sırasıyla şu yerlerde aranır; ilk bulunan kullanılır:

1. sitenin `templates/` klasörü,
2. temanın `themes/<ad>/templates/` klasörü,
3. `typeset`'in içindeki şablonlar.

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

## Şablonları genişletmek

Bir temayı ya da gömülü şablonları değiştirmenin kararlı yolları şunlardır; hepsi [açık yüzeyin](reference/surface.md#şablonlar) parçasıdır.

**Bir şablonu bütünüyle ezmek.** `templates/`'e aynı adla bir dosya koyun (yukarıdaki sıra). Temanın ya da `typeset`'in o şablonu artık hiç kullanılmaz.

**Temanın şablonunu genişletmek.** Kopyalamak yerine temanınkini `@theme/` adıyla genişletin ve yalnızca değiştirmek istediğiniz bloğu yazın. `{{ super() }}` temanın bloğunu yerinde bırakır:

```jinja
{# templates/page.html #}
{% extends "@theme/page.html" %}
{% block main %}
<p class="duyuru">Yeni sürüm çıktı!</p>
{{ super() }}
{% endblock %}
```

Böylece tema güncellendiğinde sitenin şablonu da güncellemeyi alır. `@theme/<ad>` temanın şablonudur (tema başka bir temayı genişletiyorsa, en yakın katmandaki); `@theme:<tema>/<ad>` adı verilen temanın kendi şablonudur ([Temalar](themes.md#başka-bir-temayı-genişletmek)); `@typeset/<ad>` de `typeset`'in gömülü şablonudur (`@typeset/page.html`).

**Gömülü parçaları değiştirmek.** `typeset/head.html` (SEO etiketleri) ve `typeset/search.html` (arama kutusu) da aynı adla ezilebilir. Gömülüyü atmadan yanına bir şey eklemek için onu `@typeset/` adıyla içeri alın:

```jinja
{# templates/typeset/head.html #}
{% include "@typeset/typeset/head.html" %}
<meta name="theme-color" content="#1a1a2e">
```

Gömülü parçaların içeriği iç sayılır ve sürümler arasında değişir (yeni SEO etiketleri gibi). Onları kopyalayıp düzenlemek yerine böyle sarın: yenilikler sitenize kendiliğinden gelir.

**Bloklar.** Gömülü `base.html`'in blokları kararlıdır:

| Blok | Nerede |
|---|---|
| `head` | `<head>`'in sonunda, `typeset/head.html`'den sonra |
| `main` | `<main>`'in içinde; gömülü `page.html`, `collection.html`, `taxonomy.html`, `term.html` ve `404.html` bunu doldurur |

**Makrolar ve parçalar.** Tekrarlanan HTML'i bir makro dosyasına koyun ve `import` ile alın. Makro ve parça dosyaları da öteki şablonlar gibi aranır: tema bunları yazar, site aynı adla ezer.

```jinja
{# themes/benim/templates/macros.html #}
{% macro card(p) %}<a class="kart" href="{{ p.url }}">{{ p.title }}</a>{% endmacro %}

{# themes/benim/templates/collection.html #}
{% extends "base.html" %}
{% import "macros.html" as m %}
{% block main %}{% for p in collection.pages %}{{ m.card(p) }}{% endfor %}{% endblock %}
```

Bir sitenin yalnızca bir makrosunu değiştirmek için `templates/macros.html`'e bütün dosyayı yazması gerekir. Küçük parçalar için `{% include "partials/footer.html" %}` gibi ayrı dosyalar daha esnektir.

**İç değerler.** Adı `__` ile başlayan değerler (`__typeset_assets` gibi) `typeset`'in gömülü parçalarına verdiği iç verilerdir ve haber verilmeden değişebilir. Sitenin ya da temanın bir şablonu bunlardan birini kullanırsa derleme uyarı verir; yerine `asset()`, `script()` ve belgelenmiş değişkenleri kullanın. `@` ile başlayan klasör ve dosya adları `typeset`'e ayrılmıştır; şablon klasöründe kullanılamaz.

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

`<head>`'in SEO bölümünü (açıklama, kanonik adres, Open Graph, Twitter, JSON-LD, besleme bağlantıları, `hreflang`) ve matematik içeren sayfalarda matematik fontunu `typeset` yazar. Kendi `base.html`'inizde bunu içeri alın:

```jinja
<head>
<meta charset="utf-8">
<title>{{ page.title }} · {{ site.title }}</title>
<link rel="stylesheet" href="{{ asset('css/main.css') }}">
{% include "typeset/head.html" %}
</head>
```

Böylece `typeset`'e eklenen yeni SEO özellikleri temanıza kendiliğinden gelir.

## Şablonlarda kullanılabilenler

| Ad | İçinde ne var |
|---|---|
| `site` | `title`, `author`, `base_url`, `default_lang`, `languages`, `menus`, `extra`, `taxonomies`, `theme`; `title` ve `menus` sayfanın dilindekilerdir; `menus` için [aşağıya](#menüler) bakın |
| `theme` | Temanın `name`, `version`, ayarları (`theme.options.accent`) ve `css` (ayarlardan üretilen stil dosyasının adresi; `typeset/head.html` yükler); tema yoksa boş ([Temalar](themes.md#ayarları-kullanmak)) |
| `page` | `title`, `url`, `path` (kaynak dosya: `/content/yazilar/ilk.typ`), `permalink` (tam adres), `date`, `updated`, `summary`, `authors`, `lang`, `terms` ve `term_links` (taksonomiye göre: `page.term_links.tags` → `name`, `slug`, `url`), `reading_time` ve `word_count`, `related`, `series`, `previous`, `next`, `backlinks` ([ilişkili sayfalar](content.md#birbiriyle-ilişkili-sayfalar)), `translation_key`, `translations` (öteki dillerdeki sürümler: `lang`, `url`, `title`), `alternates` (`hreflang` için bütün diller), `frontmatter` (serbest alanlar dahil), `content` (sayfanın HTML'i), `toc` (başlıklar), `canonical`, `seo`, `json_ld`, `pdf` (sayfanın PDF sürümünün adresi; yoksa boş), `math` (sayfada MathML varsa matematik fontunun ve stilinin adresi: `font`, `css`; `typeset/head.html` bunları yükler) |
| `pages` | Bütün sayfalar: kendi alanları ve `frontmatter`; `content`, `word_count` ve ilişkili sayfalar yalnızca `page`'dedir. Çağrılınca [sorgu](#sorgular-pages-ve-group_by) |
| `lang` | Sayfanın dili |
| `home` | Sayfanın dilindeki ana sayfanın adresi (`/en/`); o dilin ana sayfası yoksa `/` |
| `collections` | Sayfanın dilindeki koleksiyonların sıralı sayfaları: `{% for p in collections.yazilar %}` |
| `sections` | Sayfanın dilindeki koleksiyonların ağacı, bir menü için. Her biri: `name`, `title`, `url`, `pages` (sıralı sayfalar), `sections` (içindeki koleksiyonlar). Sıra: liste sayfasının (`index.typ`) `weight`'i, sonra başlık |
| `taxonomies` | Taksonomiler: `taxonomies.tags.title` (sayfanın dilinde, `site.toml`'daki `title`, yoksa `tags`), `taxonomies.tags.terms` (`name`, `slug`, `url`, `count`) |
| `feeds` | Bu sayfayla ilgili beslemeler: `title`, `type`, `format`, `url` |
| `data` | `data/` klasöründeki veri dosyaları: `data.ekip` (aşağıda) |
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
| `pages(collection="yazilar", limit=3)` | Sayfaları seçer, sıralar, sınırlar (aşağıda) |
| `x \| group_by("year")` | Sayfaları gruplar (aşağıda) |

### Menüler

`site.menus.main`, [`site.toml`'daki öğeler](configuration.md#menu) ile [kendini menüye ekleyen sayfaları](content.md#sayfayı-menüye-eklemek) sırasıyla içerir.

| Alan | İçinde ne var |
|---|---|
| `title`, `url` | Yazı ve adres; adresi `url(item.url)` ile yazın |
| `children` | Altındaki öğeler (yoksa boş liste) |
| `current` | Açık olan sayfa bu mu |
| `active` | Açık olan sayfa bu ya da bunun altında mı: `/yazilar/` öğesi `/yazilar/ilk/` sayfasında da `active`'dir. Ana sayfa (`/`, `/en/`) yalnızca kendisinde `active` olur |

```html
{% for item in site.menus.main | default([]) %}
<li><a href="{{ url(item.url) }}"{% if item.current %} aria-current="page"{% elif item.active %} aria-current="true"{% endif %}>{{ item.title }}</a>
  {% if item.children %}<ul>{% for child in item.children %}<li><a href="{{ url(child.url) }}">{{ child.title }}</a></li>{% endfor %}</ul>{% endif %}
</li>
{% endfor %}
```

### Sorgular: `pages(…)` ve `group_by`

`pages` bir listedir (`pages[:3]`, `{% for p in pages %}`); çağrılınca Typst'teki [`pages`](content.md#sorgular-pages-ve-group-by) ile aynı seçenekleri alır: `collection`, `lang`, `taxonomy`, `term`, `where`, `sort`, `limit`, `offset`.

```jinja
{% for p in pages(collection="yazilar", sort=["-date", "title"], limit=3) %}…{% endfor %}
{% for p in pages(where={"seviye": "kolay", "tags": "typst"}) %}…{% endfor %}

{% for yil in pages(collection="yazilar") | group_by("year") %}
<h2>{{ yil.name }}</h2>
<ul>{% for p in yil.pages %}<li><a href="{{ p.url }}">{{ p.title }}</a></li>{% endfor %}</ul>
{% endfor %}
```

- Tek fark `where`'dedir: şablonda işlev yerine alanların istenen değerleri yazılır. Alan bir listeyse içinde o değerin bulunması yeter; `none`, alanın boş olması demektir. Daha karmaşık koşullar için minijinja'nın `selectattr` ve `rejectattr` filtreleri var.
- `group_by` her grupta `name`, `date`, `url`, `pages` verir: `{{ ay.date | date("[month repr:long] [year]") }}`. Değeri olmayan sayfalar sondadır, adları boştur (`none`).

### Veri dosyaları: `data`

`data/` klasöründeki [veri dosyaları](content.md#veri-dosyaları-data-file) şablonlarda adlarıyla okunur:

```jinja
{% for uye in data.ekip.uyeler %}
  <li>{{ uye.ad }}, {{ uye.katildi | date("[month repr:long] [year]") }}</li>
{% endfor %}
```

- Alt klasördeki dosya klasörün içindedir: `data/kurum/birimler.yaml` → `data.kurum.birimler`. Adında `-` olan dosya için köşeli ayraç kullanın: `data["yan-menu"]`.
- `{% for ad in data.kurum %}` klasördeki dosyaların adlarını verir.
- Olmayan bir dosyanın içine bakmak hatadır; isteğe bağlı bir dosya için `{% if data.duyuru is defined %}`.
- Tarihler `2024-03-01` gibi metindir, `date` filtresi onları biçimler. CSV'de [şemasız](content.md#veri-dosyası-şeması) her değer metindir.
- `typeset dev`'de bir veri dosyası değişince yalnızca şablonu onu okuyan sayfalar yenilenir.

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
- Ay adları (`months.long`, `months.short`) ve hazır 404 sayfasının sözcükleri (`not_found.title`, `not_found.text`, `not_found.home`) Türkçe ve İngilizce olarak `typeset`'te hazırdır. Başka bir dilde ay adı kullanıyorsanız on iki adı listeleyin: `months.long = ["Januar", "Februar", …]`.

## Site içi arama

`typeset build` her derlemede sitenin arama indeksini [Pagefind](https://pagefind.app) ile üretir (`[build] search = false` kapatır). Arama ziyaretçinin tarayıcısında çalışır; sunucu gerekmez.

- **Arama kutusu:** `{% include "typeset/search.html" %}` arama kutusunu koyar (`default` teması başlıkta gösterir). Kutunun yazıları sayfanın diline göre kendiliğinden çevrilir (`Araştır`, `Search`). Arama kapalıysa bu parça bir şey yazmaz; şablonlarda `search` değişkeni de boştur.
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
- **Şablon:** Önce sitenin `templates/og.typ` dosyasına, sonra temanın `templates/og.typ` dosyasına bakılır. İkisi de yoksa Typeset'in kendi sade şablonu kullanılır: açık zeminde site adı, sayfa başlığı, özet ve alan adı.
- **Şablon nasıl yazılır:** Sıradan bir Typst dosyasıdır. Sayfayı, bir sayfanın yaptığı gibi `@typeset/web` ile okur. Sayfa 600 × 315 pt'dir ve 1200 × 630 piksel PNG olarak kaydedilir. `#set page(...)` ile boyutu ya da zemini değiştirebilirsiniz; görsel her zaman sayfa boyutunun iki katı piksel olur. Yalnızca ilk sayfa kullanılır.

  ```typst
  // `page` adı Typst'in kendi `page` fonksiyonunu örteceği için paketi bir adla alın.
  #import "@typeset/web:0.1.0" as typeset

  #set page(fill: rgb("#16181d"))
  #set text(fill: white, size: 14pt)

  #text(weight: "bold", typeset.site.title)
  #v(1fr)
  #text(size: 34pt, weight: "bold", typeset.page().title)
  ```

  Şablon dosya da okuyabilir: `image("../assets/images/logo.svg")`, `read(...)`. `default` temasının `templates/og.typ` dosyası etiketleri ve tarihi de gösteren tam bir örnektir.
- **Nereye yazılır:** `/og/` altına, sayfanın adresiyle ve içeriğe göre bir özetle: `/og/yazilar/matematik.03088be430.png`. Görsel değişince adı da değişir; sunucular dosyayı uzun süre saklayabilir.
- **Hız:** Görseller `.typeset/cache/og/`'de saklanır. Bir görsel yalnızca sayfanın bilgileri, site ayarları ya da şablonun okuduğu bir dosya değişince yeniden çizilir.

## PDF sürümleri: `pdf.typ`

Her sayfanın PDF'i, Typst'in kendi PDF çıktısıyla üretilebilir. Web sayfası temanın CSS'iyle görünür; PDF ise Typst'in dizgisiyle: sayfanın `#set text(...)`, `#set page(...)` gibi ayarları PDF'te geçerlidir. `site.toml`'da açın:

```toml
[build]
pdf = true
```

- **Hangi sayfalar:** 404 sayfaları dışındaki her sayfa. Bir sayfa frontmatter'da `pdf: false` ile çıkabilir; `[build] pdf` kapalıyken `pdf: true` yazan sayfa yine PDF alır. Liste ve etiket sayfalarının PDF'i yoktur.
- **Nereye yazılır:** sayfanın yanına, adresinin son parçasıyla: `/yazilar/ilk/` → `/yazilar/ilk/ilk.pdf`, ana sayfa → `/index.pdf`. Şablonlar adresi `page.pdf` ile bulur; Typeset'in kendi `page.html`'i "PDF olarak" bağlantısını gösterir (sözcük: `t("pdf.link")`):

  ```jinja
  {% if page.pdf %}<a href="{{ page.pdf }}" type="application/pdf">{{ t("pdf.link") }}</a>{% endif %}
  ```

- **Düzen:** Önce sitenin `templates/pdf.typ` dosyasına, sonra temanın `templates/pdf.typ` dosyasına bakılır. İkisi de yoksa Typeset'in kendi düzeni kullanılır: A4, başlık, tarih, özet, sayfa numaraları. `pdf.typ` sayfayı saran bir `template(body)` fonksiyonu tanımlar (Typst şablonlarının bilinen biçimi); sayfanın bilgilerini `@typeset/web` ile okur:

  ```typst
  #import "@typeset/web:0.1.0" as typeset

  #let template(body) = {
    set page(paper: "a5", numbering: "1")
    set text(font: "New Computer Modern", size: 10pt)
    text(size: 18pt, weight: "bold", typeset.page().title)
    body
  }
  ```

  Typeset'in düzeninden başlamak için `typeset.pdf-template(body)` çağırın; `default` temasının `templates/pdf.typ` dosyası bunu yapar ve başlıklara temanın rengini verir.
- **Bağlantılar:** `page-link`'ler ve `/` ile başlayan bağlantılar PDF'te tam adres olur (`https://ornek.com/hakkinda/`). Yayınlanmayan bir sayfaya giden bağlantının yalnızca metni kalır.
- **Belge bilgileri:** PDF'in başlığı, yazarları, anahtar sözcükleri (sayfanın terimleri) ve tarihi sayfadan gelir. PDF etiketlidir (ekran okuyucular için yapısı vardır) ve aynı sayfa her derlemede aynı dosyayı verir.
- **Web'e özel işaretler:** `class`, `raw-html`, `as-svg` gibi `@typeset/web` işaretleri PDF'te yalnızca içerikleriyle görünür; `raw-html`'in HTML'i PDF'e girmez.
- **Hız:** PDF'ler `.typeset/cache/pdf/`'de saklanır. Bir PDF yalnızca sayfa, site ayarları, sayfanın ya da şablonun okuduğu bir dosya değişince yeniden üretilir.

## CSS ve tasarım dosyaları: `assets/`

Temanın `themes/<ad>/assets/` klasörü ve sitenin `assets/` klasörü işlenerek yayınlanır:

- Dosya adlarına içerik özeti eklenir: `css/main.css` → `/assets/css/main.d784ff6b8f.css`. Dosya değişince adı da değişir; tarayıcılar dosyayı gönül rahatlığıyla uzun süre saklayabilir.
- CSS'teki `@import "_layout.css";` satırları tek dosyada birleştirilir; eski tarayıcılar için gereken önekler eklenir ve CSS küçültülür.
- Adı `_` ile başlayan dosyalar yalnızca içe aktarılır, ayrıca yayınlanmaz.
- CSS'teki `url(../images/logo.svg)` gibi bağlantılar varlığın yeni adına çevrilir; olmayan dosya hatadır.
- **Site kazanır:** Sitenin `assets/css/_variables.css` dosyası temanın aynı yoldaki dosyasının yerine geçer. Böylece temanın yalnızca renklerini ya da tek bir parçasını değiştirebilirsiniz. `default` temasındaki boş `_site.css` sitenin kendi kuralları içindir.

### TypeScript

`assets/` içindeki `.ts` ve `.tsx` dosyaları derlenip birleştirilir; şablonda `.ts` adıyla bağlanır:

```jinja
{{ script('js/main.ts') }}
```

Bu, betiği ve önceden yüklenecek parçalarını yazar (`<script type="module" src="/assets/js/main.4f1c2a9b7d.js">`). Ayrıntılar, sayfaya özel betikler, npm paketleri ve tür denetimi: [TypeScript betikleri](scripts.md).

Şablona bir bileşen (arama kutusu, sepet) `{{ island("islands/search.tsx", load="idle") }}` ile konur: [Etkileşimli parçalar](islands.md).

`static/` klasörü ise hiç işlenmez, olduğu gibi kopyalanır: `static/favicon.ico` → `/favicon.ico`.

## Kod renkleri

Kod blokları sınıflarla işaretlenir; renkleri CSS verir. Temanın renkleri yerine başka bir renk şeması için:

```sh
typeset util highlight-css --list                         # şemalar
typeset util highlight-css --light InspiredGitHub --dark OneHalfDark > assets/css/_code.css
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
| `#class("ad")` ile verilenler | `@typeset/web` |

Bütün liste: [ARCHITECTURE.md §10.5](ARCHITECTURE.md#105-eleman--html-eşleme-tablosu).

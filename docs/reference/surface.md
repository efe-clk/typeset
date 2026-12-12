# Açık yüzey: neye güvenilir?

Bu sayfa, Typeset'in dışarıya açtığı her şeyi listeler: siteler, temalar ve kancalar bunlara dayanır. Ayrıntılar bağlantı verilen belgelerdedir; burası tam listedir.

Her satırın bir durumu vardır:

- **kararlı:** 1.0 açık yüzeyinin parçasıdır, dondurulmuştur. Küçük (1.x) ve yama (1.x.y) sürümlerinde kırıcı değişiklik yapılmaz; kırıcı bir değişiklik yalnızca yeni bir ana sürümde (2.0), geçiş rehberi ve en az bir ana sürüm boyunca uyarılı eski yolla yapılır ([Uyumluluk politikası](../compatibility.md)).
- **iç:** Typeset'in kendi işi; haber verilmeden değişebilir. Şablonlarda, CSS'te ya da kancalarda kullanmayın.

`site.toml`, `theme.toml`, `_collection.toml` ve `_from_data.toml` anahtarlarının, frontmatter alanlarının, `@typeset/web` dışa aktarımlarının, `kararlı` satırların ve bütün alt komutların `--help` çıktılarının değişmeden korunduğunu anlık görüntü testleri denetler (`crates/typeset-site/tests/surface.rs`, `crates/typeset-cli/tests/surface.rs`): yüzeyi etkileyen her değişiklik bu testleri kırar.

## Komutlar

Ayrıntı: [Komutlar](../commands.md).

| Ad | Ne yapar | Durum |
|---|---|---|
| `typeset create <klasör> [--lang] [--theme]` | Yeni site | kararlı |
| `typeset dev` | Yerel sunucu, canlı yenileme | kararlı |
| `typeset build` | Siteyi `dist/`'e derler | kararlı |
| `typeset check` | Derler, yazmaz | kararlı |
| `typeset preview` | `dist/`'i yayındaki gibi sunar | kararlı |
| `typeset new page <yol>`, `typeset new collection <yol>` | Yeni sayfa, yeni koleksiyon | kararlı |
| `typeset theme add <kaynak>`, `theme list`, `theme remove <ad>` | Temaları kurmak, listelemek, kaldırmak | kararlı |
| `typeset theme upgrade <ad>`, `theme eject <ad> <dosya>` | Temayı güncellemek, temanın dosyasını siteye almak | kararlı |
| `typeset theme new <ad>`, `theme check [tema]`, `theme info [tema] [--format md\|json]` | Tema yazarı araçları: iskelet, denetim, ayar tablosu | kararlı |
| `typeset add`, `remove`, `install`, `vendor` | npm ve Typst paketleri | kararlı |
| `typeset info [--format json]` | Sürümler, hedef, önbellekler | kararlı |
| `typeset doctor`, `typeset clean` | Denetim, temizlik | kararlı |
| `typeset util render`, `typeset util highlight-css` | Araçlar | kararlı |
| `--format json` çıktısının alanları | Makinenin okuyacağı çıktı | kararlı |
| İnsan için yazılan mesajların metni | Hata ve uyarı cümleleri | iç |

## Çıkış kodları

| Kod | Anlamı | Durum |
|---|---|---|
| `0` | Başarılı | kararlı |
| `1` | Derleme hatası (ya da `--strict` ile uyarı) | kararlı |
| `2` | Yapılandırma ya da kullanım hatası | kararlı |

## Ortam değişkenleri

| Ad | Ne yapar | Durum |
|---|---|---|
| `TYPESET_ENV` | Varsayılan profil | kararlı |
| `TYPESET_<AYAR>` | `site.toml` ayarı (`TYPESET_BUILD__MINIFY`) | kararlı |
| `SOURCE_DATE_EPOCH` | Sabit derleme anı | kararlı |
| `NO_COLOR` | Renksiz çıktı | kararlı |

## Dizin düzeni

| Yol | Ne içerir | Durum |
|---|---|---|
| `site.toml` | Ayarlar | kararlı |
| `content/` | Sayfalar (`.typ`), sayfaların görselleri | kararlı |
| `content/**/_collection.toml` | Koleksiyon ayarları | kararlı |
| `content/**/_from_data.toml`, `_item.typ` | Veriden üretilen sayfalar | kararlı |
| `templates/` | Sitenin şablonları; temanınkileri ezer | kararlı |
| `assets/` | CSS, TypeScript, yazı tipleri; işlenir ve özetli adla yayınlanır | kararlı |
| `static/` | Olduğu gibi kopyalanır | kararlı |
| `data/` | Veri dosyaları (`.toml`, `.json`, `.yaml`, `.yml`, `.csv`); adları uzantısız yollarıdır | kararlı |
| `data/**/<ad>.schema.toml` | Aynı adlı veri dosyasının şeması | kararlı |
| `i18n/` | Arayüz sözcükleri | kararlı |
| `themes/<ad>/` | Temalar (`theme.toml`, `templates/`, `assets/`, `i18n/`, `static/`, `data/`, `typst/lib.typ`) | kararlı |
| `typeset.lock` | Kurulan temaların kaynağı, sürümü ve dosya özeti (`typeset theme` yazar) | kararlı |
| `fonts/` | Typst'in kullanacağı yazı tipleri | kararlı |
| `vendor/packages/` | Siteyle saklanan Typst paketleri | kararlı |
| `package.json`, `package-lock.json`, `node_modules/` | Betiklerin npm paketleri | kararlı |
| `tsconfig.json` | TypeScript ayarları | kararlı |
| `dist/` | Çıktı | kararlı |
| `.typeset/` | Önbellek ve çalışma dosyaları; içeriği | iç |

## Kancalar

Ayrıntı: [Yapılandırma: `[hooks]`](../configuration.md#hooks). Typeset bir kancaya yalnızca şu değişkenleri ve dosyaları verir; kanca ondan başka bir şey görmez.

| Ad | Ne içerir | Durum |
|---|---|---|
| `TYPESET_ROOT` | Sitenin klasörü (mutlak yol); kanca orada çalışır | kararlı |
| `TYPESET_OUT` | Kancanın yazacağı boş klasör: içindekiler sitenin çıktısına eklenir | kararlı |
| `TYPESET_DIST` | Yalnızca `post_build`: derlenmiş sitenin bir kopyası (salt okunur sayın) | kararlı |
| `TYPESET_BASE_URL` | Yayın adresi | kararlı |
| `TYPESET_ENV` | Profilin adı | kararlı |
| `TYPESET_DEV` | `typeset dev`'de `1`, değilse `0` | kararlı |
| `TYPESET_CHANGED` | `typeset dev`'de değişen dosyaların listesi (satır başına bir yol); ilk derlemede ve `typeset dev` dışında boş | kararlı |
| `--no-hooks` | Kancaları çalıştırmadan derler | kararlı |
| `typeset/hooks` modülü: `write`, `distFiles`, `readDist`, `changed`, `root`, `outDir`, `distDir`, `baseUrl`, `env`, `dev` | TypeScript kancalarının yardımcıları ([ayrıntı](../configuration.md#typescript-ve-javascript-kancaları)) | kararlı |
| `.typeset/cache/hooks/` | Derlenmiş kancalar ve `typeset-hooks.d.ts` | iç (yalnızca `typeset-hooks.d.ts`'in yolu kararlı) |

## `site.toml`

Ayrıntı: [Yapılandırma](../configuration.md). Her ayar profille (`[env.<ad>]`) ve ortam değişkeniyle de verilebilir.

| Anahtar | Tür | Ne işe yarar | Durum |
|---|---|---|---|
| `schema_version` | tam sayı | Biçim sürümü, `1` | kararlı |
| `title` | metin | Sitenin adı | kararlı |
| `author` | metin | Varsayılan yazar | kararlı |
| `base_url` | adres | Yayın adresi | kararlı |
| `default_lang` | metin | Sitenin dili | kararlı |
| `languages` | metin dizisi | Bütün diller | kararlı |
| `theme` | metin ya da tablo | `themes/` altındaki tema; tablo olarak `name` ve `options` | kararlı |
| `theme.name` | metin | Temanın adı (tablo biçiminde) | kararlı |
| `theme.options` | tablo | Temanın ayarları; temanın şemasına göre denetlenir | kararlı |
| `menu` | tablo | Adlı menüler | kararlı |
| `menu.<ad>[].title` | metin | Bağlantının yazısı | kararlı |
| `menu.<ad>[].url` | metin | Bağlantının adresi | kararlı |
| `menu.<ad>[].weight` | tam sayı | Öğenin sırası (küçük önce) | kararlı |
| `menu.<ad>[].children` | liste | Altındaki öğeler; aynı anahtarlarla | kararlı |
| `lang` | tablo | Dillere özel ayarlar | kararlı |
| `lang.<dil>.title` | metin | O dildeki site adı | kararlı |
| `lang.<dil>.menu` | tablo | O dildeki menüler | kararlı |
| `taxonomies` | tablo | Taksonomiler | kararlı |
| `taxonomies.<ad>.feed` | `true`/`false` | Terim beslemeleri | kararlı |
| `taxonomies.<ad>.paginate` | tam sayı | Terim sayfası başına yazı | kararlı |
| `taxonomies.<ad>.title` | metin ya da dil → metin | Görünen ad | kararlı |
| `build` | tablo | Derleme anahtarları | kararlı |
| `build.minify` | `true`/`false` | Küçültme | kararlı |
| `build.pdf` | `true`/`false` | Sayfaların PDF sürümü | kararlı |
| `build.search` | `true`/`false` | Site içi arama | kararlı |
| `build.og_images` | `true`/`false` | Paylaşım görselleri | kararlı |
| `build.drafts` | `true`/`false` | Taslakları yayınla | kararlı |
| `build.future` | `true`/`false` | İleri tarihlileri yayınla | kararlı |
| `build.sitemap` | `true`/`false` | `sitemap.xml` | kararlı |
| `build.robots` | `true`/`false` | `robots.txt` | kararlı |
| `build.not_found` | `true`/`false` | Hazır 404 sayfası | kararlı |
| `build.math` | `"mathml"`/`"svg"` | Denklemlerin biçimi | kararlı |
| `build.related` | tablo | İlgili sayfalar: `by` (sayılan taksonomiler), `limit` (en fazla kaç sayfa) | kararlı |
| `build.reading_speed` | tam sayı ya da dil → tam sayı | Okuma süresi için dakikadaki sözcük sayısı | kararlı |
| `images` | tablo | Görsel sürümleri | kararlı |
| `images.widths` | tam sayı dizisi | Genişlikler | kararlı |
| `images.avif` | `true`/`false` | AVIF sürümleri | kararlı |
| `images.quality` | 1–100 | AVIF kalitesi | kararlı |
| `feeds` | tablo | Beslemeler | kararlı |
| `feeds.formats` | dizi | `atom`, `rss`, `json` | kararlı |
| `feeds.limit` | tam sayı | Beslemedeki yazı sayısı | kararlı |
| `seo` | tablo | Önizleme ayarları | kararlı |
| `seo.image` | metin | Varsayılan önizleme görseli | kararlı |
| `seo.twitter` | metin | X hesabı | kararlı |
| `scripts` | tablo | TypeScript betikleri | kararlı |
| `scripts.minify` | `true`/`false` | Betikleri küçült | kararlı |
| `scripts.env` | tablo | `import.meta.env` değerleri | kararlı |
| `scripts.typecheck` | `"auto"`/`"always"`/`"off"` | Tür denetimi | kararlı |
| `scripts.budget_kb` | tam sayı | Sayfa başına betik boyutu uyarısı (gzip, KB) | kararlı |
| `scripts.integrity` | `true`/`false` | SRI öznitelikleri | kararlı |
| `hooks` | tablo | Derleme kancaları | kararlı |
| `hooks.pre_build` | komut dizisi | Derlemeden önce çalışan kancalar | kararlı |
| `hooks.post_build` | komut dizisi | Derlemeden sonra çalışan kancalar | kararlı |
| `hooks.timeout` | tam sayı (saniye) | Bir kancanın en uzun süresi | kararlı |
| `hooks.runtime` | `"auto"`/`"node"`/`"bun"`/`"deno"` | TypeScript ve JavaScript kancalarının çalıştırıcısı | kararlı |
| `extra` | tablo | Serbest değerler | kararlı |
| `env` | tablo | Profiller: `[env.<ad>]` | kararlı |

## `theme.toml`

Ayrıntı: [Temalar](../themes.md#themetoml).

| Anahtar | Tür | Ne işe yarar | Durum |
|---|---|---|---|
| `schema_version` | tam sayı | Biçim sürümü, `1` | kararlı |
| `name` | metin | Temanın adı; klasörünün adıyla aynı | kararlı |
| `version` | sürüm | Temanın sürümü (`1.2.0`) | kararlı |
| `typeset` | sürüm aralığı | Temanın çalıştığı Typeset sürümleri; dışındaysa uyarı | kararlı |
| `description`, `license`, `authors`, `homepage` | metin | Tanıtım bilgileri | kararlı |
| `extends` | metin | Üstüne kurulduğu tema | kararlı |
| `languages` | metin dizisi | `i18n/`'de sözcükleri olan diller | kararlı |
| `npm` | tablo | Betiklerinin istediği npm paketleri ve sürüm aralıkları | kararlı |
| `options` | tablo | Temanın ayarları: `[options.<ad>]` (aşağıda) | kararlı |

Bir ayarın (`[options.<ad>]`) anahtarları; ayrıntı: [Temanın ayarları](../themes.md#temanın-ayarları).

| Anahtar | Ne işe yarar | Durum |
|---|---|---|
| `type` | `string`, `int`, `float`, `bool`, `color`, `url`, `date`, `datetime`, `enum`, `image`, `list`, `object` | kararlı |
| `default`, `required` | Varsayılan değer; zorunlu mu | kararlı |
| `min`, `max`, `pattern` | Sınırlar ve izinli biçim | kararlı |
| `values`, `items`, `fields` | `enum`'un değerleri, `list`'in öğeleri, `object`'in alanları | kararlı |
| `label`, `description` | İnsanlar için ad ve açıklama (tek metin ya da dile göre tablo) | kararlı |
| `deprecated`, `renamed_from` | Kullanımdan kalkan ayar, ayarın eski adı | kararlı |
| `css` | Ayarın değerini taşıyan CSS özel özelliği | kararlı |

## `typeset.lock`

`typeset theme` komutları yazar; okumak serbesttir, elle düzenlenmez. Ayrıntı: [Temalar](../themes.md#typesetlock).

| Anahtar | Ne içerir | Durum |
|---|---|---|
| `version` | Biçim sürümü, `1` | kararlı |
| `[[theme]]` | Kurulan her tema için bir tablo, ada göre sıralı | kararlı |
| `name`, `version` | Temanın adı ve kurulan sürümü | kararlı |
| `source` | Nereden kurulduğu; hazır temalarda `typeset:<ad>` | kararlı |
| `ref`, `commit` | Git kaynaklarında istenen sürüm adı ve karşılık geldiği commit | kararlı |
| `hash` | Dosyaların özeti (`blake3:…`); nasıl hesaplandığı iç | kararlı |

## `_collection.toml`

Ayrıntı: [İçerik yazmak](../content.md#koleksiyonlar-blog-haberler-notlar).

| Anahtar | Tür | Ne işe yarar | Durum |
|---|---|---|---|
| `title` | metin | Üretilen liste sayfasının başlığı | kararlı |
| `sort_by` | `"date"`/`"weight"`/`"title"` | Sıralama | kararlı |
| `order` | `"asc"`/`"desc"` | Yön | kararlı |
| `paginate` | tam sayı | Liste sayfası başına yazı | kararlı |
| `template` | metin | Liste sayfasının şablonu | kararlı |
| `feed` | `true`/`false` | Koleksiyonun beslemesi | kararlı |
| `schema` | tablo | Yazıların frontmatter alanları (aşağıda) | kararlı |

## `_from_data.toml`

Ayrıntı: [İçerik yazmak](../content.md#veriden-sayfa-_from_datatoml).

| Anahtar | Tür | Ne işe yarar | Durum |
|---|---|---|---|
| `data` | metin | Veri dosyasının adı; `{lang}` dil başına dosya demektir | kararlı |
| `items` | metin | Dosyanın içindeki listenin yolu | kararlı |
| `slug` | metin | Adresin son parçasını veren alan ya da `{alan}`lı metin | kararlı |
| `lang` | metin | Sayfanın dilini veren alan | kararlı |
| `template` | metin | Sayfanın Typst dosyası, varsayılan `_item.typ` | kararlı |
| `draft` | metin | Sayfayı taslak yapan alan | kararlı |
| `filter` | tablo | Kayıtta aranan değerler | kararlı |
| `fields` | tablo | Frontmatter alanı = kaydın alanı ya da `{alan}`lı metin | kararlı |

## Şemalar

`_collection.toml`'un `[schema]`'sı, `data/<ad>.schema.toml` ve `theme.toml`'un `[options]`'ı. Ayrıntı: [İçerik yazmak](../content.md#şemalar-alanları-denetlemek), [Temalar](../themes.md#temanın-ayarları).

| Ne | Durum |
|---|---|
| Türler: `string`, `int`, `float`, `bool`, `date`, `datetime`, `enum`, `color`, `url`, `image`, `markup`, `list`, `object` | kararlı |
| Yalnızca içerik şemalarında `page` ve `ref` | kararlı |
| Alan anahtarları: `type`, `required`, `default`, `min`, `max`, `pattern`, `values`, `items`, `fields`, `to`, `key`, `label`, `description`, `deprecated`, `renamed_from` | kararlı |
| Yalnızca içerik şemalarında `strict`; yalnızca tema ayarlarında `css` | kararlı |
| Hata iletilerinin metni | iç |

## Frontmatter

Ayrıntı: [İçerik yazmak](../content.md#frontmatter-alanları). Listede olmayan alanlar serbesttir ve `page.frontmatter`'dan okunur.

| Alan | Tür | Ne işe yarar | Durum |
|---|---|---|---|
| `title` | metin | Başlık | kararlı |
| `summary` | metin | Kısa açıklama | kararlı |
| `date` | `datetime` | Yayın tarihi | kararlı |
| `updated` | `datetime` | Güncelleme tarihi | kararlı |
| `draft` | `true`/`false` | Taslak | kararlı |
| `noindex` | `true`/`false` | Arama motorlarına kapalı | kararlı |
| `weight` | tam sayı | Sıra | kararlı |
| `series_order` | tam sayı | Serideki sıra | kararlı |
| `menu` | metin, tablo ya da liste | Sayfanın menüleri: `name`, `weight`, `title`, `parent` | kararlı |
| `tags` | metin(ler) | Etiketler | kararlı |
| `categories` | metin(ler) | Kategoriler | kararlı |
| `aliases` | metin(ler) | Eski adresler | kararlı |
| `author` | metin(ler) | Yazarlar | kararlı |
| `template` | metin | Sayfanın şablonu | kararlı |
| `slug` | metin | Adresin son parçası | kararlı |
| `lang` | metin | Sayfanın dili | kararlı |
| `translation_key` | metin | Çevirileri bağlar | kararlı |
| `image` | metin | Önizleme görseli | kararlı |
| `canonical` | metin | Asıl adres | kararlı |
| `pdf` | `true`/`false` | PDF sürümü | kararlı |
| `scripts` | metin(ler) | Sayfaya özel betikler | kararlı |
| `islands_load` | metin | Sayfanın `island()` çağrılarında `load` yazılmamışsa kullanılan yükleme zamanı | kararlı |
| Tanımlı taksonomilerin adları (`series`…) | metin(ler) | Terimler | kararlı |

## `@typeset/web`

`#import "@typeset/web:0.1.0": …`. Ayrıntı: [İçerik yazmak](../content.md#typesetweb-sayfadan-siteye-ulaşmak).

| Ad | Tür | Ne işe yarar | Durum |
|---|---|---|---|
| `site` | sözlük | `site.toml`'dan site bilgileri; `site.theme` temanın adı, sürümü ve ayarları | kararlı |
| `page` | işlev | Bu sayfanın bilgileri: `page()` | kararlı |
| `pages` | işlev | Sayfalar: `pages()`; `collection`, `lang`, `taxonomy`, `term`, `where`, `sort`, `limit`, `offset` ile sorgu | kararlı |
| `group-by` | işlev | Sayfaları yıla, aya, taksonomiye ya da alana göre gruplar: `name`, `date`, `url`, `pages` | kararlı |
| `menu` | işlev | Menünün öğeleri: `menu("main")`, `lang`; öğede `title`, `url`, `children`, `current`, `active` | kararlı |
| `collection` | işlev | Koleksiyonun sıralı sayfaları | kararlı |
| `terms` | işlev | Taksonominin terimleri | kararlı |
| `page-link` | işlev | Sayfalar arası bağlantı | kararlı |
| `class` | işlev | Sınıflı kutu ya da etiket | kararlı |
| `raw-html` | işlev | Denetlenmeyen HTML | kararlı |
| `as-svg` | işlev | İçeriği SVG olarak çizer | kararlı |
| `script` | işlev | Sayfaya betik ekler | kararlı |
| `data` | işlev | Betiğe veri verir | kararlı |
| `data-file` | işlev | `data/`'daki bir veri dosyasının içeriği | kararlı |
| `item` | işlev | Veriden üretilen sayfanın kaydı | kararlı |
| `island` | işlev | Etkileşimli parça: bir betiği sayfadaki yerine bağlar (`props`, `load`, `margin`, `timeout`, `inline`, `id`, `class`, `tag`) | kararlı |
| `pdf-template` | işlev | Gömülü PDF düzeni (`pdf.typ` için) | kararlı |
| `_` ile başlayan adlar | | Paketin kendi yardımcıları | iç |

### Temanın Typst yardımcıları

| Paket | Ne verir | Durum |
|---|---|---|
| `@typeset/theme:0.1.0` | Etkin temanın (ya da genişlettiği temalardan `typst/lib.typ`'si olan ilkinin) `typst/lib.typ`'si | kararlı |
| `@typeset/theme-<tema>:0.1.0` | Adı verilen temanın `typst/lib.typ`'si; yalnızca sitenin tema zincirindeki temalar | kararlı |

## Şablonlar

Ayrıntı: [Şablonlar ve temalar](../templates.md), genişletme kuralları: [Şablonları genişletmek](../templates.md#şablonları-genişletmek).

### Değişkenler

| Ad | Ne içerir | Durum |
|---|---|---|
| `site` | Site bilgileri, sayfanın dilinde | kararlı |
| `theme` | Temanın adı, sürümü, ayarları (`options`) ve ayar stil dosyasının adresi (`css`) | kararlı |
| `page` | Sayfanın bilgileri, HTML'i, içindekiler, SEO bilgileri; sayfayla ilişkili sayfalar (`related`, `series`, `previous`, `next`, `backlinks`) | kararlı |
| `pages` | Bütün sayfalar; çağrılınca sorgu: `pages(collection, lang, taxonomy, term, where, sort, limit, offset)` | kararlı |
| `lang` | Sayfanın dili | kararlı |
| `home` | Dilin ana sayfası | kararlı |
| `collections` | Dildeki koleksiyonlar | kararlı |
| `sections` | Dildeki koleksiyonların ağacı: `name`, `title`, `url`, `pages`, `sections` | kararlı |
| `taxonomies` | Taksonomiler ve terimleri | kararlı |
| `feeds` | Sayfayla ilgili beslemeler | kararlı |
| `collection` | Liste sayfasında koleksiyon | kararlı |
| `paginator` | Sayfalanmış listede | kararlı |
| `taxonomy`, `term` | Taksonomi ve terim sayfalarında | kararlı |
| `data` | `data/`'daki veri dosyaları, adlarıyla (`data.ekip`, `data.kurum.birimler`) | kararlı |
| `search` | Arama dosyalarının adresi; arama kapalıysa boş | kararlı |
| `__` ile başlayan değişkenler | Gömülü parçaların iç verisi; şablonda kullanmak uyarı verir | iç |

### İşlevler ve filtreler

| Ad | Ne yapar | Durum |
|---|---|---|
| `url(yol, absolute=false)` | Site yolu ya da tam adres | kararlı |
| `asset(yol)` | `assets/`'teki dosyanın yayın adresi | kararlı |
| `script(yol)` | Betik ve önyüklemeleri | kararlı |
| `island(yol, props={}, load="load", margin, timeout, id, class, tag, body)` | Etkileşimli parça; `@typeset/web`'deki `island` ile aynı | kararlı |
| `t(anahtar)` | Arayüz sözcüğü | kararlı |
| `date(biçim)` filtresi | Tarih biçimi | kararlı |
| `group_by(neye)` filtresi | Sayfa listesini gruplar; `@typeset/web`'deki `group-by` ile aynı | kararlı |
| minijinja'nın kendi filtreleri ve işlevleri | `length`, `items`, `default`… | kararlı (minijinja'nın sözü kadar) |

### Gömülü şablonlar ve parçalar

| Ad | Ne yapar | Durum |
|---|---|---|
| `base.html`, `page.html`, `collection.html`, `taxonomy.html`, `term.html`, `404.html` | Gömülü şablonlar; site ya da tema aynı adla ezer | kararlı (ad ve blokları); içeriği iç |
| `typeset/head.html` | `<head>`'in SEO bölümü | kararlı (ad); içeriği iç |
| `typeset/search.html` | Arama kutusu | kararlı (ad); içeriği iç |
| `@theme/<ad>` | Temanın şablonu; tema başka bir temayı genişletiyorsa onlarınki de (sitedeki aynı adlı şablon onu genişletebilir) | kararlı |
| `@theme:<tema>/<ad>` | Adı verilen temanın kendi şablonu: bir tema, genişlettiği temanın şablonunu böyle genişletir | kararlı |
| `@typeset/<ad>` | Gömülü şablon ya da parça (`@typeset/typeset/head.html`) | kararlı |
| `base.html`'in blokları: `head`, `main` | Gömülü şablonları genişletmek | kararlı |
| `@` ile başlayan şablon adları | `typeset`'e ayrılmış | kararlı |

### Arayüz sözcükleri

| Anahtar | Durum |
|---|---|
| `not_found.title`, `not_found.text`, `not_found.home` | kararlı |
| `pdf.link` | kararlı |
| `months.long`, `months.short` | kararlı |

## Çıktı

| Ne | Durum |
|---|---|
| Sayfa adresleri (`/yazilar/ilk/`), beslemelerin, site haritasının, PDF'lerin adları | kararlı |
| [HTML'deki sınıf adları](../templates.md#htmlde-sınıf-adları) (`math`, `frame`, `footnotes`, `hl-*`…) | kararlı |
| `_redirects.caddy` biçimi | kararlı |
| `/assets/` altındaki dosyaların özetli adları | iç (şablonda `asset()` kullanın) |
| `/assets/typeset/` (matematik fontu), `data-typeset-script`, `typeset-data-<ad>` | iç |
| Betiklerin `"typeset"` modülü: `data`, `theme`, `hydrate`, `channel`; `Island`, `IslandContext`, `Channel`, `PageData`, `Collections` ve `CollectionPage` türleri | kararlı |
| Betiklerin `"typeset/data/<ad>"` modülleri: veri dosyasının içeriği (`default`), türü şemasından ya da veriden | kararlı |
| Betiklerin `"typeset/islands/preact"`, `react`, `solid`, `vue`, `svelte` modülleri: `mount(bileşen, props?)`; `"typeset/islands/element"`: `mount(etiket, props?)`, `define(etiket, init)` | kararlı |
| `.vue` ve `.svelte` dosyaları `assets/` altında: `_` ile başlamayan her biri bir etkileşimli parçadır | kararlı |
| Etkileşimli parçaların `data-island`, `data-island-ready`, `data-island-error` öznitelikleri (CSS'te seçmek için) | kararlı (ad); `data-island`'ın değeri iç |
| `data-load`, `data-margin`, `data-timeout`, `data-props`, `typeset-props-…` | iç |

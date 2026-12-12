# Faz 16 — İçerik katmanı: veri, şemalar, veriden sayfa, sorgular

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 14. Ortak şema motoru 14.2'de yazılır, burada kullanılır.

## Bağlam: bugün ne var

- `crates/typeset-site/src/data.rs`: sayfaların `@typeset/web` üzerinden gördüğü site verisi (`site`, `page()`, `pages()`, `collection()`, `terms()`). Önce onu oku: bu faz onu genişletir, paralel bir sistem kurmaz.
- Koleksiyonlar içerik klasöründeki `_collection.toml` ile tanımlanır (`collections.rs`): `sort_by`, `order`, `paginate`, `template`, `feed`. Şemalar oraya eklenir, `site.toml`'a değil.
- Frontmatter, `#metadata(…)<frontmatter>` ile yazılır. Bilinen alanların türü denetlenir; bilinmeyen alanlar serbesttir.
- Sayfa önbelleği, sayfanın okuduğu **her dosyayı** kaydeder (`cache.rs`). Typst'ten okunan veri dosyasının bağımlılığı bu yüzden kendiliğinden doğrudur.
- `series` showcase'te bir taksonomi olarak kullanılıyor. Sırası ve önceki/sonraki bağlantısı yok.
- Typst'in `toml()`, `json()`, `yaml()`, `csv()` işlevleri tek sayfada çalışıyor. Bu fazın katkısı:
  - site düzeyinde paylaşım,
  - şema,
  - sayfa üretimi,
  - sorgular.
- YAML ve CSV için `serde_yaml` ve `csv` zaten bağımlılık ağacında (Typst'ten). Yeni ayrıştırıcı eklenmez.

## Sahibin kararı gereken noktalar

**Karar (12.12.2026):** üçünde de önerilen seçenek uygulanır.

1. **Veriden sayfa nerede tanımlanır?**
   - **Önerilen:** içerik klasöründe `_from_data.toml` + öğe şablonu `_item.typ`. Klasör adresi, dili ve koleksiyon kuralları bugünkü `_collection.toml` düzeniyle aynı çalışır.
   - Alternatif: `site.toml` `[[pages.from_data]]` (her şey tek dosyada, ama dil ve adres kuralları yeniden yazılır).
2. **Veri dosyaları TypeScript'te de içe aktarılabilsin mi** (`import ekip from "typeset/data/team"`, türleriyle; derlemede pakete gömülür)?
   - Önerilen: evet.
3. **Frontmatter'dan menüye otomatik ekleme** (`menu: "main"`, `menu_weight: 10`)?
   - Önerilen: evet. Elle yazılan menülerle birleşir.

## Hedef kullanım

```toml
# data/team.toml
[[members]]
slug = "ayse"
name = "Ayşe Yılmaz"
role = "Editör"
joined = 2024-03-01
```

```typst
#import "@typeset/web:0.1.0": data-file, pages
#for m in data-file("team").members [ - #m.name (#m.role) ]

#let son = pages(collection: "blog", where: p => "typst" in p.tags, sort: "-date", limit: 5)
```

```toml
# content/ekip/_from_data.toml
data = "team"          # data/team.toml
items = "members"      # dosyanın içindeki dizi
slug = "slug"          # adres parçası alanı
[fields]               # öğe alanı → frontmatter alanı
title = "name"
date = "joined"
```

```toml
# content/blog/_collection.toml
sort_by = "date"
[schema]
title  = { type = "string", required = true }
date   = { type = "date", required = true }
rating = { type = "int", min = 1, max = 5 }
cover  = { type = "image" }
author = { type = "ref", to = "data:team.members" }
level  = { type = "enum", values = ["başlangıç", "orta", "ileri"], default = "orta" }
strict = true          # şemada olmayan alan hata
```

## Adımlar

### 16.1 Veri dosyaları

- [x] Klasör ve katmanlar:
  - `data/` klasörü; katmanlar site > tema (> üst tema). Aynı adlı dosyada site kazanır; derin birleştirme yapılmaz.
  - Biçimler: `.toml`, `.json`, `.yaml`/`.yml`, `.csv` (başlık satırıyla; sayılar ve tarihler metin kalır; şemayla türe çevirme 16.2'de).
  - Aynı adın iki biçimde bulunması (`team.toml` ve `team.json`) hata verir.
- [x] Erişim yolları:
  - Typst: `data-file("team")`, alt klasör için `data-file("org/units")`.
    - Gerçek dosya World üzerinden okunur, bağımlılık kaydına kendiliğinden girer.
    - Biçime göre Typst'in kendi işlevi kullanılır; Rust tarafında ikinci bir çevirme yapılmaz.
  - Şablonlarda `data.team`.
    - Rust'ta okunur ve derleme başına bir kez ayrıştırılır.
    - `typeset dev`'in sakladığı sayfa, şablonun okuduğu veri dosyalarının özetiyle geçerlidir (şablon çıktısının diskte önbelleği yoktur).
  - TypeScript (karar 2):
    - Sanal modül `typeset/data/<ad>`, JSON olarak gömülür.
    - Türü veriden ya da şemadan üretilir: `env.d.ts` (ayrı bir `data.d.ts` yerine: aynı dosya öteki `typeset` modüllerini de bildirir).
- [x] Hatalar dosya, satır ve sütunla gösterilir (TOML/JSON/YAML konumları; CSV'de satır numarası).
- [x] `pre_build` kancasının `data/`'ya yazdığı dosyalar normal veri dosyası gibi çalışır. Belgede "uzak veri" örneği bulunur (Faz 13 kancasıyla JSON çekmek).
- [x] `typeset dev`: veri dosyası değişince yalnızca onu okuyan sayfalar ve şablon çıktıları yenilenir.

### 16.2 Şemalar: koleksiyonlar ve veri dosyaları

- [x] 14.2'deki şema motoru kullanılır; ek türler:
  - `ref`: başka bir şeye bağlantı.
    - `to = "collection:blog"`: o koleksiyonda bir sayfanın yolu ya da slug'ı.
    - `to = "data:team.members"`: veri dizisinde `slug` (ya da `key = "id"`) alanı.
    - Kırık başvuru konumlu hata verir.
  - `page`: sitede var olan bir sayfa yolu.
  - `markup`: Typst biçimlendirmesi içeren metin. Veriden sayfada `eval` ile içerik olur.
- [x] Koleksiyon şeması:
  - `_collection.toml` `[schema]`.
  - `strict = true` ise şemada olmayan alan hata verir; değilse serbesttir (bugünkü davranış).
  - Bilinen frontmatter alanları (`title`, `date`, …) şemada daraltılabilir, örneğin `required`. Türleri değiştirilemez.
  - Varsayılanlar `page()` verisine işlenir; şablon ve Typst varsayılanı hazır görür.
- [x] Veri dosyası şeması: `data/team.schema.toml` (veriyle yan yana).
- [x] Hata konumu: frontmatter'daki **alanın** satırı.
  - Typst sözdizim ağacından alan anahtarının `span`'ı bulunur.
  - Bulunamazsa `#metadata` satırı gösterilir (bugünkü gibi).
- [x] `typeset check` bütün şema ihlallerini tek seferde listeler (ilk hatada durmaz).
- [x] `typeset new page blog/yeni` zorunlu alanları şemadan doldurarak iskelet yazar: `date` bugünün tarihi, `enum` için ilk değer ve seçenekler yorumda.
- [x] TypeScript türleri:
  - `typeset` modülünde `PageData`, `Collections` ve `CollectionPage<"blog">` (sayfa verisi ve koleksiyon başına alan türleri). Ayrı bir `collections.d.ts` yerine `env.d.ts`'te: bütün modül bildirimleri orada.
  - Şeması olan veri dosyasının `typeset/data/<ad>` türü şemadan gelir.
  - `data()` ile gelen sayfa verisi bu türlerle yazılabilir.

### 16.3 Veriden sayfa üretimi (karar 1)

- [x] `_from_data.toml` alanları:
  - `data`: veri dosyası adı.
  - `items`: dizinin yolu; dosya kendisi diziyse boş.
  - `slug`: alan adı ya da kalıp, örneğin `"{year}-{slug}"`.
  - `[fields]`: öğe alanı → frontmatter eşlemesi.
  - `template`: varsayılanı `_item.typ`.
  - `filter`: alan = değer (ya da değerlerden biri).
  - `draft`: alan adı; öğeyi taslak yapar.
- [x] Öğe şablonu `_item.typ`: öğeyi `item()` ile alır (`#import "@typeset/web:0.1.0": item`). Kendi `#metadata`'sı da olabilir; `[fields]` onun üstüne yazılır.
- [x] Üretilen sayfalar her bakımdan sayfadır:
  - Adres, dil, çeviri bağları (`translation_key` alanıyla).
  - Taksonomiler, sitemap, arama dizini, beslemeler.
  - Paylaşım görseli, PDF sürümü, `aliases`.
  - Klasörde `_collection.toml` varsa koleksiyona girer: sıralama, sayfalama, liste sayfası.
- [x] Çok dilli veri: iki yol desteklenir.
  - Dil başına dosya: `team.tr.toml`, `team.en.toml` (`data = "team.{lang}"`).
  - Öğede dil alanı (`lang = "lang"`).
  - Hangisinin kullanıldığı `_from_data.toml`'da yazılır.
- [x] Hatalar ve sınırlar:
  - Aynı slug iki öğede: iki öğenin konumuyla hata.
  - Elle yazılmış bir sayfayla adres çakışması: mevcut çakışma denetimi.
  - Boş veri: uyarı.
  - Öğe başına derleme: önbellek anahtarına öğenin özeti girer. Bir öğe değişince yalnızca onun sayfası derlenir.
- [x] Ölçek: 5.000 öğelik veriden sayfa üretimi testle ölçülür, sonuç ARCHITECTURE'a yazılır (Faz 17.7 ile birlikte).

### 16.4 Sorgular ve sayfa ilişkileri

- [x] `pages(collection:, lang:, taxonomy:, term:, where:, sort:, limit:, offset:)` (Typst).
  - `where` bir Typst işlevidir; filtreleme `lib.typ`'de yapılır, Rust değişmez. Şablonda `where={"alan": değer}`.
  - `sort`: `"-date"`, `("weight", "title")` gibi çok anahtarlı sıralama; eşitlikte yol sırası (deterministik).
- [x] `group-by(pages, "year")` / `"month"` / taksonomi: arşiv sayfaları için gruplar.
- [x] Sayfa verisine eklenen alanlar (Rust'ta bir kez hesaplanır, `page()` ve şablonda):
  - `related`: ortak taksonomi terimi sayısına göre en fazla N sayfa; eşitlikte tarih, sonra yol. Ayar: `[build] related = { by = ["tags", "categories"], limit = 3 }`.
  - `series`:
    - Serinin adı ve sıralı sayfaları.
    - Bu sayfanın sırası, önceki ve sonraki sayfa.
    - Sıra `series_order` frontmatter alanıyla, yoksa tarihle.
  - `previous` / `next` (`paginator`'daki adlarla aynı olsun diye `prev` değil): koleksiyon sırasında önceki ve sonraki sayfa.
  - `backlinks`: bu sayfaya bağlantı veren sayfalar (`page-link` ve `/adres/`). Site verisini okuyan sayfaların (listeler) bağlantıları sayılmaz; nedeni ARCHITECTURE'da.
  - `word_count`, `reading_time` (dakika; dile göre sözcük/dakika ayarı).
- [x] Şablonlarda aynı sorgular: `pages(...)` işlevi ve `group_by` filtresi.
- [x] Hepsi ikinci geçiş kuralına uyar (Faz 3.4): sorguyu kullanan sayfa son veriyle denetlenir.
- [x] `default` ve `docs` temaları bunları kullanır:
  - ilgili yazılar kutusu,
  - seri gezinmesi,
  - önceki/sonraki,
  - okuma süresi.

### 16.5 Menüler

- [x] Dil başına menüler zaten var (`[lang.<dil>] menu.<ad>`, 6.1).
- [x] Frontmatter'dan menü (karar 3):
  - Yazım: `menu: "main"` ya da `menu: (name: "main", weight: 10, title: "Kısa ad", parent: "/rehber/")`.
  - Elle yazılan menü öğeleriyle `weight`'e göre birleşir.
  - `parent` ile alt menü oluşur; şablonda `item.children`.
- [x] Menü öğesine `active` bilgisi eklenir (geçerli sayfa ya da altı); şablonlar elle karşılaştırma yapmaz. Yalnızca geçerli sayfa: `current`.
- [x] `site.toml` öğeleri de `weight` ve `children` alır; Typst'te `menu("main")`.
- [x] `default` ve `docs` temaları alt menüleri açılır kutuda gösterir.

### 16.6 Belgeler

- [x] `docs/content.md`'ye yeni bölümler:
  - Veri dosyaları, şemalar, veriden sayfa.
  - Sorgular, ilgili yazılar, seriler, geri bağlantılar.
  - Frontmatter'dan menü.
- [x] `docs/configuration.md` (`_collection.toml` `[schema]`, `_from_data.toml`, `[build] related`) ve `docs/templates.md` (yeni şablon değişkenleri).
- [x] `docs/reference/surface.md` güncel; yüzey testi yeni anahtarları yakalar.
- [ ] (Sürüm çıkarken, sürüm numarasıyla birlikte; daha önce çekilirse hazır temalar geliştirme sürümünde açılmaz.) Hazır temaların `theme.toml`'ındaki `typeset` alt sınırı yayımlanacak sürüme çekilir: şablonları artık `page.related` gibi yeni alanları kullanıyor, eski sürümde hata verir.
- [x] Showcase:
  - "Ekip" sayfaları `data/team.toml`'dan.
  - Şemalı bir koleksiyon.
  - Seri gezinmesi, ilgili yazılar ve yıl arşivi.

## Testler

- [x] Birim testleri:
  - Her veri biçimi ve hata konumları.
  - Katman önceliği.
  - Şema türleri ve kısıtları; `ref` ve kırık başvuru.
  - Slug kalıbı ve çakışmalar.
  - `related` ve seri sırası (deterministik).
  - Menü birleştirme.
- [x] Anlık görüntü testleri: veriden üretilen sayfa, sorgu sonuçları, seri ve ilgili yazı HTML'i.
- [x] `cached_equals_clean.rs`'e yeni değişiklik türleri:
  - Veri dosyası değişir.
  - Şema değişir.
  - Veriden sayfa eklenir ya da silinir.
  - Bir öğe değişir (yalnızca onun sayfası derlenir).
  - Seri sırası değişir.
- [x] `tests/sites/blog`'a veri dosyası, `_from_data.toml` ve şema eklenir; tekrarlanabilirlik testi geçer.
- [x] Ölçek testi: 5.000 öğe (16.3).

## Çıkış kriteri

- Veri dosyaları Typst, şablon ve TypeScript'ten aynı adla okunuyor.
- Veriden sayfa üretiliyor; üretilen sayfalar elle yazılanlar gibi her özelliği alıyor.
- Koleksiyonlar ve veri dosyaları şemayla, alan satırını gösteren hatalarla denetleniyor.
- İlgili yazılar, seriler, geri bağlantılar ve sorgular deterministik.
- Artımlı derleme temiz derlemeyle bayt bayt aynı.

## Kapsam dışı

- Derleme sırasında uzak veri çekmek (bunun yolu `pre_build` kancası, Faz 13).
- Veritabanı.
- Markdown/MDX içerik.
- Yönetim paneli: ayrı faz (Faz 19).

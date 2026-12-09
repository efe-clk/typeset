# Faz 16 — İçerik katmanı: veri dosyaları, koleksiyon şemaları, veriden sayfa

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 15.

## Bağlam

`crates/typeset-site/src/data.rs` zaten var (Faz 3.4'teki veri API'si). Önce onu oku: bu faz onu genişletir, paralel bir sistem kurmaz. Typst'in kendi `toml()`, `json()`, `yaml()`, `csv()` işlevleri tek sayfada zaten çalışıyor; bu fazın katkısı site düzeyinde paylaşım, şema ve sayfa üretimidir.

## Adımlar

### 16.1 Veri dosyaları

- [ ] `data/` klasörü (tema katmanı + site katmanı, site kazanır): `.toml`, `.json`, `.yaml`/`.yml`, `.csv`
- [ ] Typst: `data-file("authors")`, alt klasör `data-file("team/members")`; şablon: `data.authors`
- [ ] Okunan veri dosyası sayfanın bağımlılık kaydına girer (Faz 4.4): dosya değişince yalnızca onu okuyan sayfalar yeniden derlenir
- [ ] Ayrıştırma hataları dosya ve satırla

### 16.2 Koleksiyon şemaları

```toml
[collections.blog.schema]
title  = { type = "string", required = true }
date   = { type = "date", required = true }
series = { type = "string" }
rating = { type = "int", min = 1, max = 5 }
cover  = { type = "image" }
```

- [ ] Türler: `string`, `int`, `float`, `bool`, `date`, `datetime`, `url`, `image`, `string[]`, `enum`
- [ ] İhlal = hata, frontmatter'ın dosya ve satırıyla; `strict = true` ise tanınmayan alan da hata, değilse serbest (mevcut davranış)
- [ ] Şemadan TypeScript türü: `.typeset/types/collections.d.ts` (Faz 9.6'daki sayfa verisi türlerinin yanına)

### 16.3 Veriden sayfa üretimi

```toml
[[pages.from_data]]
data     = "products"
template = "product.typ"
path     = "/products/{slug}/"
lang     = "tr"
```

- [ ] Her öğe için bir sayfa; şablon öğeyi `item` olarak alır
- [ ] Slug, dil, URL çakışma denetimi, sitemap, arama, besleme mevcut kurallarla
- [ ] İsteğe bağlı sayfalamalı liste sayfası

### 16.4 Gelişmiş sorgular

- [ ] `pages(collection:, where:, sort:, limit:)`; şablonda eşdeğeri
- [ ] İlgili sayfalar: `related(page, by: "tags", limit: 3)` (ortak terim sayısına göre, eşitlikte tarih; deterministik)
- [ ] Seriler: frontmatter `series`; sıra, önceki/sonraki
- [ ] Hepsi ikinci geçiş kuralına uyar (Faz 3.4)

### 16.5 Dil başına menüler

- [ ] `site.toml` `[menus.<dil>]` (6.1'deki açık not: `en` sayfaları da `tr` menüsünü gösteriyor); dil menüsü yoksa varsayılana düşer. Mevcut menü yapılandırmasının `config.rs`'teki biçimini önce doğrula
- [ ] Gömülü ve `default` tema şablonları güncellenir

### 16.6 Belgeler ve testler

- [ ] `docs/content.md`, `docs/configuration.md`, `docs/reference/surface.md` güncel
- [ ] `cached_equals_clean.rs`'e yeni değişiklik türleri: veri dosyası değişir, şema değişir, veriden sayfa eklenir/silinir, menü değişir
- [ ] `tests/sites/blog`'a bir veri dosyası ve `from_data`; tekrarlanabilirlik testi geçer
- [ ] Showcase'te örnek (ör. "Ekip" sayfaları `data/team.toml`'dan)

## Çıkış kriteri

Veri dosyalarından sayfa üretiliyor; şemalar konumlu hata veriyor; dil başına menüler çalışıyor; artımlı derleme temiz derlemeyle aynı.

## Kapsam dışı

Uzak veri kaynakları (bunlar `pre_build` kancasıyla `data/`'ya yazılır, Faz 13), veritabanı, Markdown/MDX içerik.

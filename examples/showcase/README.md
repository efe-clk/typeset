# Typeset Rehberi (örnek site)

Typeset'in kendi rehberi; aynı zamanda Typeset'in bütün özelliklerini kullanan örnek site ve `default` temasının evi. Testler bu siteyi `--strict` ile derler: burada uyarı veren hiçbir şey kalamaz.

```sh
typeset dev --root examples/showcase     # taslaklar ve ileri tarihli haberler de görünür
typeset build --root examples/showcase   # dist/ klasörüne
```

## Ne nerede kullanılıyor

| Özellik | Nerede |
|---|---|
| Ağırlığa (`weight`) göre sıralı koleksiyon | `content/rehber/` |
| Tarihe göre sıralı, sayfalanan (`paginate = 3`), beslemeli koleksiyon | `content/haberler/` |
| Kendi metni olan liste sayfaları | `content/rehber/index.typ`, `content/haberler/index.typ` |
| Metin öğeleri, yazı biçimleri (renk, boyut, yazı tipi, dil), liste numara biçimi ve işareti, dipnot, içindekiler (`toc: true`), başlık numarası, iki yazar, `updated`, eski adres (`aliases`) | `content/rehber/yazmak.typ` |
| MathML, numaralı denklem, `alt` açıklaması, SVG'ye düşen denklem (`cancel`) | `content/rehber/matematik.typ` |
| Kod renklendirme | `content/rehber/kod.typ` |
| Tablo, şekil, görsel varyantları (AVIF), ızgara, sütunlar, sayfanın kendi paylaşım görseli (`image`) | `content/rehber/tablolar-ve-gorseller.typ` |
| Çizimler, `class`, `raw-html`, `as-svg`, sitenin kendi paketi | `content/rehber/cizimler.typ`, `vendor/packages/local/guide-kit/` |
| Kaynakça | `content/rehber/kaynakca.typ` |
| Site verisi (`site`, `page()`, `pages()`, `collection()`, `terms()`) | `content/rehber/site-verisi.typ`, `content/index.typ` |
| Veri dosyası ve şeması (`data/`), kayıt başına bir sayfa (`_from_data.toml`, `item()`), iki dilde | `data/team.toml`, `data/team.schema.toml`, `content/ekip/`, `content/en/team/` |
| Şemalı koleksiyon, veri dosyasına başvuran alan (`ref`) | `content/haberler/_collection.toml` |
| Sorgular (`pages(…)`, `group-by`), yıllara göre arşiv | `content/haber-arsivi.typ`, `content/ekip/_item.typ`, `content/rehber/veri.typ` |
| Kendini menüye ekleyen sayfa, alt menü (`menu`, `parent`) | `content/ekip/index.typ`, `content/haber-arsivi.typ` |
| Seri gezinmesi, ilgili sayfalar, önceki ve sonraki (temadan) | `content/rehber/kurulum.typ`, `content/haberler/` |
| `page-link` (sayfaya, üst klasöre, başlığa), etiketle aynı sayfaya bağlantı | `content/rehber/ilk-site.typ` |
| Sayfa olmayan ortak Typst dosyası (`_` ile başlayan) | `content/_ortak.typ` |
| Adresi dosya adından farklı sayfa (`slug`) | `content/haberler/ilk-surum.typ` → `/haberler/tfw-0-1-0/` |
| Başka adrese kanonik yazı, `noindex` | `content/haberler/baska-yerde.typ`, `content/arsiv.typ` |
| Taslak ve ileri tarihli haber | `content/haberler/taslak.typ`, `content/haberler/yol-haritasi.typ` |
| PDF'i olmayan sayfa (`pdf: false`) | `content/iletisim.typ` |
| İkinci dil: dil klasörü, dosya adıyla dil (`iletisim.en.typ`), `translation_key`, dile özel site adı ve menüler | `content/en/`, `content/iletisim.en.typ`, `site.toml` (`[lang.en]`) |
| Etiket, kategori ve kendi taksonomisi (`series`), terim beslemeleri ve sayfalaması | `site.toml` (`[taxonomies]`) |
| 404 sayfası (Türkçe kendi sayfası, İngilizce üretilen) | `content/404.typ` |
| Sayfanın kendi şablonu (`template`), temayı ezen alt bilgi | `templates/home.html`, `templates/partials/footer.html` |
| Temanın sözcüğünü değiştirmek, yeni sözcükler | `i18n/tr.toml`, `i18n/en.toml` |
| Sitenin kendi CSS'i | `assets/css/_site.css` |
| Temanın TypeScript betiği (kod kopyalama düğmeleri), ortak parça (`_dom.ts`), `tsconfig.json` | `themes/default/assets/js/`, `themes/default/templates/base.html`, `tsconfig.json` |
| Sayfanın kendi betiği ve Typst'ten betiğe veri (`script`, `data`), `integrity` | `content/rehber/betikler.typ`, `assets/js/grafik.ts`, `site.toml` (`[scripts]`) |
| Etkileşimli parçalar (`island`): ilk tıklamada ve ekrana girince yükleme, `channel` ile konuşan iki parça, Preact bileşeni (npm) | `content/rehber/etkilesimli-parcalar.typ`, `assets/islands/`, `package.json` |
| `[extra]` değeri, ikinci menü (`footer`) | `site.toml`, `templates/partials/footer.html` |
| TypeScript derleme kancası: derlenmiş sitenin sayfa ve kelime sayılarını `/stats.json` olarak yayınlar (`typeset/hooks`, ikinci `.ts` dosyası, kendi `tsconfig.json`'u) | `hooks/stats.ts`, `hooks/words.ts`, `hooks/tsconfig.json`, `site.toml` (`[hooks]`) |
| Profiller (`development`, `staging`) | `site.toml` (`[env.*]`) |
| Paylaşım görselleri, PDF sürümleri, arama, site haritası, `robots.txt` | `site.toml` (`[build]`), `themes/default/templates/og.typ`, `themes/default/templates/pdf.typ` |
| Olduğu gibi kopyalanan dosyalar | `static/` |

## Temalar

Site aynı içerikle üç temayla derlenir; `default` ve `docs` Typeset'in içine de konur (`typeset theme add docs`):

| Tema | Nasıl denenir |
|---|---|
| `themes/default/`: blog ve rehber | `typeset build` |
| `themes/docs/`: kenar menülü belge sitesi | `typeset build --env docs` |
| `themes/guide/`: `default`'u genişleten küçük bir tema (`extends`) | `typeset build --env guide` |

`themes/default/`:

- Şablonlar: `base.html`, `page.html` (tarihli sayfada tarih, yazarlar ve terimler), `collection.html`, `taxonomy.html`, `term.html`, `404.html`, `og.typ`, `pdf.typ` ve `partials/`.
- `<head>`'deki SEO etiketleri Typeset'in gömülü `typeset/head.html` parçasından, arama kutusu `typeset/search.html`'den gelir.
- CSS: `assets/css/main.css` parçaları içe aktarır. Bir site herhangi bir parçayı aynı yoldaki kendi dosyasıyla değiştirebilir; boş `_site.css` sitenin kendi kuralları içindir.
- Açık ve koyu renk şeması, bütün renk çiftleri WCAG AA (4,5:1) karşıtlığında; kod renkleri de buna göre ayarlandı.
- Arayüz sözcükleri Türkçe ve İngilizce (`i18n/`); başka bir dil için o dilin dosyası yazılır.

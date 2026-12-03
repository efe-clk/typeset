# tfw Vitrin

tfw'nin bütün özelliklerini bir arada gösteren genel örnek site ve `default` teması.

```sh
tfw dev --root examples/showcase     # taslaklar ve ileri tarihli yazılar da görünür
tfw build --root examples/showcase   # dist/ klasörüne
```

## Ne nerede gösteriliyor

| Özellik | Nerede |
|---|---|
| Typst metin öğeleri, dipnot, içindekiler (`toc: true`), takma ad (`aliases`) | `content/yazilar/metin-ogeleri.typ` |
| Tablo, şekil, görsel varyantları (AVIF), ızgara, sütunlar, paylaşım görseli | `content/yazilar/tablolar-ve-gorseller.typ` |
| Matematik | `content/yazilar/matematik.typ` |
| Kod renklendirme | `content/yazilar/kod.typ` |
| Kaynakça | `content/yazilar/kaynakca.typ` |
| Çizimler, `@tfw/web` işaretleri, sitenin kendi paketi | `content/yazilar/cizimler.typ`, `vendor/packages/` |
| Site verisi (`page()`, `pages()`, `collection()`, `terms()`, `page-link`) | `content/yazilar/site-verisi.typ`, `content/index.typ` |
| Başka adrese kanonik yazı, `noindex` | `content/yazilar/baska-yerde.typ`, `content/notlar/gizli.typ` |
| Taslak ve ileri tarihli yazı | `content/yazilar/taslak.typ`, `content/yazilar/gelecek.typ` |
| Ağırlığa göre sıralı koleksiyon | `content/notlar/` |
| İkinci dil, çeviri bağlantıları | `content/en/` (`translation_key`) |
| 404 sayfası | `content/404.typ` |
| Sayfalama, beslemeler, etiket, kategori, özel taksonomi (`series`) | `site.toml`, `content/yazilar/_collection.toml` |
| Temayı ezen şablon ve CSS | `templates/partials/footer.html`, `assets/css/_site.css` |
| Paylaşım görselleri ve PDF sürümleri (Typst şablonlarıyla) | `site.toml` (`og_images`, `pdf`), `themes/default/templates/og.typ`, `themes/default/templates/pdf.typ` |
| Olduğu gibi kopyalanan dosyalar | `static/` |

## Tema

`themes/default/` her site tarafından kullanılabilir:

- Şablonlar: `base.html`, `page.html` (tarihli sayfada tarih, yazarlar ve terimler), `collection.html`, `taxonomy.html`, `term.html`, `404.html` ve `partials/`.
- `<head>`'deki SEO etiketleri tfw'nin gömülü `tfw/head.html` parçasından gelir.
- CSS: `assets/css/main.css` parçaları içe aktarır. Bir site herhangi bir parçayı aynı yoldaki kendi dosyasıyla değiştirebilir; boş `_site.css` sitenin kendi kuralları içindir.
- Açık ve koyu renk şeması, bütün renk çiftleri WCAG AA (4,5:1) karşıtlığında; kod renkleri de buna göre ayarlandı.
- Arayüz metinleri Türkçe ve İngilizce (`partials/i18n.html`); diğer diller İngilizce görür.
- Varsayılan dil dışındaki dillerin menüsü `site.toml`'da `main_<dil>` adıyla verilir (ör. `main_en`).

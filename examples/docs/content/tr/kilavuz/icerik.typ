#metadata((
  title: "İçerik ve Veri",
  summary: "Sayfalar, frontmatter, koleksiyonlar, şemalar, veri dosyaları, sorgular, menüler ve matematik.",
  weight: 20,
  translation_key: "content",
))<frontmatter>

#import "@typeset/web:0.1.0": page-link
#import "@typeset/theme:0.1.0": note

= Sayfalar ve Frontmatter

`content/` altındaki her `.typ` dosyası temiz bir adrese dönüşür (`content/tr/kilavuz/icerik.typ` → `/tr/kilavuz/icerik/`). Sayfa bilgileri tek bir `<frontmatter>` bloğunda tutulur:

```typst
#metadata((
  title: "İlk Yazı",
  date: datetime(year: 2026, month: 12, day: 1),
  summary: "Listeler ve arama motorları için kısa özet.",
  tags: ("typst", "web"),
))<frontmatter>
```

= Koleksiyonlar ve Şemalar

Bir klasöre `_collection.toml` koymak sayfaları sıralar, sayfalar ve istenirse Atom, RSS, JSON beslemeleri üretir. `[schema]` bölümüyle frontmatter alanları satır numaralı hatalarla denetlenir:

```toml
title = "Yazılar"
sort_by = "date"
feed = true

[schema]
strict = true
title = { type = "string", required = true, max = 70 }
date = { type = "date", required = true }
seviye = { type = "enum", values = ["temel", "ileri"], default = "temel" }
```

= Veri Dosyaları ve Veriden Sayfa Üretimi

Yapılandırılmış verileri (`.toml`, `.json`, `.yaml`, `.csv`) `data/` klasörüne koyun; Typst (`data-file("ekip")`), şablon (`data.ekip`) ve TypeScript (`import ekip from "typeset/data/ekip"`) aynı dosyayı okur.

Her kayıt için kendiliğinden sayfa üretmek için bir içerik klasörüne `_from_data.toml` ile `_item.typ` eklemeniz yeterlidir.

= Sorgular ve Menüler

Typst ve şablonlarda `pages(...)` ve `group-by(...)` ile sayfaları süzüp sıralayabilirsiniz:

```typst
#import "@typeset/web:0.1.0": pages, page-link

#for yazi in pages(collection: "yazilar", sort: "-date", limit: 5) [
  - #page-link(yazi.path)[#yazi.title]
]
```

Sayfalar frontmatter'da `menu: "main"` veya `menu: (name: "main", weight: 10, parent: "/tr/kilavuz/")` yazarak kendilerini menüye ekleyebilir.

= Matematik ve Dizgi

Typeset, Typst denklemlerini varsayılan olarak erişilebilir MathML biçiminde üretir (gerektiğinde otomatik SVG yedeğiyle). Satır içi $E = m c^2$ metin çizgisine oturur, blok denklemler ortalanır:

$ integral_0^1 x^2 dif x = 1/3 $

#note[
  Denklem içermeyen sayfalar matematik fontunu hiç indirmez. İsterseniz #page-link("../basvuru/yapilandirma.typ")[Yapılandırma] altında `[build] math = "svg"` seçebilirsiniz.
]

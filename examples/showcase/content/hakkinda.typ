#import "@tfw/web:0.1.0": site, page-link

#metadata((
  title: "Hakkında",
  summary: "Bu örnek sitenin amacı ve nasıl derlendiği.",
  translation_key: "about",
))<frontmatter>

#set text(lang: "tr")

*#site.title*, tfw'nin her özelliğini bir arada gösteren genel bir örnek sitedir. Yazarı: #site.author.

= Derlemek

```sh
tfw build --root examples/showcase
tfw dev --root examples/showcase
```

`site.toml`'daki `[env.development]` profili taslakları ve ileri tarihli yazıları da gösterir.

= Neler nerede?

/ `content/`: Sayfalar. Klasörler adresleri belirler.
/ `themes/default/`: Varsayılan tema: şablonlar ve CSS.
/ `templates/`, `assets/`: Sitenin temayı ezen dosyaları.
/ `static/`: Olduğu gibi kopyalanan dosyalar.
/ `vendor/packages/`: Sitenin kendi Typst paketleri (`tfw vendor`).

Kullanılan site verisi örnekleri için #page-link("yazilar/site-verisi.typ")[site verisi] yazısına bakın.

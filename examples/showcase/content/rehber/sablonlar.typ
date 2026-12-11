#import "@typeset/web:0.1.0": page-link

#metadata((
  title: "Şablonlar ve tema",
  weight: 10,
  date: datetime(year: 2026, month: 11, day: 26),
  summary: "Jinja şablonları, arayüz sözcükleri, CSS, paylaşım görselleri ve PDF sürümleri.",
  tags: ("şablonlar", "tema"),
  categories: "görünüm",
  series: "İleri konular",
  toc: true,
))<frontmatter>

Typst sayfanın içeriğini üretir; şablonlar onu iskeletin içine koyar, CSS de görünüşü belirler.

= Şablonların sırası

Bir şablon önce sitenin `templates/` klasöründe, sonra temada, en son Typeset'in içinde aranır. Bu site temanın yalnızca alt bilgisini değiştirir (`templates/partials/footer.html`) ve ana sayfa için kendi şablonunu kullanır:

```jinja
{% extends "base.html" %}
{% block main %}
<section class="hero">
  <h1>{{ page.title }}</h1>
  <p class="lead">{{ page.summary }}</p>
</section>
{{ page.content }}
{% endblock %}
```

Ana sayfanın frontmatter'ı onu seçer: `template: "home.html"`.

= Arayüz sözcükleri

"Sonraki", "İçindekiler" gibi sözcükler `i18n/<dil>.toml` dosyalarındadır. Bu site temanın bir sözcüğünü değiştirir ve kendi şablonu için yenilerini ekler (`i18n/tr.toml`, `i18n/en.toml`).

= CSS

Temanın CSS'i `assets/css/main.css`'ten başlar ve parçaları içe aktarır. Site, aynı yoldaki dosyayla bir parçanın yerine geçer: bu sitenin `assets/css/_site.css` dosyası ana sayfanın kurallarını ekler. Dosya adlarına içerik özeti eklenir (`main.d784ff6b8f.css`).

= Paylaşım görselleri

`[build] og_images = true` ile kendi görseli olmayan her sayfanın paylaşım görseli temanın `templates/og.typ` şablonundan çizilir. Kendi görseli olan sayfa onu kullanır: #page-link("tablolar-ve-gorseller.typ")[Tablolar ve görseller].

= PDF sürümleri

`[build] pdf = true` ile her sayfanın Typst'in kendi dizgisiyle bir PDF'i olur; başlığın altındaki "PDF olarak" bağlantısı onu açar. Düzeni temanın `templates/pdf.typ` dosyası verir. Bir sayfa `pdf: false` ile çıkabilir: #page-link("../iletisim.typ")[İletişim].

#set text(font: "New Computer Modern")

Bu paragraftan sonrası PDF'te New Computer Modern fontuyla dizilir. Web sayfasında da bu font istenir; okuyucunun bilgisayarında yoksa tarayıcı kendi fontunu kullanır.

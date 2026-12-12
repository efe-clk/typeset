#metadata((
  title: "Typeset Belgeleri",
  summary: "Typst ile yazılmış sayfalardan hızlı, erişilebilir ve yayına hazır statik web siteleri.",
  translation_key: "home",
  toc: false,
))<frontmatter>

#import "@typeset/web:0.1.0": page-link
#import "@typeset/theme:0.1.0": tip

Typeset, Typst (`.typ`) belgelerini tek bir ikili dosyayla hızlı, anlamlı ve erişilebilir statik web sitelerine dönüştürür; karmaşık paketleyici kurulumu gerekmez.

```sh
typeset create sitem --lang tr --theme docs
cd sitem
typeset dev --open
typeset build
```

#tip(title: [Typeset ile üretildi])[
  Bu belge sitesinin kendisi, Typeset'in hazır `docs` teması, iki dilli (İngilizce/Türkçe) içerik, tarayıcı içi Pagefind arama ve ortak `data/` veri dosyalarıyla Typeset tarafından derlenir.
]

= Nereden Başlamalı

- #page-link("kilavuz/baslarken.typ")[Başlarken]: kurulum, ilk site, canlı önizleme ve üretim derlemesi.
- #page-link("kilavuz/icerik.typ")[İçerik ve Veri]: frontmatter, koleksiyonlar, şemalar, veri dosyaları, sorgular, menüler ve matematik.
- #page-link("kilavuz/sablonlar-ve-temalar.typ")[Şablonlar ve Temalar]: MiniJinja şablonları, hazır `default` ve `docs` temaları, tema kalıtımı.
- #page-link("kilavuz/betikler-ve-parcalar.typ")[Betikler ve Parçalar]: gömülü TypeScript, tür güvenli sayfa verisi ve etkileşimli parçalar.
- #page-link("kilavuz/yayin.typ")[Yayına Almak]: Docker + Caddy, Coolify ve çevrimdışı derleme.

= Başvuru

- #page-link("basvuru/yapilandirma.typ")[Yapılandırma (`site.toml`)]: bütün ayar bölümleri, profiller, ortam değişkenleri ve derleme kancaları.
- #page-link("basvuru/komutlar.typ")[Komutlar]: CLI alt komutları, seçenekler ve çıkış kodları.
- #page-link("basvuru/uyumluluk.typ")[Uyumluluk Politikası]: dondurulmuş 1.0 açık yüzeyi ve SemVer güvencesi.

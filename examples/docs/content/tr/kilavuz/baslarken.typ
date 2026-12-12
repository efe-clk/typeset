#metadata((
  title: "Başlarken",
  summary: "Typeset kurulumu, ilk sitenin açılması, canlı geliştirme ve üretim derlemesi.",
  weight: 10,
  translation_key: "getting-started",
))<frontmatter>

#import "@typeset/web:0.1.0": page-link
#import "@typeset/theme:0.1.0": note, tip

= Kurulum

Linux (`x86_64` veya `ARM64`) için en son sürümü kurun:

```sh
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/efe-clk/typeset/releases/latest/download/typeset-cli-installer.sh | sh
```

Yeni bir terminalde kurulumu doğrulayın:

```sh
typeset --version
```

= İlk Sitenizi Oluşturun

Hazır `docs` ya da `default` temasıyla yeni bir site açın:

```sh
typeset create sitem --lang tr --theme docs
cd sitem
```

Oluşan klasörde şunlar bulunur:

- `site.toml`: site ayarları, menüler, taksonomiler ve tema seçenekleri.
- `content/`: Typst sayfaları (`.typ`), koleksiyonlar (`_collection.toml`) ve veriden üretilen sayfalar (`_from_data.toml`).
- `themes/docs/` ve `typeset.lock`: kurulu tema ve doğrulanmış kilit dosyası.
- `assets/`, `templates/`, `data/`, `i18n/` ve `static/`: isteğe bağlı özelleştirmeler ve varlıklar.

= Canlı Geliştirme

Yerel geliştirme sunucusunu başlatın:

```sh
typeset dev --open
```

Bir `.typ` dosyasını kaydettiğinizde site artımlı derlenir ve tarayıcı kendiliğinden yenilenir. CSS değişikliklerinde sayfa yenilenmeden stil güncellenir.

#tip(title: [Geliştirmede taslaklar])[
  `typeset dev`, `development` profilini seçer; böylece `draft: true` ya da ileri tarihli sayfalar yerelde görünür ama `typeset build` çıktısına girmez.
]

= Üretim Derlemesi

Küçültülmüş, yayına hazır statik siteyi `dist/` klasörüne derleyin:

```sh
typeset build --strict
```

#note[
  `--strict` seçeneği eksik görsel `alt` metni veya atlanan başlık düzeyi gibi uyarıları derleme hatasına çevirir; CI süreçleri için idealdir.
]

Sayfalar, şemalar ve sorgular için #page-link("icerik.typ")[İçerik ve Veri] sayfasına geçin.

#metadata((
  title: "Yapılandırma",
  summary: "site.toml bölümleri, profiller, ortam değişkenleri ve derleme kancaları.",
  weight: 10,
  translation_key: "configuration",
))<frontmatter>

#import "@typeset/theme:0.1.0": note

= Temel `site.toml`

Her site kök klasörde denetlenen bir `site.toml` dosyasıyla başlar. Bilinmeyen veya yanlış yazılmış anahtarlar derlemeyi satır numarasıyla durdurur.

```toml
schema_version = 1
title = "Sitem"
base_url = "https://example.com"
default_lang = "tr"
languages = ["tr", "en"]

[theme]
name = "docs"

[theme.options]
accent = "#0f6b63"
toc = true

[build]
minify = true
search = true
math = "mathml"
```

= Profiller ve Ortam Değişkenleri

Ortama özel değişiklikleri `[env.<ad>]` altında tanımlayın (`typeset build` için `production`, `typeset dev` için `development` ya da `--env staging` ile özel profiller):

```toml
[env.staging]
base_url = "https://staging.example.com"
build = { drafts = true }
```

Her ayar `TYPESET_` öneki ve iç içe tablolar için `__` kullanılarak ortam değişkeniyle de verilebilir:

```sh
TYPESET_BASE_URL=https://preview.example.com \
TYPESET_BUILD__MINIFY=false \
typeset build
```

Öncelik sırası: CLI seçenekleri > ortam değişkenleri > etkin profil > `site.toml` > varsayılanlar.

= Derleme Kancaları (`[hooks]`)

Derlemeden önce (`pre_build`) veya sonra (`post_build`) dış kabuk betikleri, ikili araçlar ya da TypeScript dosyaları çalıştırın:

```toml
[hooks]
pre_build = ["scripts/fetch-data.sh"]
post_build = ["hooks/stats.ts"]
timeout = 60
```

#note[
  Kancalar yalıtılmış alt süreçlerde çalışır, yalnızca `TYPESET_*` değişkenleri ve `TYPESET_OUT` üzerinden iletişim kurar ve istendiğinde `--no-hooks` ile atlanabilir.
]

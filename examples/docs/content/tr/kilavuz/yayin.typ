#metadata((
  title: "Yayına Almak",
  summary: "dist/ çıktısını herhangi bir statik sunucuda, Docker + Caddy ile, Coolify'da ya da çevrimdışı CI'da yayımlamak.",
  weight: 50,
  translation_key: "deployment",
))<frontmatter>

#import "@typeset/theme:0.1.0": warning

= Statik Çıktı

`typeset build` tamamen statik bir siteyi `dist/` klasörüne yazar. `dist/` çıktısını Cloudflare Pages, Netlify, GitHub Pages, S3, Nginx veya Caddy ile yayımlayabilirsiniz.

Site bir alt yolda yayımlanacaksa `base_url` değerini buna göre yazın:

```toml
base_url = "https://example.com/docs/"
```

= Docker ve Caddy

Resmî `ghcr.io/efe-clk/typeset:1` imajı Typeset, TypeScript ve Node.js hazır yüklü gelir. Çok aşamalı `Dockerfile` siteyi derler ve Caddy ile sunar: `/assets/` için uzun ömürlü önbellek, `_redirects.caddy` üzerinden 301 yönlendirmeleri ve katı güvenlik başlıkları (`Content-Security-Policy`).

```sh
docker build --build-arg SITE=examples/docs -t typeset-docs .
docker run -p 8080:80 typeset-docs
```

= Çevrimdışı ve Tekrarlanabilir Derlemeler

Harici Typst paketlerini depoya saklayarak CI ve Docker derlemelerini tamamen ağsız çalıştırın:

```sh
typeset vendor
typeset build --offline --strict
```

#warning(title: [Katı CSP])[
  Hazır Caddyfile satır içi `<script>` etiketlerini engeller. Betikleri her zaman `assets/` altında tutup `script()` veya `island()` ile bağlayın, verileri `data()` ile aktarın.
]

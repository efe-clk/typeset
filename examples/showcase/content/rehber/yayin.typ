#metadata((
  title: "Yayına almak",
  weight: 12,
  date: datetime(year: 2026, month: 12, day: 4),
  summary: "Docker ve Caddy ile yayın, profiller ve ağsız derleme.",
  tags: ("yayın", "komutlar"),
  categories: "yayın",
  series: "İleri konular",
))<frontmatter>

= Derlemek

```sh
tfw build                    # production profili, dist/ klasörüne
tfw build --env staging      # [env.staging] profili
tfw check --external         # dış bağlantıları da dener
```

Ayarlar ortam değişkeniyle de verilir: `TFW_BASE_URL=https://deneme.ornek.com tfw build`.

= Docker

Sitenin kendi deposuna bir `Dockerfile`; hazır `tfw` imajı derler, Caddy sunar:

```dockerfile
# syntax=docker/dockerfile:1
FROM ghcr.io/efe-clk/tfw:0.1 AS tfw

FROM tfw AS site
# Sitenin yayın adresi site.toml'dakinden farklıysa (ör. Coolify derleme değişkeni).
ARG TFW_BASE_URL
COPY . /site
RUN tfw build --root /site --out /dist --env production \
    && if [ -f /dist/_redirects.caddy ]; then \
         mv /dist/_redirects.caddy /redirects.caddy; \
       else \
         : > /redirects.caddy; \
       fi

FROM caddy:2.10-alpine
COPY --from=tfw /usr/share/tfw/Caddyfile /etc/caddy/Caddyfile
COPY --from=site /redirects.caddy /etc/caddy/redirects.caddy
COPY --from=site /dist /srv
EXPOSE 80
HEALTHCHECK --interval=30s --timeout=3s \
    CMD wget -q --spider http://127.0.0.1/ || exit 1
```

Caddy 404 sayfalarını, eski adreslerden kalıcı yönlendirmeleri (`aliases`) ve önbellek başlıklarını kendisi yönetir.

= Ağsız derleme

`tfw vendor`, sitenin kullandığı Typst paketlerini `vendor/packages/` altına kopyalar; böylece `tfw build --offline` Docker'da ve CI'da da çalışır. Bu sitenin kendi paketi de orada durur.

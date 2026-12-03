# Yayına almak

`tfw build` sitenin bütününü `dist/` klasörüne yazar. Bu klasör herhangi bir statik dosya sunucusuyla yayınlanabilir. Önerilen yol Docker ve Caddy'dir: depodaki hazır `Dockerfile` ve [`deploy/Caddyfile`](../deploy/Caddyfile) siteyi tek bir imajda derler ve sunar; Coolify bunu doğrudan kullanır.

## Yayından önce

- `site.toml`'daki `base_url` sitenin gerçek adresi olmalı (`https://ornek.com`). Beslemeler, site haritası, paylaşım kartları ve kanonik adresler bununla yazılır.
- `tfw check --strict` uyarıları da hata sayar. Kırık bağlantı, eksik `alt` ya da atlanan başlık düzeyi kalmadığından emin olmak için çalıştırın.
- Taslaklar ve ileri tarihli yazılar yayında görünmez. İleri tarihli bir yazı, tarihi geldikten sonraki ilk derlemede yayına girer.

## `dist/` klasöründe ne var?

| Dosya | Ne |
|---|---|
| `index.html`, `yazilar/ilk-yazi/index.html`… | Sayfalar |
| `assets/…` | İşlenmiş CSS ve tasarım dosyaları (adlarında içerik özeti) |
| `yazilar/atom.xml`, `rss.xml`, `feed.json` | Beslemeler |
| `sitemap.xml`, `robots.txt` | Arama motorları için |
| `404.html` | Bulunamayan adreslerde gösterilecek sayfa |
| `pagefind/…` | Site içi aramanın indeksi ve arayüzü |
| `_redirects.caddy` | Eski adreslerin (`aliases`) yönlendirmeleri; Caddy içindir, yayınlanmamalıdır |

Derleme önce geçici bir klasöre yazar, sonra `dist/`'in yerine koyar: yarım kalan ya da hatalı bir derleme yayındaki siteyi bozmaz.

## Docker ve Caddy

Depodaki `Dockerfile` üç aşamalıdır:

1. `tfw` kaynaktan derlenir (ilk seferde birkaç dakika; sonra önbellekten).
2. Site `tfw build --env production` ile derlenir.
3. Yalnızca `dist/` ve `deploy/Caddyfile` küçük bir Caddy imajına (≈ 90 MB) kopyalanır.

Bu depodaki örnek siteyi denemek için:

```sh
docker build -t tfw-vitrin .
docker run --rm -p 8080:80 tfw-vitrin
# http://localhost:8080
```

Depodaki başka bir site: `docker build --build-arg SITE=yol/site -t sitem .`. Bellek yetmezse `--build-arg JOBS=2`.

### Caddy ne yapar?

[`deploy/Caddyfile`](../deploy/Caddyfile):

- 80 numaralı portta düz HTTP dinler; HTTPS'i önündeki vekil sunucu (Coolify'ın Traefik'i) yapar.
- Yanıtları zstd ya da gzip ile sıkıştırır.
- **Önbellek başlıkları:**
  - adında içerik özeti olan dosyalar (`main.d784ff6b8f.css`) bir yıl saklanır;
  - sayfalar, beslemeler ve metin dosyaları her ziyarette denetlenir (yeni yazı hemen görünür);
  - görseller bir gün saklanır.
- **Güvenlik başlıkları:**
  - `Content-Security-Policy`: yalnızca sitenin kendi dosyaları yüklenir; satır içi betik çalışmaz. Matematik SVG'leri için yalnızca `style` özniteliklerine izin verilir. Tek istisna Cloudflare Web Analytics'tir: alan adında açıksa Cloudflare sayfalara onun betiğini ekler.
  - `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy` ve `Strict-Transport-Security`.
- **Arama:** Arama WebAssembly ile çalıştığı için CSP'de `'wasm-unsafe-eval'` vardır. Arama indeksinin parçaları (`/pagefind/…pf_fragment`) adlarında içerik özeti taşıdığı için bir yıl saklanır; Pagefind'ın kendi dosyaları her ziyarette denetlenir.
- **Yönlendirmeler:** `_redirects.caddy`'deki eski adresleri gerçek 301 yönlendirmesiyle yeni adrese gönderir. Dockerfile bu dosyayı yayın klasöründen çıkarır.
- **404:** Bulunamayan adreste `404.html`'i 404 koduyla gösterir. Adres bir dil klasöründeyse (`/en/...`) önce `/en/404.html`'e bakar.

Sitenize `raw-html` ile başka sitelerden içerik (ör. YouTube videosu) gömüyorsanız `Content-Security-Policy`'ye o adresi eklemeniz gerekir; yoksa tarayıcı yüklemez. Örnek: `frame-src https://www.youtube-nocookie.com;`.

### Ayrı depodaki bir site

Gerçek siteler kendi depolarında durur. `tfw` için hazır bir Docker imajı Faz 6'da gelecek. O zamana kadar `tfw` deposunu sitenin içine git alt modülü olarak ekleyin:

```sh
git submodule add <tfw deposunun adresi> tfw
```

Sitenin kökündeki `Dockerfile`:

```dockerfile
# syntax=docker/dockerfile:1
FROM rust:1.99.1-slim-trixie AS tfw
ARG JOBS=4
WORKDIR /src
COPY tfw/ .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    find crates -name '*.rs' -exec touch {} + \
    && cargo build --release --locked -j "$JOBS" -p tfw-cli \
    && cp target/release/tfw /usr/local/bin/tfw

FROM tfw AS site
WORKDIR /site
COPY . .
RUN tfw build --out /dist --env production \
    && if [ -f /dist/_redirects.caddy ]; then \
         mv /dist/_redirects.caddy /redirects.caddy; \
       else \
         : > /redirects.caddy; \
       fi

FROM caddy:2.10-alpine
COPY tfw/deploy/Caddyfile /etc/caddy/Caddyfile
COPY --from=site /redirects.caddy /etc/caddy/redirects.caddy
COPY --from=site /dist /srv
EXPOSE 80
HEALTHCHECK --interval=30s --timeout=3s \
    CMD wget -q --spider http://127.0.0.1/ || exit 1
```

- `rust:1.99.1` sürümü `tfw/rust-toolchain.toml`'daki sürümle aynı olmalıdır.
- Sitenin `.dockerignore` dosyası: `.git`, `dist`, `.tfw`, `tfw/target`.
- `tfw`'yi güncellemek: `git submodule update --remote tfw`, sonra commit.
- Caddy ayarını değiştirmek isterseniz (ör. CSP'ye bir adres eklemek) `tfw/deploy/Caddyfile`'ı sitenize kopyalayıp Dockerfile'da onu gösterin.

## Coolify

1. Coolify'da yeni bir kaynak açın: siteyi içeren Git deposu (private depo için GitHub App ya da deploy key).
2. **Build Pack:** `Dockerfile` (depo kökündeki).
3. **Port:** `80`.
4. Alan adını girin. HTTPS sertifikasını Coolify alır.
5. Ayrı depodaki site `tfw`'yi alt modül olarak kullanıyorsa, Coolify'ın alt modülleri de çekmesi ve `tfw` deposuna erişebilmesi gerekir (aynı GitHub App'e o depoya da izin verin).

Örnek sitenin kendisi böyle yayında: <https://sitedeneme.romlab.dev>.

Dikkat edilecekler:

- **Cloudflare Tunnel arkasında** (HTTPS'i Cloudflare yapıyorsa) Coolify'daki alan adını `http://` ile yazın (`http://sitedeneme.romlab.dev`). `https://` yazılırsa Coolify'ın Traefik'i HTTPS'e yönlendirir; tünel de isteği yine HTTP ile getirdiği için yönlendirme döngüye girer.
- **Örnek sitenin adresi:** Örnek sitenin `site.toml`'unda `base_url` genel bir adrestir. Coolify'da derleme değişkeni (build variable) olarak `TFW_BASE_URL=https://sitedeneme.romlab.dev` verin; Dockerfile bunu `tfw build`'e geçirir. Kendi `base_url`'i doğru olan sitelerde gerekmez.
- **SHA-256 depolar:** Coolify 4.7 commit kimliğini yalnızca 40 haneli (SHA-1) biçimde tanır. Depo SHA-256 ise her yayını "değişiklik yok" sayıp eski imajı yeniden başlatır. Böyle bir depoda Coolify'da **Force deploy** (önbelleksiz yeniden derleme) kullanın. Rust önbelleği korunduğu için yine de birkaç dakikada biter.

Webhook kurulduysa Coolify her push'ta imajı yeniden derler. Derleme başarısız olursa eski imaj çalışmaya devam eder; yayındaki site bozulmaz. İmajdaki sağlık denetimi (`HEALTHCHECK`), Coolify'a sitenin ayakta olup olmadığını bildirir.

## Ağsız derleme: `tfw vendor`

Sayfalarınız Typst Universe paketleri kullanıyorsa derleme onları indirir. Derlemenin ağa ve Typst Universe'e bağlı kalmaması için paketleri siteyle birlikte saklayın:

```sh
tfw vendor
git add vendor/packages
```

- Bütün sayfalar (taslaklar dahil) derlenir. Kullanılan her paket, iç içe kullanılanlar da, `vendor/packages/` klasörüne kopyalanır.
- `tfw` paketleri önce bu klasörde arar; böylece `tfw build --offline` ağsız çalışır.
- Zaten orada olan paketlere dokunulmaz. Hiçbir sayfanın kullanmadığı paketler raporlanır; gerekmiyorsa elle silebilirsiniz.
- Paket sürümünü yükselttiğinizde `tfw vendor`'ı yeniden çalıştırın.

## Tekrarlanabilir derleme

Aynı kaynak her zaman bayt bayt aynı siteyi üretir. Derleme zamanı yerine sabit bir an kullanmak için `SOURCE_DATE_EPOCH` ortam değişkenini verin (Unix zamanı, saniye). Taslak ve ileri tarih kararları ile beslemelerin tarihleri bu anı kullanır.

Sistemdeki fontları kullanmak (`--system-fonts`) çıktıyı makineye bağımlı yapar. Bunun yerine fontları sitenin `fonts/` klasörüne koyun.

# Yayına almak

`typeset build` sitenin bütününü `dist/` klasörüne yazar. Bu klasör herhangi bir statik dosya sunucusuyla yayınlanabilir. Önerilen yol Docker ve Caddy'dir: depodaki hazır `Dockerfile` ve [`deploy/Caddyfile`](../deploy/Caddyfile) siteyi tek bir imajda derler ve sunar; Coolify bunu doğrudan kullanır.

## Yayından önce

- `site.toml`'daki `base_url` sitenin gerçek adresi olmalı (`https://ornek.com`). Beslemeler, site haritası, paylaşım kartları ve kanonik adresler bununla yazılır.
- `typeset check --strict` uyarıları da hata sayar. Kırık bağlantı, eksik `alt` ya da atlanan başlık düzeyi kalmadığından emin olmak için çalıştırın.
- `typeset build` ardından `typeset preview`: `dist/`'i Caddy'nin sunduğu gibi (yönlendirmeler, dile göre 404) yerelde gösterir.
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

1. `typeset` kaynaktan derlenir (ilk seferde birkaç dakika; sonra önbellekten).
2. Site `typeset build --env production` ile derlenir.
3. Yalnızca `dist/` ve `deploy/Caddyfile` küçük bir Caddy imajına (≈ 90 MB) kopyalanır.

Bu depodaki örnek siteyi denemek için:

```sh
docker build -t typeset-vitrin .
docker run --rm -p 8080:80 typeset-vitrin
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
  - `Content-Security-Policy`: yalnızca sitenin kendi dosyaları yüklenir; satır içi betik çalışmaz. Typeset'in derlediği TypeScript betikleri, worker'ları ve WebAssembly'leri bununla çalışır. Matematik SVG'leri için yalnızca `style` özniteliklerine izin verilir. Tek istisna Cloudflare Web Analytics'tir: alan adında açıksa Cloudflare sayfalara onun betiğini ekler.
  - `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy` ve `Strict-Transport-Security`.
- **Arama:** Arama WebAssembly ile çalıştığı için CSP'de `'wasm-unsafe-eval'` vardır. Arama indeksinin parçaları (`/pagefind/…pf_fragment`) adlarında içerik özeti taşıdığı için bir yıl saklanır; Pagefind'ın kendi dosyaları her ziyarette denetlenir.
- **Yönlendirmeler:** `_redirects.caddy`'deki eski adresleri gerçek 301 yönlendirmesiyle yeni adrese gönderir. Dockerfile bu dosyayı yayın klasöründen çıkarır.
- **404:** Bulunamayan adreste `404.html`'i 404 koduyla gösterir. Adres bir dil klasöründeyse (`/en/...`) önce `/en/404.html`'e bakar.

Sitenize `raw-html` ile başka sitelerden içerik (ör. YouTube videosu) gömüyorsanız `Content-Security-Policy`'ye o adresi eklemeniz gerekir; yoksa tarayıcı yüklemez. Örnek: `frame-src https://www.youtube-nocookie.com;`.

### Ayrı depodaki bir site

Gerçek siteler kendi depolarında durur. Onlar `typeset`'i derlemez, hazır imajı kullanır: `ghcr.io/efe-clk/typeset` (x86_64 ve ARM64, herkese açık). İmajda `typeset` programı, sitelerin Caddy ayarı (`/usr/share/typeset/Caddyfile`) ve TypeScript/JavaScript kancaları için Node.js vardır.

Sitenin kökündeki `Dockerfile`:

```dockerfile
# syntax=docker/dockerfile:1
FROM ghcr.io/efe-clk/typeset:1 AS typeset

FROM typeset AS site
# Sitenin yayın adresi site.toml'dakinden farklıysa (ör. Coolify derleme değişkeni).
ARG TYPESET_BASE_URL
COPY . /site
RUN typeset build --root /site --out /dist --env production \
    && if [ -f /dist/_redirects.caddy ]; then \
         mv /dist/_redirects.caddy /redirects.caddy; \
       else \
         : > /redirects.caddy; \
       fi

FROM caddy:2.10-alpine
COPY --from=typeset /usr/share/typeset/Caddyfile /etc/caddy/Caddyfile
COPY --from=site /redirects.caddy /etc/caddy/redirects.caddy
COPY --from=site /dist /srv
EXPOSE 80
HEALTHCHECK --interval=30s --timeout=3s \
    CMD wget -q --spider http://127.0.0.1/ || exit 1
```

- **Sürüm:** `typeset:1`, 1.x serisinin en son uyumlu sürümünü kullanır; 1.0 uyumluluk politikasına göre kırıcı değişiklik içermez ([docs/compatibility.md](compatibility.md)). Yalnızca yama güncellemeleri için `typeset:1.0`, tam bir sürüme sabitlemek için `typeset:1.0.0` yazın; yeni bir ana sürüme (`2`) geçerken önce [CHANGELOG](../CHANGELOG.md)'daki geçiş notlarını okuyun. `typeset:latest` her zaman son sürümdür. 0.4 ve öncesi `ghcr.io/efe-clk/tfw` adıyla yayınlandı.
- **Derleme süresi:** `typeset` derlenmediği için site birkaç saniyede derlenir; ilk seferde yalnızca imaj indirilir.
- Sitenin `.dockerignore` dosyası: `.git`, `dist`, `.typeset`, `node_modules`.
- **Caddy ayarını değiştirmek** (ör. CSP'ye bir adres eklemek): [`deploy/Caddyfile`](../deploy/Caddyfile)'ı sitenize kopyalayın ve Dockerfile'da `COPY --from=typeset ...` yerine `COPY Caddyfile /etc/caddy/Caddyfile` yazın.
- **npm paketleri:** `package.json` ve `package-lock.json`'ı depoya ekleyin, `node_modules/`'ı eklemeyin (`.gitignore`, `.dockerignore`). `typeset build` paketleri kilit dosyasından kendisi kurar; bunun için Node.js gerekmez. TypeScript derleyicisi de imajda hazırdır.
- **Typst paketleri:** derleme sırasında Typst Universe'ten indirilir. Ağsız derlemek için önce `typeset vendor` çalıştırıp `vendor/packages/`'ı depoya ekleyin, sonra `typeset build`'e `--offline` verin.
- `typeset`'in henüz yayınlanmamış bir halini denemek gerekirse, bu depodaki `Dockerfile` gibi `typeset`'i kaynaktan derleyen bir aşama kullanılabilir.

## Coolify

1. Coolify'da yeni bir kaynak açın: siteyi içeren Git deposu (private depo için GitHub App ya da deploy key).
2. **Build Pack:** `Dockerfile` (depo kökündeki).
3. **Port:** `80`.
4. Alan adını girin. HTTPS sertifikasını Coolify alır.
5. Ayrı depodaki site hazır `typeset` imajını kullanır; imaj herkese açık olduğu için Coolify'da ek ayar gerekmez.

Örnek sitenin kendisi böyle yayında: <https://sitedeneme.romlab.dev>.

Dikkat edilecekler:

- **Cloudflare Tunnel arkasında** (HTTPS'i Cloudflare yapıyorsa) Coolify'daki alan adını `http://` ile yazın (`http://sitedeneme.romlab.dev`). `https://` yazılırsa Coolify'ın Traefik'i HTTPS'e yönlendirir; tünel de isteği yine HTTP ile getirdiği için yönlendirme döngüye girer.
- **Örnek sitenin adresi:** Örnek sitenin `site.toml`'unda `base_url` genel bir adrestir. Coolify'da derleme değişkeni (build variable) olarak `TYPESET_BASE_URL=https://sitedeneme.romlab.dev` verin; Dockerfile bunu `typeset build`'e geçirir. Kendi `base_url`'i doğru olan sitelerde gerekmez.
- **Depo biçimi:** Coolify 4.7 commit kimliğini yalnızca 40 haneli (SHA-1) biçimde tanır. Depoyu SHA-256 ile açmayın (`git init --object-format=sha256`); öyle bir depoda Coolify her yayını "değişiklik yok" sayıp eski imajı yeniden başlatır ve yalnızca **Force deploy** işe yarar.

Webhook kurulduysa Coolify her push'ta imajı yeniden derler. Derleme başarısız olursa eski imaj çalışmaya devam eder; yayındaki site bozulmaz. İmajdaki sağlık denetimi (`HEALTHCHECK`), Coolify'a sitenin ayakta olup olmadığını bildirir.

## Ağsız derleme: `typeset vendor`

Sayfalarınız Typst Universe paketleri kullanıyorsa derleme onları indirir. Derlemenin ağa ve Typst Universe'e bağlı kalmaması için paketleri siteyle birlikte saklayın:

```sh
typeset vendor
git add vendor/packages
```

- Bütün sayfalar (taslaklar dahil) derlenir. Kullanılan her paket, iç içe kullanılanlar da, `vendor/packages/` klasörüne kopyalanır.
- `typeset` paketleri önce bu klasörde arar; böylece `typeset build --offline` ağsız çalışır.
- Zaten orada olan paketlere dokunulmaz. Hiçbir sayfanın kullanmadığı paketler raporlanır; gerekmiyorsa elle silebilirsiniz.
- Paket sürümünü yükselttiğinizde `typeset vendor`'ı yeniden çalıştırın.

## Tekrarlanabilir derleme

Aynı kaynak her zaman bayt bayt aynı siteyi üretir. Derleme zamanı yerine sabit bir an kullanmak için `SOURCE_DATE_EPOCH` ortam değişkenini verin (Unix zamanı, saniye). Taslak ve ileri tarih kararları ile beslemelerin tarihleri bu anı kullanır.

Sistemdeki fontları kullanmak (`--system-fonts`) çıktıyı makineye bağımlı yapar. Bunun yerine fontları sitenin `fonts/` klasörüne koyun.

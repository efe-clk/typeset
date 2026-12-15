# Yol Planı

Mimari ve kararlar: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Faz numaraları oradaki §16 ile aynıdır.

Her adım bitince: `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` temiz geçer ve küçük bir commit atılır.

## Faz 0 — Araştırma ve mimari ✅

- [x] Typst 0.15.1 kaynak kodunun incelenmesi
- [x] Prototiple doğrulama (realize, introspection, frontmatter, SVG)
- [x] Mimari belge (blueprint)
- [x] Açık soruların yanıtlanması (S-1, S-2, S-3, S-5)
- [x] S-4: bu depoda gerçek site üretilmez; genel örnek site yapılır
- [x] Blueprint onayı

## Faz 1 — Çekirdek dilim

- [x] 1.1 Workspace: `tfw-html`, `tfw-typst`, `tfw-site`, `tfw-assets`, `tfw-server`, `tfw-cli`; Typst crate'leri `=0.15.1`
- [x] 1.2 `tfw-html`: DOM IR, güvenli serileştirici, kaçışlama testleri (`proptest`)
- [x] 1.3 `TfwWorld`: proje köküyle sınırlı dosya erişimi (symlink kaçışı dahil), fontlar, sabitlenebilir tarih, Typst Universe paketleri (`vendor/` → yerel → önbellek → indirme)
- [x] 1.4 Derleme motoru: kendi `Routines` + `Output` + derleme döngüsü + introspector + satır içi işaretleme kuralları
- [x] 1.5 Temel elemanlar: başlık, paragraf, metin, vurgu, satır sonu, akıllı tırnak, liste/numaralı liste/tanım listesi, bağlantı (URL), kod
- [x] 1.6 Tanılama: dosya/satır/kaynak kesitli, renkli hata mesajları (`NO_COLOR` destekli)
- [x] 1.7 `tfw render <dosya.typ>` tek dosyayı HTML'e çevirir (kalıcı yardımcı komut; `tfw build` site motoruyla Faz 3'te gelir)
- [x] 1.8a Snapshot altyapısı (`insta`) + HTML doğrulayıcı (tarayıcı ayrıştırıcısıyla gidiş-dönüş testi)
- [x] 1.8b Prototipteki 5 doğrulamanın testleri (semantik, show kuralları, sayaç, SVG, frontmatter)

## Faz 2 — Tam eleman kapsamı

- [x] 2.1 Tablo (birleşik hücre, başlık/alt satır), figür, görsel (varlık olarak, gerçek boyutlu), alıntı (`<q>`, `<blockquote>`, kaynaklı `<figure>`), düzen sarmalayıcıları
- [x] 2.2 Dipnot (çift yönlü bağlantı, sayfa sonu bölümü), içindekiler, çapraz referans, iç bağlantılar, etiket → `id`, başlıklara otomatik `id`
- [x] 2.3 Kaynakça (`cite`, `bibliography`): CSL stilleri, gruplanan atıflar, atıf ↔ kaynak çift yönlü bağlantı
- [x] 2.4 Metin süslemeleri: altı çizili, üstü çizili, üst/alt simge, vurgulama, smallcaps
- [x] 2.5 SVG yedeği: matematik (numara HTML olarak) ve desteklenmeyen elemanlar, erişilebilirlik etiketleriyle; `divider` → `<hr>`, `title` → `<h1>`
- [x] 2.6 Kod renklendirme (syntect + Typst highlighter, kullanıcı sözdizimleri), hazır açık/koyu tema CSS'i: `tfw highlight-css`
- [x] 2.7 Frontmatter okuma ve doğrulama (tanınan alanların tür denetimi, serbest alanlar → JSON, `datetime` → ISO 8601)
- [x] 2.8 `@tfw/web` işaretleri: `class`, `raw-html`, `as-svg` (gömülü paket, `@tfw` ad alanı ayrılmış)
- [x] 2.9 Faz 2 kapanışı: tam genişlik `line` → `<hr>`, `grid` → `<div class="grid">`, `columns` → `<div class="columns">` (HTML; karar: metin aranabilir kalsın), `metadata`/`counter`/`state` açıkça atlanır, SVG yedeğinde yüzdeli boyutlar sayfa yazı alanına göre, §10.5 tablosu kodla uyumlu

## Faz 3 — Site motoru

- [x] 3.1 `site.toml` şeması, ortam profilleri, yapılandırma önceliği (kaynağı gösteren hatalar, bilinmeyen anahtar = hata)
- [x] 3.2 İçerik keşfi ve URL yönlendirme (güzel URL, slug, dil klasörü/eki, çakışma denetimi); frontmatter `slug`'ının uygulanması derleme sonrası 3.3'te
- [x] 3.3 Paralel derleme (`rayon`, `--jobs`), `slug` uygulanması, son URL'lerle çakışma denetimi, site indeksi, bütün hataların birlikte raporlanması, `tfw check` komutu
- [x] 3.4 `@tfw/web` veri API'si: `site`, `page()`, `pages()`, `page-link` (kırık bağlantı = hata); ikinci geçiş (yalnızca indeksi okuyan sayfalar yeniden derlenir); `collection()` → 3.6
- [x] 3.5 Şablonlar (minijinja 3), tema klasörü, site dosyalarının temayı ezmesi, gömülü varsayılan şablonlar, `url()` ve `date`; `tfw check` şablonları da denetler
- [x] 3.6 Koleksiyonlar (dil bazında, iç içe), sıralama, sayfalama, üretilen liste sayfaları, gömülü `collection.html`; `@tfw/web` `collection(ad)`
- [x] 3.7 Taksonomiler (etiket, kategori, özel), dil bazında terim listeleri ve terim sayfaları (sayfalama), `term_links`, `@tfw/web` `terms()`; çizim kodu `render.rs`'e taşındı
- [x] 3.8 Taslaklar ve ileri tarihli yazılar (yayından çıkar, `--drafts`/`--future`/profil ile dahil edilir; onlara `page-link` hata verir)
- [x] 3.9 IR geçişleri: kök göreli yollara `base_url` yolu, yayınlanan dosyaların URL'leri ve çakışma denetimi, içindekiler (`page.toc`), SVG tanımlarının sayfa içinde tekilleştirilmesi; `rel="noopener"` gereksiz (target yok); `srcset` → 5.1, `minify` → 5.x
- [x] 3.10 Bağlantı denetimi (bitmiş HTML, `#parça` dahil, hedefe göre gruplanır), `static/` kopyalama, çıktı çakışmaları, atomik `dist/` yazımı, güvenli çıktı klasörü, `tfw build` (`--out`, `--base-url`)
- [x] 3.11 Tekrarlanabilirlik testi: `tests/sites/blog` (iki dil, koleksiyon, sayfalama, etiketler, taslak, ileri tarih, özel şablon, `static/`) hatasız ve uyarısız derlenir; farklı iş parçacığı sayılarıyla üç derleme bayt bayt aynı

## Faz 4 — Geliştirici deneyimi

- [x] 4.1 `tfw new <klasör> [--lang]` (Türkçe/İngilizce iskelet, hatasız derlenir) ve `tfw new-page <yol> [--collection]` (taslak olarak); `--theme` → temalar dağıtılınca
- [x] 4.2 `tfw dev`: axum sunucu (bellekten, kendi adresiyle), dosya izleme (100 ms), canlı yenileme (SSE), hatada son başarılı sürüm; derleme hattı `Site::build` olarak `tfw-site`'a taşındı
- [x] 4.3 Tarayıcıda hata ekranı (SSE `errors` olayı, Shadow DOM paneli, sonradan bağlanana da gider; başsız Chromium ile görsel olarak doğrulandı), son başarılı çıktıyı sunmaya devam
- [x] 4.4 Artımlı derleme: sayfa başına bağımlılık kaydı (yol + BLAKE3), `.tfw/cache/pages/` disk önbelleği (ortam parmak izi, `site` verisi duyarlı; site verisi ya da tarih kullananlar ve hatalılar hariç), `--no-cache`; `tfw dev` de aynı önbelleği kullanır
- [x] 4.5 "Önbellekli = temiz derleme" testi (`crates/tfw-site/tests/cached_equals_clean.rs`): deneme blogunun kopyasında 13 tür değişiklik, her adımda bütün çıktı baytları, hatalar ve uyarılar aynı; önbelleğe sokulan kasıtlı hatalarla testin onları yakaladığı doğrulandı
- [x] 4.6 `tfw doctor` (site.toml, içerik, şablonlar, çıktı klasörü, fontlar, paket klasörleri, önbellek), `tfw clean` (yalnızca site içi), `--timings` (aşamalar + en yavaş 10 sayfa), `--format json`, `--strict`; kaydet → yenile ölçüldü: p95 129 ms (hedef < 300 ms)
- [x] 4.7 Erişilebilirlik denetimi her derlemede (`lang`, `alt`'sız görsel, başlık atlaması, metinsiz bağlantı; uyarı, sayfalara göre gruplanmış) ve `tfw check --external` (HEAD→GET, 8 eşzamanlı, 10 sn, çalışanlar bir gün hatırlanır, 401/403/429 raporlanmaz)

## Faz 5 — Yayına hazır

- [x] 5.1 Varlık hattı
  - [x] 5.1a `assets/` (tema + site katmanı): CSS'te `@import` birleştirme, hedef tarayıcılar için önek/indirgeme, küçültme, göreli `url()` yeniden yazımı; her dosyaya içerik özetli ad; şablonda `asset()`; konumlu hatalar
  - [x] 5.1b İçerik görselleri: genişlik varyantları (`srcset`/`sizes`), AVIF + orijinal biçim (`<picture>`, KR-12), EXIF yönü, meta veri atılır, `.tfw/cache/images/` önbelleği, `[images]` ayarı; deneme blogunda gerçek JPEG (tekrarlanabilirlik testi AVIF'i de denetler)
  - [x] 5.1c HTML küçültme (`build.minify`): kendi muhafazakâr küçültücümüz (`tfw_html::minify`); deneme blogunda küçültülmüş = küçültülmemiş anlam testi
- [x] 5.2 Atom, RSS 2.0, JSON Feed: koleksiyon (`feed = true`) ve terim (`taxonomies.x.feed`) başına, dil bazında, liste sayfasının yanında (`atom.xml`, `rss.xml`, `feed.json`); `[feeds]` (`formats`, `limit`), `author`; mutlak bağlantılar, küçültülmemiş içerik; çıktı çakışma ve bağlantı denetiminde; şablonlarda `feeds`, gömülü `base.html`'de `<link rel="alternate">`
- [x] 5.3 `sitemap.xml` (`noindex` ve başka adrese kanonik olanlar hariç, `lastmod`, 50 000 adreste bölünür), `robots.txt` (`Sitemap:` satırıyla; `static/robots.txt` kazanır; `base_url` alt yoldaysa üretilmez), kanonik URL (frontmatter `canonical`), `noindex` → `<meta name="robots">`; `[build] sitemap`/`robots`
- [x] 5.4 SEO
  - [x] 5.4a Yazı başına yazar: frontmatter `author` (metin ya da metin dizisi; yoksa `site.toml`'daki `author`), sayfa verisinde ve şablonlarda `authors`, beslemelerde öğe yazarları (Atom `author`, RSS `dc:creator`, JSON `authors`)
  - [x] 5.4b Open Graph ve Twitter kartları: `[seo]` (`image`, `twitter`), frontmatter `image` (tam adres, site yolu ya da sayfaya göre dosya; dosya yayımlanır), tarihli sayfa `article`, `og:locale` yalnızca bölgeli dillerde, şablonlarda `page.seo`
  - [x] 5.4c JSON-LD: ana sayfa `WebSite`, tarihli sayfa `Article` (yazarlar `Person`), diğerleri `BreadcrumbList` (sayfası olan üst klasörler); `<`, `>`, `&` kaçışlanır; şablonlarda `page.json_ld`
- [x] 5.5 404 sayfası (`content/404.typ` → `/404.html`, dil klasöründe `/en/404.html`; yoksa gömülü `404.html`, `[build] not_found`; `static/404.html` kazanır; `tfw dev` 404'te gösterir), `aliases` yönlendirmeleri (meta refresh + kanonik + `noindex` sayfası, `_redirects.caddy`)
- [x] 5.6 `tfw vendor` (çevrimdışı paketler): bütün sayfalar önbelleksiz derlenir, açılan her paket (iç içe olanlar dahil) `vendor/packages/`'a geçici klasör + yeniden adlandırmayla kopyalanır; var olanlara dokunulmaz, kullanılmayanlar raporlanır; `--offline`
- [x] 5.7 `examples/showcase/`: tüm özellikleri gösteren genel örnek site (tr + en) + `default` tema (açık/koyu, WCAG AA, CSS parçaları, tr/en arayüz metinleri); gömülü `tfw/head.html` parçası; `--strict` ile hatasız/uyarısız derlendiğini doğrulayan test
- [x] 5.8 `Dockerfile` (çok aşamalı; `tfw` kaynaktan, BuildKit önbelleğiyle) + `deploy/Caddyfile` (zstd/gzip, önbellek başlıkları, CSP ve güvenlik başlıkları, `_redirects.caddy` ile gerçek 301, dil klasörüne göre 404); imaj derlenip çalıştırılarak denendi (86 MB, `HEALTHCHECK`), Chromium'da CSP ihlali yok; `production`/`development` profilleri `site.toml`'da tanımsızken de `--env` ile seçilebilir
- [x] 5.9 CI (`.github/workflows/ci.yml`): Linux'ta fmt, clippy, test (örnek site `--strict` dahil); macOS ve Windows'ta derleme + test; `cargo-deny` (`deny.toml`; geri çekilmiş `pin-project-lite` güncellendi, Typst/lightningcss içindeki iki açık gerekçeyle istisna); Docker imajı derlenip çalıştırılarak denenir; Dependabot ✓. Hata mesajlarında site içi yollar her sistemde `/` ile, `.gitattributes` ile LF. Depoda henüz uzak depo yok: iş akışı actionlint ile ve Docker denemesi yerelde doğrulandı; macOS/Windows sonuçları ilk push'ta görülecek
- [x] 5.10 README + Türkçe kullanım kılavuzu (`docs/`): `README.md` (dizin), `getting-started.md`, `content.md`, `configuration.md`, `templates.md`, `deploy.md` (ayrı depodaki site için alt modüllü Dockerfile, denendi), `commands.md`; örnekler gerçek çıktılarla denetlendi, bağlantılar ve çapalar doğrulandı; `tfw dev --help`'teki varsayılan profil ve belgelerdeki çıkış kodu 3 düzeltildi
- [x] 5.11 Örnek site Docker imajıyla Coolify'da çalışır (<https://sitedeneme.romlab.dev>, Cloudflare Tunnel arkasında, `TFW_BASE_URL` derleme değişkeniyle), Lighthouse ≥ 95: ana sayfa, matematik, görsel ve İngilizce sayfalarda mobil ve masaüstünde performans 97–100, erişilebilirlik, iyi uygulamalar ve SEO 100 (CSP Cloudflare Web Analytics'e izin verince). Depo GitHub'da SHA-256: `actions/checkout@v7`; Coolify 4.7 SHA-256 commit'i tanımadığı için yayın "Force deploy" ile. CI'ın macOS'ta bulduğu hata düzeltildi (sembolik bağlantılı sitede çıktı klasörü denetimi)

## Faz 6 — Gelişmiş özellikler

- [x] 6.1 Çok dillilik (hreflang, çeviriler, dil bazında feed; sayfa dilinin Typst'e `text(lang:)` olarak verilmesi, böylece tırnak ve tireleme dile uyar; dil bazında menüler `[lang.<dil>]` ile)
- [x] 6.2 Site içi arama (Pagefind) — kesin özellik
- [x] 6.3 Open Graph görsellerinin Typst şablonundan üretimi
- [x] 6.4 Matematik için MathML (SVG yedekli)
- [x] 6.5 Sayfaların PDF sürümleri — kesin özellik
- [x] 6.6 Hazır ikili sürümler (`cargo-dist`) ve `tfw` Docker imajı: beş hedef, kurulum betikleri, GitHub Release; `ghcr.io/efe-clk/tfw` (x86_64 + ARM64) sürüm programlarından; lisans bildirimleri (`licenses/`); `CHANGELOG.md`; ayrı depodaki site için kısa Dockerfile (yerelde denendi)
- [x] 6.7 Örnek site yeniden yazıldı: tfw'nin kendi rehberi (`examples/showcase`), bütün özellikleri kullanarak; ilk sürüm `v0.1.0` yayınlandı

## Faz 7 — Typst kapsamı (öncelikli)

- [x] 7.1 Kapsam taraması: standart kütüphanenin 113 öğesinin her biri için karar tablosu (`convert/coverage.rs`; Typst yeni öğe getirirse test kırılır) ve adıyla başka testte geçmeyen öğelerin anlık görüntüsü (`tests/elements/coverage.typ`)
- [x] 7.2 Küçük hatalar: `hide` ve `pdf.attach` paragrafı bölmüyor; `pdf.artifact` SVG yerine ekran okuyucudan gizli HTML; `#v`/`#h` boş paragraf bırakmıyor
- [x] 7.3 Liste numara türleri (`a.`/`I.` → `type`; `a)`, `(1)`, `1.a.`, işlev → Typst'in işaret metni) ve özel liste işaretleri; iç içe listelere derinlik aktarılıyor
- [x] 7.4 Yazı biçimleri: kalın `<b>`, italik `<i>`; renk, boyut (`em`), yazı tipi (eş aralıklıya `monospace` yedeği) ve diğer kalınlıklar `style` ile; başka dil `lang` ile; Typst'in yerleşik görünümü (başlık boyutu vb.) temaya kalır (KR-5 değişti)
- [x] 7.5a Hizalama: `align`, `set align`, iki yana yaslama, tablo ve ızgara hücre hizası → `text-align`
- [x] 7.5b Düzen: `block`/`box`/`pad` zemin, kenarlık, köşe, iç boşluk ve boyutu `style` ile; `stack` flexbox (`class="stack"`), `place` akışta; `repeat` süs olarak SVG'de kalır
- [x] 7.5c Kenarlıklı şekillerin SVG'si çizginin yarısı kadar kırpılıyor (çerçevenin sınırları çizgiyi içermiyor)
- [x] 7.6 Matematikte metin öğeleri (`strong`, `link`, renkli yazı, `box`) ve eğik kesir MathML'de kalsın
- [x] 7.6a Tema: blok denklemlerde (`div.math`, `overflow-x: auto`) gereksiz dikey kaydırma çubuğu çıkıyor
- [x] 7.7 Typst'in `html` modülü (`html.elem` …)
- [x] 7.8 PDF görseller

## Faz 8 — Kararlılık

- [x] 8.1 Çökme yalıtımı: bir sayfayı derlerken Typst'te ya da tfw'de oluşan bir çökme (panik) bütün derlemeyi ve `tfw dev`'i durdurmasın; o sayfanın hatası olsun ("lütfen bildirin" notuyla)
- [x] 8.2 Rastgele girdi testleri (`proptest`): rastgele Typst kaynakları (biçim, matematik, öğeler, show kuralları) ve bozulmuş örnek sayfalar; tfw çökmemeli, HTML geçerli ve her seferinde aynı olmalı. Frontmatter ve `site.toml` için de
- [x] 8.3 Typst'in kendi test dosyalarıyla tarama (0.15.1, binlerce `.typ`): hepsi tfw'den çökmeden geçmeli; isteğe bağlı test, CI'da haftada bir
- [x] 8.4 Hız ölçümleri: üretilmiş büyük bir site (ör. 1000 sayfa) ile ilk derleme, önbellekli derleme, tek sayfa değişince `tfw dev`; sonuçlar belgede, yavaşlama CI'da görülsün
- ~~8.5 Platformlar: Windows ve macOS'ta boşluklu/Türkçe karakterli yollar, `tfw dev` dosya izleme~~ — çıkarıldı (05.12.2026): tfw sahibinin kendi kullanımı için, yalnızca Linux'ta kullanılıyor

## Faz 9 — TypeScript

Temalar ve siteler `assets/` içine `.ts` koyar; tfw bunları CSS gibi kendisi işler: Node.js gerekmeden derler, birleştirir, küçültür, adına içerik özeti ekler. TypeScript'in kendi derleyicisi (`tsc` 7) derler ve denetler, `rolldown` birleştirir ve küçültür (KR-13). Bilinçli olarak yalnızca TypeScript (sahibinin kararı, 06.12.2026): tfw `.js` dosyası derlemez; `assets/`'teki bir `.js` eskisi gibi yalnızca kopyalanır. npm paketlerinin JavaScript'i bağımlılık olarak birleştirilir.

- [x] 9.1 Araştırma ve karar (KR-13): TypeScript 7.0.2'nin kendi derleyicisi (`tsc`, Node.js'siz tek dosya) tür denetler ve JavaScript'e çevirir; `rolldown` 1.3.2 birleştirir, gereksiz kodu atar ve küçültür. `tsc` npm'in resmi deposundan sabit sürüm ve sha512 denetimiyle indirilir, Docker imajında hazır gelir. npm paketlerinin kurulumu 9.5'te
- [x] 9.2 Temel derleme: `assets/`'teki `.ts` dosyaları giriş dosyasıdır; `tsc` denetler ve derler, `rolldown` `import` ettiklerini tek dosyada birleştirir, gereksiz kodu atar, `minify` açıksa küçültür; `asset('js/main.ts')` → `/assets/js/main.<özet>.js`. `_` ile başlayan ve `.d.ts` dosyaları yalnızca içe aktarılır, sitenin dosyası temanınkinin yerine geçer. Tür ve `import` hataları dosya ve satırla derlemeyi durdurur. `rolldown_common`'ın bütün programda serde_json `arbitrary_precision`'ı açması şablonlardaki sayıları bozuyordu: `third_party/`'de yamalı kopya
- [x] 9.3 Gelişmiş paketleme: kullanılmayan kodun atılması (tree-shaking); birden çok giriş dosyasının ortak kodu ayrı parçada (`assets/chunks/`, code splitting); `import()` ile sonradan yükleme; şablonda `script('js/main.ts')` parçalar için `<link rel="modulepreload">` yazar; JSON içe aktarma, `new URL("./x.wasm", import.meta.url)` ile WASM; Web Worker'lar (`new Worker(new URL("./is.ts", import.meta.url))`). Hepsi gerçek tarayıcıda (Chromium) denendi
- [x] 9.4 Ayarlar: sitenin `tsconfig.json`'u okunur (yorumlar ve `extends` dahil; `paths` kısayolları, `jsx` ayarları, `target`; yanlış ayar dosya ve satırla hata); TSX (`.tsx`, `jsxImportSource` ile; Preact, React, Solid gibi npm kütüphaneleri 9.5'te); `import.meta.env` ile ortam (`TFW_ENV`, `DEV`, `BASE_URL`) ve `site.toml`'un `[scripts] env` değerleri (profille değişebilir); `[scripts] minify`. Hedef `tsconfig.json`'dan gelir; kaynak haritaları 9.7'de
- [x] 9.5 npm paketleri: `import confetti from "canvas-confetti"` çalışır; `package.json`'un `exports`/`browser` alanları, CommonJS paketler, `process.env.NODE_ENV`; türler paketten ya da `@types`'tan; lisanslar `scripts-licenses.txt`'de. Node.js'siz kurulum: `tfw install`, `tfw add [-D]`, `tfw remove` npm'in kendi `package-lock.json`'unu yazar (npm ile aynı ağaç), paketler özet denetimiyle kurulur, kurulum betikleri hiç çalışmaz; `tfw build` `node_modules/`'u kilitten kurar (Docker'da Node.js'siz). yarn/pnpm/bun'un `node_modules`'u da çalışır. Preact ve canvas-confetti gerçek tarayıcıda denendi
- [x] 9.6 Tür denetimi: `tfw check` TypeScript'in kendi denetleyicisini sitenin `tsconfig.json`'uyla çalıştırır; hatalar tfw'nin biçiminde, `--strict`'te derlemeyi durdurur; `[scripts] typecheck = "auto" | "always" | "off"`. tfw'nin sağladıkları için tür tanımları (`import.meta.env`, sayfa verisi); `tfw new` başlangıç `tsconfig.json`'u yazar; Docker imajında denetleyici hazır
- [x] 9.7 `tfw dev`: yalnızca değişen betikler yeniden derlenir; geliştirmede kaynak haritaları (tarayıcıda hata `.ts` dosyasının satırını gösterir); betik değişince sayfa yenilenir; derleme hatası tarayıcıdaki hata ekranında
- [x] 9.8 Sayfaya özel betikler: `@tfw/web`'de `script("js/grafik.ts")` yalnızca o sayfaya ekler (frontmatter'da `scripts` da olur); Typst'ten betiğe veri: `data(...)` sayfaya `<script type="application/json">` olarak yazar, betik onu okur (CSP'ye uygun, çalıştırılan satır içi betik yok)
- [x] 9.9 Güvenlik ve tekrarlanabilirlik: CSP ile uyum (yalnızca `'self'`, satır içi betik yok); isteğe bağlı `integrity` (SRI) öznitelikleri; aynı girdi her derlemede aynı dosyayı verir; derlenen betikler `.tfw/cache/`'te saklanır
- [x] 9.10 Belgeler (`docs/scripts.md`), showcase'te örnekler, anlık görüntü ve uçtan uca testler (betiğin gerçek tarayıcıda çalıştığı da denenir), `licenses/THIRD-PARTY.md`; deneme sitesine TypeScript ile koyu/açık tema düğmesi ve kod kopyalama düğmesi; yeni sürüm (yayınlamadan önce sorulur). Yayınlanan: 0.3.0, Docker imajı salt okunur site hatası yüzünden 0.3.1 ile. Deneme sitesi sonra design-system’e göre yeniden yapıldı; tema düğmesi bu yüzden kaldırıldı (görsel dil yalnızca koyu).

## Faz 10 — Gerçek site ve hız

Hedef FOG-2: 1.000 sayfalık sitede tek sayfa değişince tarayıcı 300 ms içinde yenilensin (8.4'teki ölçümde 0,97 s; sürenin yarısından çoğu her derlemede baştan kurulan arama dizini).

- [x] 10.1 Taksonomilere başlık: `tags = { title = "Etiketler" }` ya da dil başına `title = { tr = "Etiketler", en = "Tags" }`; `/tags/` sayfası, gezinti yolu ve dil bağlantıları artık "tags" yazmıyor
- [x] 10.2 Arama dizini her derlemede baştan kurulmasın: aranabilir sayfalar değişmediyse dizin `.tfw/cache/search/`'ten gelir; `tfw dev`'de sayfa hemen yenilenir, dizin arkada kurulup sonra yerine konur
- [x] 10.3 `tfw dev` derlemeyi bellekte tutsun: siteyi her değişiklikte diskten baştan yüklemek ve önbelleği diskten okumak yerine yalnızca değişen dosyaya bağlı sayfalar derlenir; site dizini (başlıklar, tarihler, etiketler) değişmediyse yalnızca o sayfaların şablonu yeniden çalışır
  - Yapılan: site yine her seferinde yüklenir (6 ms), ama sayfalar önbellekten (dizini okuyanlar da), şablon sonuçları bellekten (`Reuse`) gelir, sayfa başına işler paralel. 1000 sayfada yeniden derleme 150 → 90 ms, kaydetme→yenileme p95 0,22 s.
- [x] 10.4 Yalnızca CSS değişince: sayfalar derlenmez, tarayıcı sayfayı yenilemeden yeni stil dosyasını yükler (kaydırma yeri korunur)
  - Ayrıca bulunan hata: SSE olayları verisiz gidiyordu, tarayıcılar yok sayıyordu; `tfw dev` hiç kendiliğinden yenilemiyordu. Düzeltildi, test yardımcısı artık veri ister.
- [x] 10.5 Hız ölçümü yeniden (`speed.rs`), sınırlar ve belgeler güncellenir; FOG-2'nin karşılandığı 1.000 sayfada gösterilir; yeni sürüm (yayınlamadan önce sorulur). Faz 11'den sonra 0.4.0 olarak yayınlandı
- [ ] 10.6 Gerçek site ayrı depoda (hangi site ve içerik, başlarken sahibine sorulur)

## Faz 11 — Kararlılık (yeniden)

Faz 8'in denetimleri, Faz 9 ve 10'da eklenen parçalara (TypeScript, npm, arama dizininin saklanması, `tfw dev`'in bellekteki yeniden kullanımı, yalnızca CSS yenilemesi) uygulanır. Bitince 10.5'teki sürüm yayınlanır.

- [x] 11.1 Çökme yalıtımı: CSS, görseller, TypeScript ve npm, arama dizini, şablonlar ve küçültme. Bunlardan birindeki çökme o dosyanın ya da sayfanın hatası olsun; `tfw dev`'de arkada kurulan arama dizini çökerse bildirilsin
  - Yapılan: koruma `tfw_html::guard`'da; her korumayı `crates/tfw-cli/tests/crash.rs` hata ayıklama derlemesinde `TEST_TFW_CRASH` ile çökerterek dener
- [x] 11.2 Rastgele girdi testleri, yeni girdiler: `tsconfig.json`, `package.json` ve `package-lock.json`, CSS, TypeScript kaynakları (birleştirici), `site.toml`'un yeni anahtarları (`[scripts]`, taksonomi başlıkları). tfw çökmemeli, sonuç her seferinde aynı olmalı
  - Yapılan: `crates/tfw-assets/tests/random.rs` ve `crates/tfw-site/tests/random.rs`'e yeni anahtarlar. Bulunanlar (ikisi de düzeltildi): tür denetimi kapalıyken birleştirici hataları Rust yapısı olarak gösteriliyordu; birden çok eksik `@import`'ta bildirilen hata derlemeden derlemeye değişiyordu
- [x] 11.3 "`tfw dev` = temiz derleme": bellekteki yeniden kullanım (10.3) ve saklanan arama dizini (10.2) ile art arda değişikliklerden sonra sunulan bütün dosyalar, hatalar ve uyarılar temiz derlemeyle aynı; betikler ve CSS dahil
  - Yapılan: `cached_equals_clean.rs`'e ikiz test: bellekteki yeniden kullanım, önbellek ve sonradan kurulan arama dizini ile 18 tür değişiklikten (13 eski + stil dosyası, betik, bozulan ve düzelen betik, taksonomi başlığı) sonra sunulan her dosya, hata ve uyarı geliştirme profilindeki temiz derlemeyle aynı. Fark bulunmadı
- [x] 11.4 Art arda hızlı kaydetmeler: derleme sürerken gelen değişiklikler ve arkadaki arama dizini yarışları; sonunda sunulan site son kaynakla temiz derlemenin aynısı, eski arama dizini yeni sayfaların üstüne yazılmaz
  - Yapılan: `crates/tfw-cli/tests/dev.rs`'e iki test. Biri 40 hızlı kaydetmeden (biri sayfayı bozar) sonra sunulan her sayfa, metin dosyası ve arama dizininin temiz `tfw build`'le aynı olduğunu; öbürü uzun sayfalı sitede eski dizin geç bitse de yeni sayfanın hiçbir an eski haline dönmediğini denetler. İkisinin de sunucu kasıtlı bozulunca başarısız olduğu görüldü. Hata bulunmadı

---

# Typeset: framework'e geçiş (Faz 12–19)

Karar (sahibi, 09.12.2026): tfw, **Typeset** adıyla, Rust ile yazılmış, Typst ile web sitesi üreten en gelişmiş ve en kapsamlı framework olacak. Depo `efe-clk/typeset` olarak yeniden adlandırıldı; kod ve belgeler henüz `tfw` adını kullanıyor (Faz 12'de değişir). Geliştirme `main` dalında yürür (11.12.2026: `main2` ile ayrı dal düzeni bırakıldı).

Sabit sınırlar: yalnızca Linux (x86_64 + ARM64); içerik ve şablon dili Typst, betik dili TypeScript. Kapsam dışı: macOS/Windows, SSR, API route, form arka ucu, kullanıcı hesabı, veritabanı, in-process eklenti çalışma zamanı, kendi paket yöneticisi. Bu kararlar yalnızca somut, belgelenmiş bir ihtiyaçla geri alınır.

İki temel karar:

- **KR-11 güncellenir, iptal edilmez.** Dışarıdan Rust/WASM kod yükleyen in-process eklenti sistemi yazılmaz (büyük ve kalıcı bakım yükü). Genişletilebilirlik iki hafif yolla sağlanır: (1) dondurulmuş, belgelenmiş **public yüzey** (`@typeset/web`, şablon API'si, `site.toml` şeması, frontmatter, dizin düzeni, çıkış kodları); (2) `site.toml`'daki `[hooks]` ile **dış-komut derleme kancaları** (TypeScript kancaları dahil). "Tek parça program" felsefesi korunur.
- **Gerçek island (SSR + hydration) yazılmaz.** TS/TSX ve npm desteği Faz 9'da tamamlandı; içerik zaten Typst'ten statik HTML olarak geliyor. Üstüne yalnızca bileşen bağlama ergonomisi eklenir (Faz 15).

Her adım bitince mevcut kural geçerlidir: `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` temiz geçer ve küçük bir commit atılır.

## Faz 12 — Ad ve CLI (kimlik)

Framework olarak konumlandırmanın ilk adımı. Ad ve komut yapısı repo, ikili, Docker imajı, kurulum betiği, CI ve her belgeye dokunur; bu yüzden diğer yeni fazlardan **önce** yapılır. Eski adlar bir sürüm boyunca alias olarak kalır, mevcut siteler kırılmaz.

- [x] 12.1 Ad kararı: **Typeset**. Depo `efe-clk/typeset`, ikili `typeset`, Typst paketi `@typeset/web`, imaj `ghcr.io/efe-clk/typeset`. "framework" sözcüğü README ve depo açıklamasında durur, adın içinde değil
- [x] 12.2 Ad çakışma denetimi: crates.io `typeset`, Typst Universe `typeset`, GitHub org `typeset`, `typeset.dev`; dolu olan varsa yalnızca o alan için alternatif ad alanı (ikili ve repo adı değişmez). Sonuç: [docs/decisions/12-name-check.md](docs/decisions/12-name-check.md); engel yok, yalnızca alan adı açık (Faz 18'e kadar gerekmez)
- [x] 12.3 Crate'ler yeniden adlandırılır: `tfw-html` → `typeset-html`, `tfw-typst` → `typeset-typst`, `tfw-site` → `typeset-site`, `tfw-assets` → `typeset-assets`, `tfw-server` → `typeset-server`, `tfw-cli` → `typeset-cli`; `TfwWorld` → `TypesetWorld`; `tfw_html::guard` → `typeset_html::guard`; `TEST_TFW_CRASH` → `TEST_TYPESET_CRASH`; bütün testler yeşil kalır
- [x] 12.4 CLI gruplu yapıya taşınır (çıkış kodları 0/1/2 ve `--format json` aynen):
  - Yaşam döngüsü (düz): `create <klasör>`, `dev`, `build`, `preview`, `check`
  - İçerik: `new page <yol>`, `new collection <yol>`
  - Paket ve tema: `add <npm> [-D]`, `add theme <...>`, `remove <...>`, `upgrade theme <...>`, `install`, `vendor`
  - Bakım: `info`, `doctor`, `clean`
  - Araçlar: `util render <dosya.typ>`, `util highlight-css`
  - Yapılan: gruplu yapı; `preview`/`info` 12.5'te, tema komutları Faz 14'te. İkili adı `typeset`'e 12.6'da, `tfw` yönlendiricisiyle birlikte geçer (arada Docker ve yayın akışı bozulmasın diye)
- [x] 12.5 Yeni komutlar: `preview` (`dist/`'i yerelde sunar; `_redirects.caddy` ve dil klasörüne göre 404 kurallarını uygular, böylece Caddy'siz de yayın hali görülür), `info` (typeset, Typst, `tsc`, `rolldown` sürümleri; hedef; önbellek konumu; `--format json`)
- [x] 12.6 Geriye uyumluluk (bir minor sürüm boyunca): ikili adı `typeset` olur, `tfw` ikilisi `typeset`'e yönlendirir ve bir kez uyarır; eski komut adları (`new`, `new-page`, `render`, `highlight-css`) gizli alias + uyarı; `@tfw/web` içe aktarımı çalışır + uyarı; `TFW_ENV`/`TFW_BASE_URL` okunur, `TYPESET_*` önceliklidir; `.tfw/` önbelleği ilk çalıştırmada `.typeset/`'e taşınır
- [x] 12.7 CI'dan macOS ve Windows işleri ile `cargo-dist`'in Linux dışı hedefleri kaldırılır (8.5 kararının tamamlanması); hedefler yalnızca `x86_64-unknown-linux-gnu` ve `aarch64-unknown-linux-gnu`
- [x] 12.8 Altyapı yeni adla: `Dockerfile`, `docker/`, `dist-workspace.toml`, kurulum betikleri, `.github/workflows/`, `deploy/Caddyfile`, `CLAUDE.md`, `docs/`, `examples/showcase` (gömülü `tfw/head.html` → `typeset/head.html`, eski ad bir sürüm alias); `ghcr.io/efe-clk/tfw` son kez mevcut sürümle etiketlenir ve README'de yeni imaja yönlendirilir
- [x] 12.9 Sürüm 0.5.0 (kırıcı: ad). CHANGELOG'da tek sayfalık geçiş rehberi: ikili adı, imaj adı, `@typeset/web`, ortam değişkenleri, komut adları — hazır (11.12.2026): sürüm ve CHANGELOG commit'lendi; `v0.5.0` etiketi atıldı

**Çıkış kriteri:** Her yerde Typeset adı ve yeni CLI; eski adlar alias olarak çalışıp uyarı veriyor; kurulum betiği ve Docker yeni adla kuruyor; showcase `--strict` temiz; belgeler tutarlı.

## Faz 13 — Genişletme noktaları (kararlı yüzey + kancalar)

Framework'ü statik site üretecinden ayıran şey genişletilebilirliktir. KR-11'in yeni haliyle: in-process eklenti yok; public yüzey dondurulmaya hazırlanır, dış-komut kancaları eklenir.

- [x] 13.1 Public yüzey envanteri (`docs/reference/surface.md`): `@typeset/web`'in bütün işlevleri, şablon değişkenleri ve minijinja filtreleri (`url`, `asset`, `script`, `date`, `t` …), `site.toml` anahtarları, frontmatter alanları, dizin düzeni (`content/`, `assets/`, `themes/`, `static/`, `i18n/`, `data/`), çıkış kodları, ortam değişkenleri; her satır `kararlı` ya da `iç` işaretli
- [x] 13.2 Derleme kancaları (`site.toml` `[hooks]`): `pre_build`, `post_build`, isteğe bağlı `post_page`; dış komut olarak çalışır; bağlam ortam değişkenleriyle (`TYPESET_OUT`, `TYPESET_BASE_URL`, `TYPESET_ENV`, değişen dosya listesi dosya yoluyla); kanca hatası = derleme hatası (komut adı ve çıkış koduyla); `--no-hooks` ile atlanır; profil bazında tanımlanabilir; `typeset dev`'de de çalışır. `post_page` ertelendi: tanımı belirsiz, isteğe bağlıydı; `post_build` + `TYPESET_DIST` aynı işi görür
- [x] 13.3 Kanca çıktıları: kancanın yazdığı dosyalar ara klasörde toplanır, çıktı-çakışma ve bağlantı denetiminden geçirilerek `dist/`'e alınır; kanca sırası deterministik (tekrarlanabilirlik korunur); kanca çökmesi çökme yalıtımı altında
- [x] 13.4 TypeScript kancaları: `[hooks] post_build = "hooks/istatistik.ts"` biçiminde `.ts` dosyası verilirse Typeset onu kendi `tsc` + `rolldown` hattıyla derler ve çalıştırır (Node.js'siz; çalışma zamanı kararı bu adımda araştırılır ve KR olarak yazılır). Böylece kanca yazmak için yalnızca TypeScript bilmek yeter. Karar (KR-14, sahibin onayı): Node.js'siz değil, sistemdeki Node.js, Bun ya da Deno çalıştırır; derleme `rolldown` + `tsc` ile, yardımcı modül `typeset/hooks`; Docker imajı Node.js'li tabana geçti
- [x] 13.5 Şablon genişletme kuralları belgelenir: tema/site makroları ve parçaları, kararlı filtre listesi, gömülü parçaların (`typeset/head.html`) ezilme yolu; iç olanlara şablondan erişim uyarı verir. `@theme/` ve `@typeset/` adlarıyla temanın ya da gömülünün şablonu genişletilir; `__` değerleri uyarı verir
- [x] 13.6 Belgeler (`docs/extending.md`), showcase'te örnek kanca (derleme sonrası istatistik dosyası üreten TypeScript kancası), uçtan uca test; "önbellekli = temiz derleme" testine kanca değişiklikleri eklenir

**Çıkış kriteri:** Çekirdeğe dokunmadan, `[hooks]` ile derleme hattına dış bir adım eklenebiliyor ve çıktısı denetimlerden geçiyor; kararlı yüzey listesi hazır.

## Faz 14 — Tema ekosistemi

Şu an tek `default` tema var ve klasör elle kopyalanıyor. Tema sürümlü, ayarlı, kalıtımlı, kurulabilir ve güncellenebilir bir paket olur. Ayrıntı: [docs/tasks/phase-14.md](docs/tasks/phase-14.md) (fazın başında sahibine sorulacak 3 karar orada).

- [x] 14.1 Tema paketi `theme.toml`: ad, sürüm, uyumlu Typeset aralığı, `extends`, diller, npm bağımlılıkları, ayar şeması; tema şablon, varlık, i18n, static, data ve Typst yardımcıları taşır; tema kanca tanımlayamaz
- [x] 14.2 Ortak şema motoru (`schema.rs`, Faz 16 da kullanır) ve `[theme.options]`: tür denetimi, konumlu hatalar, `renamed_from`/`deprecated`; ayarlar şablonda, Typst'te, TypeScript'te ve CSS değişkeni olarak okunur
- [x] 14.3 Katmanlar ve kalıtım: site > tema > üst tema > gömülü, her katman türü için tek sıra; `@theme:<ad>/…` şablon adları
- [x] 14.4 `typeset theme add|list|remove` ve `typeset create --theme`: git, yerel klasör, arşiv; `typeset.lock` (commit + BLAKE3 özeti); arşiv güvenliği; elle değişiklik algılama
- [x] 14.5 `typeset theme upgrade` (fark, sitenin ezdiği dosyalarda değişenler, ayar şeması geçişi, `--dry-run`/`--yes`) ve `typeset theme eject`
- [x] 14.6 Tema yazarı araçları: `typeset theme new`, `typeset theme check` (şema, şablonlar, örnek siteyle `--strict`, HTML ve erişilebilirlik), `typeset theme info`
- [x] 14.7 `typeset dev` tema dosyalarını ve ayarlarını izler
- [x] 14.8 Referans temalar: `default` paketlenir, ikinci tema `docs` (belge sitesi), kalıtım örneği; hepsi `--strict` temiz
- [x] 14.9 Belgeler (`docs/themes.md`: kullanmak, yazmak, yayımlamak), yüzey başvurusu, CHANGELOG

**Çıkış kriteri:** İki farklı site aynı çekirdeği farklı tema, sürüm ve ayarlarla kullanıyor; güncelleme site ezmelerini bozmadan uygulanıyor ve ne değiştiğini gösteriyor; kilitle derleme tekrarlanabilir.

## Faz 15 — Bileşen modeli (island'lar)

TypeScript, TSX ve npm (Preact/React/Solid) Faz 9'da tam. Eksik olan, etkileşimli bir bileşeni sayfadaki bir yere bağlamanın kısa, standart ve denetimli yolu. Gerçek SSR/hydration kapsam dışı. Ayrıntı: [docs/tasks/phase-15.md](docs/tasks/phase-15.md).

- [x] 15.1 `island(script, props, load, body)` Typst'te ve şablonda; props CSP uyumlu JSON (paylaşılan props tek blok); hata konumu için çağrı satırını taşıma (ilk teknik risk)
- [x] 15.2 Runtime (< 1,5 KB gzip): `init(el, props, ctx)` sözleşmesi, temizleme, `AbortSignal`, hata yalıtımı, `data-island-ready`
- [x] 15.3 Yükleme stratejileri: `load`, `idle`, `visible`, `media(…)`, `interaction`, `manual`
- [x] 15.4 Çerçeve yardımcıları: `typeset/islands/preact|react|solid|vue|svelte|element` (Web Components); `.vue`, `.svelte` ve Solid JSX'i çerçevenin kendi derleyicisiyle, ayrı süreçte; kullanmayan siteye maliyet sıfır
- [x] 15.5 Props tür denetimi: betiğin beklediği türe karşı, Typst satırıyla; altı araçta da
- [x] 15.6 Island'lar arası küçük olay kanalı (`channel`)
- [x] 15.7 `typeset dev`'de island sıcak yenileme (sayfa yenilenmeden yeniden bağlama)
- [x] 15.8 Betik raporu ve sayfa başına JS bütçesi (`[scripts] budget_kb`)
- [x] 15.9 Belgeler (`docs/islands.md`), showcase örnekleri, Chromium uçtan uca testleri (stratejiler, CSP, yardımcılar)

**Çıkış kriteri:** Birkaç satırla TS/TSX bileşeni island olarak bağlanıyor, seçilen stratejiyle yükleniyor, props türü denetleniyor, dev'de sayfa yenilenmeden güncelleniyor; CSP ihlali yok.

## Faz 16 — İçerik katmanı (veri, şemalar, veriden sayfa, sorgular)

"En kapsamlı" iddiasının içerik tarafı. Ayrıntı: [docs/tasks/phase-16.md](docs/tasks/phase-16.md).

- [x] 16.1 Veri dosyaları: `data/` (TOML/JSON/YAML/CSV, tema + site katmanı) → Typst `data-file()`, şablonda `data.<ad>`, TypeScript'te `typeset/data/<ad>` (türleriyle); bağımlılık izleme
- [x] 16.2 Şemalar: `_collection.toml` `[schema]` ve `data/<ad>.schema.toml`; `ref` (sayfa/veri başvurusu), `markup`; alan satırıyla hata; `typeset new page` şemadan iskelet; TypeScript türleri
- [x] 16.3 Veriden sayfa: `_from_data.toml` + `_item.typ`; üretilen sayfa her özelliği alır (dil, taksonomi, besleme, arama, OG, PDF, koleksiyon); öğe başına önbellek; 5.000 öğe ölçümü
- [x] 16.4 Sorgular ve ilişkiler: `pages(…)` filtre/sıralama/sınır, `group-by` arşivleri, ilgili yazılar, seriler (sıra, önceki/sonraki), koleksiyon önceki/sonraki, geri bağlantılar, okuma süresi
- [x] 16.5 Menüler: dil başına menüler zaten var (6.1); yeni: frontmatter'dan menüye ekleme, alt menüler, `active`
- [x] 16.6 Belgeler, showcase örnekleri; "önbellekli = temiz derleme" testine veri, şema, öğe ve seri değişiklikleri

**Çıkış kriteri:** Veri dosyaları Typst, şablon ve TypeScript'ten okunuyor; veriden sayfa üretiliyor; şemalar alan satırıyla hata veriyor; sorgular deterministik; artımlı derleme temiz derlemeyle aynı.

## Faz 17 — Kararlılık ve 1.0

Faz 8 ve 11'in denetimleri yeni parçalara uygulanır; public yüzey dondurulur; uyumluluk sözü ve yönetişim yazılır. "Framework" iddiasını asıl taşıyan faz.

- [x] 17.1 Çökme yalıtımı (`typeset_html::guard`) ve `proptest`: kancalar, tema kurulumu ve kilit dosyası, `[theme.options]`, island props, veri dosyaları ve koleksiyon şemaları
- [x] 17.2 "`typeset dev` = temiz derleme" ve art arda hızlı kaydetme testlerine kancalar, tema, island ve veri dosyaları eklenir
- [x] 17.3 Public yüzey dondurulur (13.1 envanteri 1.0 yüzeyi olur); yüzey değişikliğini yakalayan anlık görüntü testi (`@typeset/web` işlevleri, `site.toml` şeması, CLI `--help` çıktısı)
- [x] 17.4 Uyumluluk politikası (`docs/compatibility.md`): 1.0+ SemVer; minor/patch'te kırıcı değişiklik yok; kırıcı = major + geçiş rehberi + en az bir major süre uyarılı eski yol; Typst sürüm yükseltmesi minor (çıktı değişirse belirtilir)
- [x] 17.5 Yönetişim: `CONTRIBUTING.md`, issue/PR şablonları, `SECURITY.md`; lisans (MIT/Apache-2.0) README ve ARCHITECTURE'da tutarlı
- [x] 17.6 Belge tutarlılığı: tüm `tfw` → Typeset (11.12.2026'da yapıldı: eski adlar ve uyumluluk katmanı kaldırıldı); Faz 13–16'nın getirdikleri belgelerde (ARCHITECTURE durum başlığı, depo adı, KR-11 notu ve `content.md`'deki sayfa dili notu 11.12.2026'da düzeltildi); bütün bağlantı ve çapalar denetlendi (30 belge, 0 kırık)
- [x] 17.7 Hız: FOG-2 (1.000 sayfada kaydet→yenile < 300 ms) kancalar, tema ve island'larla korunuyor (p95 273 ms); V-1 varsayımı 5.000 sayfada ölçüldü (temiz 4,81 s / 1,22 GiB, önbellekli 1,68 s / 460 MiB), sonuç ARCHITECTURE'da
- [x] 17.8 Sürüm 1.0.0, GitHub Release, imaj `:1` ve `:latest` — yayımlandı (`v1.0.0`, GitHub Release ve `ghcr.io/efe-clk/typeset:1` / `:1.0` / `:1.0.0` / `:latest` hazır)

**Çıkış kriteri:** Public yüzey dondurulmuş, uyumluluk politikası yazılı, belgeler tutarlı, 1.0.0 yayında.

## Faz 18 — (İsteğe bağlı) İngilizce belgeler ve belge sitesi

Yalnızca Typeset dış kullanıcılara açılacaksa; ihtiyaç doğunca başlanır.

- [x] 18.1 İngilizce belgeler (`docs/en/`): getting-started, content, configuration, templates, scripts, themes, islands, extending, deploy, commands, compatibility ve reference/surface
- [x] 18.2 Typeset ile üretilmiş belge sitesi (dogfood), 14.6'daki belge temasıyla ([`examples/docs/`](examples/docs/), iki dilli EN/TR, `docs_site` testiyle doğrulanıyor)
- [x] 18.3 Typst Universe'te ayrı bir yardımcı paket gerekip gerekmediğine karar: gömülü `@typeset/web:0.1.0` yeterli, ayrı paket yayımlanmaz ([karar kaydı](docs/decisions/18-typst-universe.md))

**Çıkış kriteri:** (Açılırsa) İngilizce belgeler ve canlı belge sitesi yayında.

## Faz 19 — Yönetim paneli (`typeset admin`)

Sahibin kararı (11.12.2026): gelişmiş, kapsamlı ve işlevsel bir web arayüzlü yönetim paneli; 06.12.2026'da bırakılan CMS fikrinin yerine geçer. Panel yalnızca sitenin dosyalarını ve git'i düzenler; çıktı yine statik site, veritabanı yok. Arayüz, sahibin isteğiyle `/awwwards-web-designer` skill'iyle tasarlanır ve yapılır. 1.0'dan sonra (1.x).

Sahibin kararları (12.12.2026): panel hem bilgisayarda hem sunucuda çalışır (önce yerel, sonra sunucu kipi: giriş, oturum, HTTPS); Typst metni + canlı önizleme; Türkçe ve İngilizce arayüz. Ayrıntı: [docs/tasks/phase-19.md](docs/tasks/phase-19.md).

- [x] 19.1 Mimari: `typeset-admin` crate'i, sürümlü JSON API, gömülü arayüz (TypeScript + Preact, kendi rolldown hattımızla), güvenlik (yalnızca `127.0.0.1`, siteden ayrı adres, anahtar, CSRF, yol hapsi), dışarıdan değişiklikte çakışma denetimi; ARCHITECTURE'da KR-16
- [x] 19.2 Tasarım (`/awwwards-web-designer`): tasarım dili, belirteçler (`_tokens.css`), bileşen kütüphanesi (`_parts.tsx`, `_shell.tsx`), hareket (`prefers-reduced-motion`), WCAG 2.2 AA; onaylı ([plan](docs/decisions/19-admin-design.md))
- [x] 19.3 Pano: derleme durumu, hatalar ve yerinde düzeltmeler (bağlantı, alt metin, özet; geri almalı), sağlık (kırık bağlantı, erişilebilirlik, eksik özet/görsel/çeviri, büyük görsel, JS bütçesi, kancalar), sayfa haritası ve önizleme, git durumu, yeni yazı ve siteyi denetle
- [ ] 19.4 İçerik yönetimi: içerik ağacı, arama ve süzgeçler, oluştur/taşı/yeniden adlandır (eski adres `aliases`'a, bağlantılar güncellenir), toplu işlemler, zamanlama, çeviri matrisi
- [ ] 19.5 Düzenleyici: CodeMirror 6 ile Typst, yazarken tanılar, kaydetmeden canlı önizleme ve kaydırma senkronu, tamamlama ve ekleme yardımcıları, şemadan frontmatter formu (iki yönlü), otomatik kayıt
- [ ] 19.6 Medya kitaplığı: yükleme, kullanım yerleri, kullanılmayan dosyalar, varyant önizlemesi, alt metin denetimi
- [ ] 19.7 Veri dosyaları (form/tablo), taksonomiler (yeniden adlandır/birleştir), menüler (sürükle-bırak); yorumlar korunarak yazım
- [ ] 19.8 Ayarlar (`site.toml` formu + ham TOML), tema ayarları ve güncelleme, npm paketleri, kancalar
- [ ] 19.9 Derleme, denetim, git (fark, commit, gönder, sayfa geçmişi, geri dönme) ve tek düğmeyle yayımlama (isteğe bağlı dağıtım webhook'u)
- [ ] 19.10 Komut paleti, kısayollar, sekmeler, bildirimler, Türkçe/İngilizce arayüz, 5.000 sayfada hız
- [ ] 19.11 Belgeler (`docs/admin.md`), API ve Chromium uçtan uca testleri, güvenlik gözden geçirmesi
- [ ] 19.12 Sunucu kipi: giriş (parola + ikinci adım), oturumlar, HTTPS, ayrı adresli önizleme, sunucuda git, Docker/Coolify kurulumu, telefonda kullanım

**Çıkış kriteri:** Sahibi terminal açmadan yazı oluşturup canlı önizlemeyle düzenleyebiliyor, görsel ekleyebiliyor, ayarları değiştirip siteyi denetleyip yayımlayabiliyor; panel yerelde ve sunucuda güvenli, hızlı ve erişilebilir; paneli kullanmayan sitenin çıktısı değişmiyor.

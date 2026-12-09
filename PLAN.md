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

- [x] 6.1 Çok dillilik (hreflang, çeviriler, dil bazında feed; sayfa dilinin Typst'e `text(lang:)` olarak verilmesi, böylece tırnak ve tireleme dile uyar; dil bazında menüler — şu an `en` sayfaları da `tr` menüsünü gösteriyor)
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

# Typeset: framework'e geçiş (Faz 12–18)

Karar (sahibi, 09.12.2026): tfw, **Typeset** adıyla, Rust ile yazılmış, Typst ile web sitesi üreten en gelişmiş ve en kapsamlı framework olacak. Depo `efe-clk/typeset` olarak yeniden adlandırıldı; kod ve belgeler henüz `tfw` adını kullanıyor (Faz 12'de değişir).

Sabit sınırlar: yalnızca Linux (x86_64 + ARM64); içerik ve şablon dili Typst, betik dili TypeScript. Kapsam dışı: macOS/Windows, SSR, API route, form arka ucu, kullanıcı hesabı, veritabanı, React/Vue/Svelte'ye özel entegrasyon, in-process eklenti çalışma zamanı, kendi paket yöneticisi. Bu kararlar yalnızca somut, belgelenmiş bir ihtiyaçla geri alınır.

İki temel karar:

- **KR-11 güncellenir, iptal edilmez.** Dışarıdan Rust/WASM kod yükleyen in-process eklenti sistemi yazılmaz (büyük ve kalıcı bakım yükü). Genişletilebilirlik iki hafif yolla sağlanır: (1) dondurulmuş, belgelenmiş **public yüzey** (`@typeset/web`, şablon API'si, `site.toml` şeması, frontmatter, dizin düzeni, çıkış kodları); (2) `site.toml`'daki `[hooks]` ile **dış-komut derleme kancaları** (TypeScript kancaları dahil). "Tek parça program" felsefesi korunur.
- **Gerçek island (SSR + hydration) yazılmaz.** TS/TSX ve npm desteği Faz 9'da tamamlandı; içerik zaten Typst'ten statik HTML olarak geliyor. Üstüne yalnızca bileşen bağlama ergonomisi eklenir (Faz 15).

Her adım bitince mevcut kural geçerlidir: `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` temiz geçer ve küçük bir commit atılır.

## Faz 12 — Ad ve CLI (kimlik)

Framework olarak konumlandırmanın ilk adımı. Ad ve komut yapısı repo, ikili, Docker imajı, kurulum betiği, CI ve her belgeye dokunur; bu yüzden diğer yeni fazlardan **önce** yapılır. Eski adlar bir sürüm boyunca alias olarak kalır, mevcut siteler kırılmaz.

- [x] 12.1 Ad kararı: **Typeset**. Depo `efe-clk/typeset`, ikili `typeset`, Typst paketi `@typeset/web`, imaj `ghcr.io/efe-clk/typeset`. "framework" sözcüğü README ve depo açıklamasında durur, adın içinde değil
- [ ] 12.2 Ad çakışma denetimi: crates.io `typeset`, Typst Universe `typeset`, GitHub org `typeset`, `typeset.dev`; dolu olan varsa yalnızca o alan için alternatif ad alanı (ikili ve repo adı değişmez)
- [ ] 12.3 Crate'ler yeniden adlandırılır: `tfw-html` → `typeset-html`, `tfw-typst` → `typeset-typst`, `tfw-site` → `typeset-site`, `tfw-assets` → `typeset-assets`, `tfw-server` → `typeset-server`, `tfw-cli` → `typeset-cli`; `TfwWorld` → `TypesetWorld`; `tfw_html::guard` → `typeset_html::guard`; `TEST_TFW_CRASH` → `TEST_TYPESET_CRASH`; bütün testler yeşil kalır
- [ ] 12.4 CLI gruplu yapıya taşınır (çıkış kodları 0/1/2/3 ve `--format json` aynen):
  - Yaşam döngüsü (düz): `create <klasör>`, `dev`, `build`, `preview`, `check`
  - İçerik: `new page <yol> [--collection]`, `new collection <yol>`
  - Paket ve tema: `add <npm> [-D]`, `add theme <...>`, `remove <...>`, `upgrade theme <...>`, `install`, `vendor`
  - Bakım: `info`, `doctor`, `clean`
  - Araçlar: `util render <dosya.typ>`, `util highlight-css`
- [ ] 12.5 Yeni komutlar: `preview` (`dist/`'i yerelde sunar; `_redirects.caddy` ve dil klasörüne göre 404 kurallarını uygular, böylece Caddy'siz de yayın hali görülür), `info` (typeset, Typst, `tsc`, `rolldown` sürümleri; hedef; önbellek konumu; `--format json`)
- [ ] 12.6 Geriye uyumluluk (bir minor sürüm boyunca): `tfw` ikilisi `typeset`'e yönlendirir ve bir kez uyarır; eski komut adları (`new`, `new-page`, `render`, `highlight-css`) gizli alias + uyarı; `@tfw/web` içe aktarımı çalışır + uyarı; `TFW_ENV`/`TFW_BASE_URL` okunur, `TYPESET_*` önceliklidir; `.tfw/` önbelleği ilk çalıştırmada `.typeset/`'e taşınır
- [ ] 12.7 CI'dan macOS ve Windows işleri ile `cargo-dist`'in Linux dışı hedefleri kaldırılır (8.5 kararının tamamlanması); hedefler yalnızca `x86_64-unknown-linux-gnu` ve `aarch64-unknown-linux-gnu`
- [ ] 12.8 Altyapı yeni adla: `Dockerfile`, `docker/`, `dist-workspace.toml`, kurulum betikleri, `.github/workflows/`, `deploy/Caddyfile`, `CLAUDE.md`, `docs/`, `examples/showcase` (gömülü `tfw/head.html` → `typeset/head.html`, eski ad bir sürüm alias); `ghcr.io/efe-clk/tfw` son kez mevcut sürümle etiketlenir ve README'de yeni imaja yönlendirilir
- [ ] 12.9 Sürüm 0.5.0 (kırıcı: ad). CHANGELOG'da tek sayfalık geçiş rehberi: ikili adı, imaj adı, `@typeset/web`, ortam değişkenleri, komut adları

**Çıkış kriteri:** Her yerde Typeset adı ve yeni CLI; eski adlar alias olarak çalışıp uyarı veriyor; kurulum betiği ve Docker yeni adla kuruyor; showcase `--strict` temiz; belgeler tutarlı.

## Faz 13 — Genişletme noktaları (kararlı yüzey + kancalar)

Framework'ü statik site üretecinden ayıran şey genişletilebilirliktir. KR-11'in yeni haliyle: in-process eklenti yok; public yüzey dondurulmaya hazırlanır, dış-komut kancaları eklenir.

- [ ] 13.1 Public yüzey envanteri (`docs/reference/surface.md`): `@typeset/web`'in bütün işlevleri, şablon değişkenleri ve minijinja filtreleri (`url`, `asset`, `script`, `date`, `t` …), `site.toml` anahtarları, frontmatter alanları, dizin düzeni (`content/`, `assets/`, `themes/`, `static/`, `i18n/`, `data/`), çıkış kodları, ortam değişkenleri; her satır `kararlı` ya da `iç` işaretli
- [ ] 13.2 Derleme kancaları (`site.toml` `[hooks]`): `pre_build`, `post_build`, isteğe bağlı `post_page`; dış komut olarak çalışır; bağlam ortam değişkenleriyle (`TYPESET_OUT`, `TYPESET_BASE_URL`, `TYPESET_ENV`, değişen dosya listesi dosya yoluyla); kanca hatası = derleme hatası (komut adı ve çıkış koduyla); `--no-hooks` ile atlanır; profil bazında tanımlanabilir; `typeset dev`'de de çalışır
- [ ] 13.3 Kanca çıktıları: kancanın yazdığı dosyalar ara klasörde toplanır, çıktı-çakışma ve bağlantı denetiminden geçirilerek `dist/`'e alınır; kanca sırası deterministik (tekrarlanabilirlik korunur); kanca çökmesi çökme yalıtımı altında
- [ ] 13.4 TypeScript kancaları: `[hooks] post_build = "hooks/istatistik.ts"` biçiminde `.ts` dosyası verilirse Typeset onu kendi `tsc` + `rolldown` hattıyla derler ve çalıştırır (Node.js'siz; çalışma zamanı kararı bu adımda araştırılır ve KR olarak yazılır). Böylece kanca yazmak için yalnızca TypeScript bilmek yeter
- [ ] 13.5 Şablon genişletme kuralları belgelenir: tema/site makroları ve parçaları, kararlı filtre listesi, gömülü parçaların (`typeset/head.html`) ezilme yolu; iç olanlara şablondan erişim uyarı verir
- [ ] 13.6 Belgeler (`docs/extending.md`), showcase'te örnek kanca (derleme sonrası basit istatistik dosyası) ve uçtan uca test

**Çıkış kriteri:** Çekirdeğe dokunmadan, `[hooks]` ile derleme hattına dış bir adım eklenebiliyor ve çıktısı denetimlerden geçiyor; kararlı yüzey listesi hazır.

## Faz 14 — Tema ekosistemi

Şu an tek `default` tema var ve klasör elle kopyalanıyor. Framework'ün tema kurulumu, sürümlemesi ve güncellemesi olmalı.

- [ ] 14.1 Tema paket biçimi: `theme.toml` (ad, sürüm, uyumlu Typeset sürüm aralığı, giriş şablonları, ayar şeması); tema şablon, varlık, TypeScript ve arayüz metni içerebilir
- [ ] 14.2 Tema ayarları: `site.toml` `[theme.options]`; tema `theme.toml`'da şemasını bildirir, Typeset tür denetler, şablonlarda `theme.options` olarak görünür
- [ ] 14.3 `typeset add theme <git-url | yerel yol | arşiv>` ve `typeset create --theme <...>`: tema `.typeset/themes/`'e kurulur; `typeset.lock` kaynağı ve özetini (commit ya da BLAKE3) kaydeder, tekrarlanabilirlik korunur; git yoksa yerel yol ya da arşiv
- [ ] 14.4 `typeset upgrade theme <...>`: değişen şablon ve varlıklar diff olarak gösterilir, site override'ları korunur, onaysız yazılmaz
- [ ] 14.5 Öncelik sırası (site > tema > gömülü varsayılan) belgelenir ve testle sabitlenir; tema sürümü Typeset sürümüyle uyumsuzsa konumlu uyarı
- [ ] 14.6 `default` teması paketlenmiş referans tema olur; farklı görsel dilde ikinci bir tema (belge sitesi için; 18.2 kullanır); ikisi de showcase'te `--strict` temiz
- [ ] 14.7 Belgeler (`docs/themes.md`): tema yazma, yayınlama (git deposu), kurma, güncelleme

**Çıkış kriteri:** İki farklı site aynı çekirdeği farklı tema/sürümle kullanıyor; tema güncellemesi override'ları bozmadan uygulanıyor.

## Faz 15 — Bileşen modeli (TypeScript island ergonomisi)

TypeScript, TSX ve npm (Preact/React/Solid) Faz 9'da tam destekli. Eksik olan tek şey etkileşimli bir bileşeni yer tutucuya bağlamanın ergonomisidir. Gerçek SSR/hydration kapsam dışıdır.

- [ ] 15.1 `@typeset/web` `island(script, props, load)`: Typst tarafında `<div data-island>` yer tutucusu; `props` değeri 9.8'deki `data()` yoluyla `<script type="application/json">` olarak yazılır (CSP uyumlu, çalıştırılan satır içi betik yok)
- [ ] 15.2 Küçük Typeset runtime'ı (< 1 KB, TypeScript): sayfadaki island'ları bulur, ilgili betiğin `init(el, props)` işlevini çağırır; yalnızca island kullanan sayfaya eklenir; mevcut parça ve `modulepreload` hattını kullanır
- [ ] 15.3 Yükleme stratejileri: `load` (hemen), `visible` (IntersectionObserver), `idle` (requestIdleCallback), `media` (ortam sorgusu); `island(...)` argümanı ya da frontmatter ile
- [ ] 15.4 İsteğe bağlı `mount` yardımcıları (`@typeset/web` tür paketi): Preact/React/Solid bileşenini island olarak bağlamak için ince sarmalayıcı; kullanmayan siteye maliyeti sıfır
- [ ] 15.5 Props tür denetimi: betiğin dışa aktardığı `Props` türüne göre Typst'ten gelen değer `typeset check`'te denetlenir (JSON Schema'ya çevirerek); uyumsuzluk dosya ve satırla hata
- [ ] 15.6 Belgeler (`docs/scripts.md`'ye bölüm), showcase'te `visible` ile yüklenen gerçek etkileşimli bileşen, Chromium uçtan uca test

**Çıkış kriteri:** Çekirdeğe dokunmadan, birkaç satırla etkileşimli bir TS/TSX bileşeni sayfaya island olarak bağlanıyor, istenen stratejiyle yükleniyor, props türü denetleniyor.

## Faz 16 — İçerik katmanı (veri ve koleksiyon gücü)

Framework'ler içerik odaklı siteyi yalnızca sayfalardan değil veriden de üretir. Mevcut koleksiyon/taksonomi altyapısının üstüne veri dosyaları ve şemalar eklenir.

- [ ] 16.1 Veri dosyaları: `data/` altındaki TOML/JSON/YAML/CSV → `@typeset/web` `data-file(ad)` ve şablonlarda `data.ad`; bağımlılık kaydına girer (veri değişince ilgili sayfalar yeniden derlenir)
- [ ] 16.2 Koleksiyon şemaları: `site.toml`'da frontmatter alanlarının tür ve zorunluluk kısıtları (`[collections.blog.schema]`); ihlal dosya ve satırla hata; `typeset check` denetler
- [ ] 16.3 Veriden sayfa üretimi: `[pages.from_data]` ile bir veri dosyasının her kaydından sayfa (ör. ürün, ekip üyesi); slug, dil ve sayfalama mevcut kurallarla; şablon seçimi frontmatter'la aynı
- [ ] 16.4 Gelişmiş sorgular: `pages()` için filtre, sıralama ve sınır argümanları; ilgili yazılar (ortak etiket sayısına göre); seriler (`series` frontmatter → önceki/sonraki bağlantıları ve seri sayfası)
- [ ] 16.5 Dil başına menüler: `site.toml` `[menus.<dil>]`; 6.1'deki açık not kapatılır (`en` sayfaları artık `tr` menüsünü göstermez)
- [ ] 16.6 Belgeler (`docs/content.md`, `docs/configuration.md`), showcase örnekleri, `cached_equals_clean.rs`'e yeni değişiklik türleri (veri dosyası, şema, menü)

**Çıkış kriteri:** Veri dosyalarından sayfa üretiliyor; şema ihlalleri konumlu hata; dil başına menüler çalışıyor; artımlı derleme temiz derlemeyle aynı.

## Faz 17 — Kararlılık ve 1.0

Faz 8 ve 11'in denetimleri yeni parçalara uygulanır; public yüzey dondurulur; uyumluluk sözü ve yönetişim yazılır. "Framework" iddiasını asıl taşıyan faz budur.

- [ ] 17.1 Çökme yalıtımı + `proptest`: derleme kancaları, tema kilit dosyası ve `theme.toml`, island runtime ve props, veri dosyaları ve şemalar; `typeset_html::guard` altında, `crash.rs` her birini çökerterek dener
- [ ] 17.2 "`typeset dev` = temiz derleme" testine kancalar, tema değişikliği, island, veri dosyası eklenir; art arda hızlı kaydetme testleri aynı parçalarla
- [ ] 17.3 Public yüzey dondurulur: 13.1 envanteri 1.0 yüzeyi olarak kilitlenir, `iç` olanlar dışa kapatılır; yüzey değişikliğini yakalayan anlık görüntü testi (`@typeset/web` işlev imzaları, `site.toml` şeması, CLI `--help` çıktısı)
- [ ] 17.4 Uyumluluk politikası (SemVer, 1.0+): minor/patch'te kırıcı değişiklik yok; kırıcı = major + geçiş rehberi + en az bir major boyunca eski yol `deprecated` uyarısıyla çalışır; Typst sürüm yükseltmesi minor sayılır ve snapshot testleri yeşil olmadan yayınlanmaz; CHANGELOG bölümleri (Added/Changed/Deprecated/Removed/Fixed) standartlaşır
- [ ] 17.5 Yönetişim: `CONTRIBUTING.md` (Typst sürüm politikası dahil), issue ve PR şablonları, `SECURITY.md`; README'de lisans bölümü `LICENSE-MIT` ve `LICENSE-APACHE`'ye bağlanır, ARCHITECTURE'daki "lisans seçilmedi" notu düzeltilir
- [ ] 17.6 Belge tutarlılığı: `ARCHITECTURE.md` "Taslak (onay bekliyor)" → onaylı; KR-11 yeni haliyle yazılır; depo durumu notu (private/public) düzeltilir; `content.md`'deki `#set text` ve sayfa dili notlarının çelişkileri giderilir; kalan bütün `tfw` geçişleri Typeset olur
- [ ] 17.7 Hız: FOG-2 (1.000 sayfa, kaydet → yenile < 300 ms) kancalar, tema ve island'larla birlikte hâlâ karşılanıyor; 5.000 sayfada ölçülür, sınırlar belgede güncellenir, V-1 varsayımı (~2.000 sayfa) gözden geçirilir
- [ ] 17.8 Sürüm 1.0.0: dondurulmuş yüzey, yazılı uyumluluk politikası, eksiksiz CHANGELOG; GitHub Release ve imaj `:1` etiketiyle

**Çıkış kriteri:** Public yüzey dondurulmuş, uyumluluk politikası yazılı, belgeler tutarlı, 1.0.0 yayında.

## Faz 18 — (İsteğe bağlı) İngilizce belgeler ve belge sitesi

Yalnızca framework dış kullanıcılara açılacaksa gereklidir; kişisel kullanımda gereksiz iş yükü olur. İhtiyaç doğunca başlanır.

- [ ] 18.1 İngilizce belgeler (`docs/en/`): getting-started, content, configuration, templates, deploy, commands, scripts, extending, themes, reference/surface
- [ ] 18.2 Typeset ile üretilmiş belge ve tanıtım sitesi (dogfood), 14.6'daki ikinci tema ile, ayrı depoda; 10.6 ile birleştirilebilir
- [ ] 18.3 Typst Universe'te yardımcı paket gerekip gerekmediğine karar (`@typeset/web` gömülü kalır; yalnızca site dışı Typst kullanımları için ek paket düşünülür)

**Çıkış kriteri:** (Açılırsa) İngilizce belgeler ve canlı belge sitesi yayında.

## Özet sıralama

| Faz | Konu | Zorunlu | Not |
|---|---|---|---|
| 12 | Ad + CLI | Evet | Her şeyden önce; kimlik |
| 13 | Genişletme yüzeyi + kancalar | Evet | KR-11 korunur, in-process eklenti yok |
| 14 | Tema ekosistemi | Evet | Kurulum, kilit, güncelleme |
| 15 | Bileşen/island ergonomisi | Evet | SSR yok; mevcut TS üstüne ince katman |
| 16 | İçerik katmanı | Evet | Veri dosyaları, şema, veriden sayfa, dil başına menü |
| 17 | Kararlılık + 1.0 | Evet | "Framework" iddiasını taşıyan faz |
| 18 | İngilizce belge + belge sitesi | İsteğe bağlı | Dışa açılacaksa |

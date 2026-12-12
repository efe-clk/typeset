# Typeset — Blueprint

- **Durum:** Onaylandı (04.12.2026); uygulama sürüyor
- **Sürüm:** 0.91
- **Tarih:** 12.12.2026
- **Kapsam:** `typeset` aracının tamamı: Typst entegrasyonu, HTML üretimi, site motoru, varlık (asset) hattı, geliştirme sunucusu, dağıtım ve uzun vadeli bakım.
- **Ad değişikliği (Faz 12, 0.5; 0.6):** Proje **Typeset**, program `typeset` oldu; crate'ler `typeset-*`, yerleşik paket `@typeset/web`, önbellek `.typeset/`, ortam değişkenleri `TYPESET_*`, Docker imajı `ghcr.io/efe-clk/typeset`, kurulum klasörü `~/.typeset/bin`. 0.5'te uyarıyla çalışan eski adlar 0.6'da kaldırıldı (sahibin kararı, 11.12.2026); eski ad (`tfw`) yalnızca revizyon geçmişinde ve CHANGELOG'un eski sürümlerinde geçer.

## 1. Özet

`typeset`, Typst (`.typ`) ile yazılmış içerikten semantik, erişilebilir ve hızlı statik web siteleri üreten, Rust ile yazılmış tek dosyalık bir komut satırı aracıdır. Sahibinin bütün sitelerinin ortak altyapısıdır; siteler bu depoda değil, kendi depolarında üretilir (KS-9). Typst'in kararlı çekirdeği (`typst-library`, `typst-eval`, `typst-realize`, `typst-layout`, `typst-svg`) doğrudan kullanılır. Deneysel `typst-html`'in HTML üretimi kullanılmaz (yalnızca `html` modülünün öğe tanımları, KR-1): show/set kuralları uygulanmış içerik, kendi **HTML ara katmanımıza (DOM IR)** çevrilir, bir dönüşüm hattından (pass pipeline) geçer ve minijinja şablonlarıyla sayfaya dönüşür. HTML'de ifade edilemeyen içerik (matematik, çizim) Typst'in kendi layout'uyla SVG'ye çevrilir. Derleme iki geçişli, paralel ve artımlıdır. Geliştirme sunucusu (axum) canlı yenileme ve tarayıcı içi hata ekranı sunar. Çıktı, Caddy ile sunulan sade bir `dist/` klasörüdür.

## 2. Bağlam ve problem

- Typst, LaTeX'e göre çok daha sade ve programlanabilir bir dizgi dilidir, ama resmi HTML çıktısı deneyseldir ve her sürümde değişebilir.
- Mevcut statik site üreticileri (Hugo, Zola, Astro) Markdown merkezlidir. Markdown'da matematik, çapraz referans, dipnot, programlanabilir içerik ve paketler ya hiç yoktur ya da eklentilerle yamalanmıştır.
- Sahibi programlama bilmiyor. İçerik yazmak, yeni sayfa eklemek ve yayınlamak teknik bilgi gerektirmemeli. Araç, hataları anlaşılır biçimde söylemeli.
- Araç birden fazla sitede yıllarca kullanılacak. Typst güncellemeleri siteleri bozmamalı.

## 3. Hedefler ve kapsam dışı

**Hedefler**

- [H-1] Typst ile yazılan her sayfa; temiz, semantik, standartlara uygun HTML5'e dönüşür (gereksiz sarmalayıcı yok, inline stil yok).
- [H-2] Typst'in tüm dil özellikleri çalışır: show/set kuralları, `context`, sayaçlar, çapraz referanslar, Typst Universe paketleri, WASM eklentileri.
- [H-3] Typst sürüm güncellemeleri kontrollü yapılır ve neyin değiştiği testlerle görünür olur. Site içeriği güncellemeden etkilenmez.
- [H-4] Gerçek bir blog/haber sitesinin bütün ihtiyaçları kutudan çıkar: koleksiyonlar, etiketler, sayfalama, RSS/Atom, sitemap, SEO, Open Graph, 404, yönlendirmeler, görsel optimizasyonu, arama, çok dillilik.
- [H-5] Yazarken anında geri bildirim: kaydettikten sonra tarayıcı 300 ms içinde yenilenir, hatalar tarayıcıda dosya ve satır bilgisiyle görünür.
- [H-6] Aynı girdi her zaman bayt bayt aynı çıktıyı üretir (tekrarlanabilir derleme).
- [H-7] Tek komutla Coolify'a (Docker) yayınlanabilir.

**Kapsam dışı**

- WYSIWYG editör, çok kullanıcılı CMS (hesaplar, roller) ve veritabanı. Tek sahibin kullandığı yönetim paneli (`typeset admin`, Faz 19) kapsamdadır: sitenin dosyalarını ve git'i düzenler, yayındaki sitede yoktur (KR-16).
- Sunucu taraflı dinamik özellikler: yorum, form işleme, kullanıcı hesabı. Gerekirse üçüncü parti servisler şablona gömülür.
- Typst'in sayfa düzenini (kenar boşlukları, sütunlar, sayfa numaraları) HTML'de birebir taklit etmek. Görünüm CSS'ten gelir (KR-5).
- İstemci tarafı JavaScript framework'ü (React vb.). Çıktı JavaScript'siz çalışır; JS yalnızca isteğe bağlı özellikler (arama, dev modu) içindir.
- **Eklenti sistemi.** `typeset` tek parça, kapsamlı bir programdır; tüm özellikler içinde hazır gelir ve `site.toml` ile açılıp kapatılır. Dışarıdan kod yükleme (Rust/WASM/script eklentisi) yoktur (KR-11); derleme hattına dış adım yalnızca ayrı süreç olarak çalışan kancalarla eklenir (KR-11 güncellemesi, Faz 13). Typst dilinin kendi `plugin()` özelliği Typst'in parçası olduğu için çalışmaya devam eder.

## 4. Gereksinimler

### 4.1 Fonksiyonel gereksinimler

**İçerik ve dönüşüm**

- [FG-1] `.typ` dosyası; başlık, paragraf, vurgu, liste, tanım listesi, bağlantı, çapraz referans, kod (inline/blok), tablo, figür, görsel, alıntı, dipnot, içindekiler ve yatay çizgi için semantik HTML'e çevrilir (eşleme tablosu §10.5).
- [FG-2] Matematik MathML'e (Core), HTML karşılığı olmayan elemanlar inline SVG'ye çevrilir; MathML'e çevrilemeyen denklem SVG'ye düşer (KR-6).
- [FG-3] Kod blokları CSS sınıflarıyla renklendirilir (inline renk yok). Typst'in desteklediği tüm diller desteklenir.
- [FG-4] Frontmatter `#metadata((...))<frontmatter>` ile okunur. Alanlar: `title`, `date`, `updated`, `summary`, `draft`, `tags`, `categories`, `template`, `slug`, `aliases`, `weight`, `lang`, `translation_key`, `image`, `noindex` ve serbest alanlar.
- [FG-5] Typst tarafından site verisine erişim: bir sayfa, `@typeset/web` sanal paketiyle koleksiyonları listeleyebilir, başka sayfaya güvenli bağlantı verebilir, site ayarlarını okuyabilir (KR-8).
- [FG-6] Kaçış yolları: CSS sınıfı ekleme, ham HTML gömme, belirli bir parçayı zorla SVG yapma (`@typeset/web` üzerinden).

**Site**

- [FG-7] `content/` altındaki klasör yapısı URL yapısını belirler. `index.typ` klasörün sayfasıdır. URL'ler "güzel" biçimdedir (`/haberler/ilk-haber/`).
- [FG-8] Koleksiyonlar: bir klasör `_collection.toml` ile koleksiyon olur; sıralama (tarih/ağırlık/başlık), sayfalama ve liste sayfası otomatik üretilir.
- [FG-9] Taksonomiler: `tags`, `categories` (ve `site.toml`'da tanımlanan diğerleri) için terim sayfaları ve terim listeleri üretilir.
- [FG-10] Taslaklar (`draft: true`) ve ileri tarihli yazılar yalnızca `--drafts` / `--future` ile derlenir.
- [FG-11] `aliases` alanı eski URL'lerden yeniye yönlendirme sayfası üretir (ve Caddy yönlendirme dosyası).
- [FG-12] Şablonlar (minijinja): sayfa bazında şablon seçimi, kalıtım (`extends`), parçalar (`include`), makrolar. Tema klasörü desteği; site dosyaları temayı ezer.
- [FG-13] `static/` olduğu gibi kopyalanır. `assets/` işlenir: CSS küçültülür, dosya adına içerik özeti eklenir (fingerprint), sayfalardaki JPEG/PNG görsellerin küçük kopyaları ve AVIF sürümleri üretilir (KR-12).
- [FG-14] Çıktılar: `sitemap.xml`, `robots.txt`, Atom + RSS 2.0 + JSON Feed, Open Graph ve Twitter kartları, JSON-LD (Article, BreadcrumbList), `404.html`, kanonik URL.
- [FG-15] Çok dillilik: `content/<dil>/…` veya `sayfa.<dil>.typ`, `hreflang` etiketleri, çeviriler arası bağlantı, dil bazında koleksiyon ve feed, arayüz metinleri için `i18n/<dil>.toml`.
- [FG-16] Site içi arama (kesin özellik; zamanlaması önemsiz, KS-7): derleme anında arama indeksi üretilir (Pagefind), JavaScript ile istemci tarafında çalışır.
- [FG-17] Open Graph görselleri bir Typst şablonundan (`og.typ`) otomatik PNG olarak üretilir.
- [FG-18] Her sayfanın PDF sürümü (Typst'in kendi PDF çıktısıyla, `typst-pdf`) üretilir; `site.toml` ile açılıp kapatılır, sayfa frontmatter'daki `pdf` ile ayrıca seçer (kesin özellik, 6.5'te geldi, KS-7). Sayfa, Typeset'in yazdığı küçük bir ana dosyaya `#include` edilir: belge bilgileri sayfadan, `page-link` ve kök bağlantıları tam adrese, düzen `templates/pdf.typ`'nin `template(body)` fonksiyonundan (yoksa `@typeset/web`'in `pdf-template`'i). Çıktı etiketli ve tekrarlanabilir; `.typeset/cache/pdf/`'de saklanır.
- [FG-19] Bağlantı denetimi: iç bağlantılar ve `#etiket` hedefleri derlemede doğrulanır. Kırık bağlantı hata verir. Dış bağlantılar isteğe bağlı denetlenir (`typeset check --external`).

**Araç**

- [FG-20] Komutlar: `typeset create <isim>`, `typeset build`, `typeset dev`, `typeset check`, `typeset new page <yol>`, `typeset clean`, `typeset vendor`, `typeset doctor`; betikler için `typeset install`, `typeset add`, `typeset remove` (9.5).
- [FG-21] `typeset dev`: yerel sunucu, dosya izleme, artımlı yeniden derleme, canlı yenileme, tarayıcıda hata ekranı, son başarılı çıktıyı sunmaya devam etme.
- [FG-22] Hatalar; dosya, satır, sütun, kaynak kesiti ve ipucuyla gösterilir. CI için JSON çıktısı verilebilir (`--format json`).

### 4.2 Fonksiyonel olmayan gereksinimler

| ID | Nitelik | Hedef |
|---|---|---|
| FOG-1 | Soğuk derleme hızı | 200 sayfalık site, 4 çekirdek: < 15 s (tahmin, §12) |
| FOG-2 | Artımlı derleme | Tek sayfa değişikliği → tarayıcı yenilemesi p95 < 300 ms |
| FOG-3 | Bellek | 2.000 sayfalık sitede tepe bellek < 2 GB |
| FOG-4 | Tekrarlanabilirlik | Aynı girdi + aynı `typeset` sürümü → bayt bayt aynı `dist/` (CI'da test edilir) |
| FOG-5 | HTML kalitesi | Her snapshot çıktısı HTML5 ayrıştırıcısından hatasız geçer; inline `style` yok |
| FOG-6 | Erişilebilirlik | WCAG 2.2 AA'ya uygun yapı: `lang`, başlık sırası, görsellerde `alt` (yoksa uyarı), SVG'de `role="img"` + `aria-label` |
| FOG-7 | Performans (ziyaretçi) | Örnek sitede Lighthouse performans ≥ 95, JS'siz çalışır |
| FOG-8 | Güvenlik | Typst kodu proje kökü ve paket önbelleği dışına erişemez; ağ erişimi yalnızca paket indirme |
| FOG-9 | Kararlılık | Typst güncellemesi, snapshot farkları incelenmeden birleştirilemez |
| FOG-10 | Taşınabilirlik | Linux (x86_64, ARM64) için hazır ikili dosya; macOS ve Windows hedef değil (0.53) |
| FOG-11 | Kod kalitesi | `cargo clippy -D warnings` temiz; çekirdek crate'lerde test kapsamı ≥ %80 satır |

## 5. Kısıtlar ve varsayımlar

**Kısıtlar**

- [KS-1] Dil Rust. Typst çekirdeği kullanılır; `typst-html`'den yalnızca `html` modülü ve öğe tanımları (7.7).
- [KS-2] Typst sürümü tam sabitlenir (`=x.y.z`); güncelleme bilinçli ve ayrı bir iştir.
- [KS-3] Proje sahibi programlama bilmiyor; geliştirme tamamen Claude ile yapılır. Belgeler Türkçe, kod İngilizce, dosya adları İngilizce.
- [KS-4] Yayın ortamı Coolify (Docker). Sunucu: Caddy.
- [KS-5] Geliştirme makinesinde 15 GB RAM var ve `/tmp` küçük; derleme çıktıları `/tmp`'ye yazılmaz.
- [KS-6] ~~Kod deposu private'tır ve öyle kalacak.~~ Depo 03.12.2026'dan beri herkese açıktır (CI dakika sınırı yüzünden); hazır programlar ve `typeset` Docker imajı da herkese açık yayınlanır (6.6). Lisans `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`); `default` ve `docs` temaları ile `@typeset/web` paketi dahildir.
- [KS-7] Arama ve PDF kesin özelliklerdir; hangi fazda geleceği önemli değildir.
- [KS-8] Çok dillilik `typeset`'in genel bir özelliğidir; belirli bir sitenin dil kararından bağımsızdır.
- [KS-9] Bu depoda gerçek bir site (ör. romlab.dev) tasarlanmaz veya üretilmez. Yalnızca aracın tüm özelliklerini gösteren genel bir örnek site (`examples/showcase/`) ve onun teması bulunur.
  - 5.7: `examples/showcase/` iki dilli (tr, en) örnek sitedir; her özellik bir sayfadadır (hangi özelliğin nerede olduğu `examples/showcase/README.md`'de). `themes/default/` teması her siteye uyar: açık/koyu şema, WCAG AA karşıtlığı (kod renkleri dahil), Türkçe/İngilizce arayüz metinleri, değiştirilebilir CSS parçaları (`_site.css` boş kanca). `crates/typeset-cli/tests/showcase.rs` siteyi `--strict` ile (hatasız, uyarısız) ve geliştirme profiliyle derler.

**Varsayımlar**

- [V-1] Site başına en fazla ~2.000 sayfa. → 17.7 ölçümü (12.12.2026, release, tema + kanca + island + veri dosyası): 5.000 sayfalık üretilmiş sitede temiz derleme 4,81 s (tepe bellek 1,22 GiB), önbellekli derleme 1,68 s (tepe bellek 460 MiB). FOG-3 (< 2 GB) 5.000 sayfada da rahatlıkla karşılanıyor.
- [V-2] Tek yazar, içerik git'te; yazar dosyaları kendi düzenleyicisiyle ya da yönetim paneliyle (KR-16) düzenler. → Çok yazarlı olursa panele hesaplar ve roller (kapsam dışı) gerekir.
- [V-3] Ziyaretçiler son iki yılın tarayıcılarını kullanır (MathML Core, `loading=lazy`, AVIF desteği var). → Eski tarayıcı gerekirse MathML yerine yalnızca SVG kullanılır.
- [V-4] Derleme ortamında paket indirmek için internet vardır; Docker derlemesi `typeset vendor` ile çevrimdışı da yapılabilir.
- [V-5] Çok dillilik baştan URL tasarımına dahil edilir (KS-8), uygulaması Faz 6'da. → Erken gerekirse Faz 6'dan öne alınır; mimari değişmez.
- [V-6] Bağımlılıkların lisansları (Typst: Apache-2.0) izin verici türdendir; `cargo-deny` denetler. Dağıtılan her arşivde ve imajda lisans bildirimleri vardır: `licenses/THIRD-PARTY.md` (`cargo-about` ile Cargo.lock'tan; CI güncel olduğunu denetler) ve `licenses/FONTS.md` (gömülü fontlar, `typst-assets`'in NOTICE'i).
- [V-7] Kod GitHub'da (`efe-clk/typeset`, herkese açık; eski adı `typst-for-web`) barındırılır; CI GitHub Actions'tır (public depoda dakika sınırı yok, KS-6). Siteler `typeset`'i `ghcr.io/efe-clk/typeset` imajından alır; Coolify'da ek erişim ayarı gerekmez.

## 6. Mimariye genel bakış

Mimari stil: **katmanlı, pipeline biçiminde modüler monolit.** Tek ikili dosya (`typeset`), içeride sınırları net crate'ler. Veri tek yönde akar: kaynak → Typst derleme → HTML IR → dönüşüm geçişleri → şablon → çıktı. Typst'e bağımlı olan **tek** crate `typeset-typst`tir; diğer her şey Typst sürümünden bağımsızdır (KR-1, KR-2).

```mermaid
flowchart TD
    src["content/ · templates/ · assets/ · static/ · site.toml"] --> site["typeset-site<br/>keşif, yönlendirme, orkestrasyon"]
    site --> typ["typeset-typst<br/>World + derleme + dönüştürücü"]
    typ --> ir["typeset-html<br/>DOM IR"]
    typ --> svg["SVG yedeği<br/>typst-layout + typst-svg"]
    svg --> ir
    ir --> passes["Dönüşüm geçişleri<br/>anchor, dipnot, görsel, bağlantı"]
    passes --> tpl["Şablon (minijinja)"]
    site --> idx["Site indeksi<br/>koleksiyon, taksonomi"]
    idx --> typ
    idx --> tpl
    site --> assets["typeset-assets<br/>CSS, görsel, fingerprint"]
    tpl --> out["dist/"]
    assets --> out
    site --> gen["Üreteçler<br/>feed, sitemap, arama, OG"]
    gen --> out
    cache[(".typeset/cache")] <--> site
    cli["typeset-cli"] --> site
    cli --> server["typeset-server<br/>axum, canlı yenileme"]
    server --> site
    cli --> admin["typeset-admin<br/>yönetim paneli"]
    admin --> server
    admin --> site
```

| Katman | Teknoloji ve sürüm | Neden |
|---|---|---|
| Dil | Rust stable (MSRV: Typst'in MSRV'si, şu an 1.89+) | Typst ile aynı dil, tek ikili dosya, bellek güvenliği |
| Typst çekirdeği | `typst-library`, `-syntax`, `-eval`, `-realize`, `-layout`, `-svg`, `-render`, `-pdf`, `-kit` `=0.15.1` | Kararlı çekirdek; `typst-html`'den yalnızca `html` modülü ve öğe tanımları (KR-1, 7.7) |
| Paket indirme | `ureq` 3.x (rustls + gömülü kök sertifikalar) | Sistem OpenSSL'i gerekmez: Docker, macOS, Windows'ta taşınabilir (FOG-10). typst-kit'in OpenSSL'li indiricisi yerine `Downloader` trait'i bununla uygulanır |
| Şablon | `minijinja` 3.x | Jinja2 sözdizimi (yaygın bilgi), saf Rust, Armin Ronacher bakımında, kararlı API |
| Paralellik | `rayon` 1.x | Sayfa başına veri paralelliği, olgun |
| Dev sunucu | `axum` 0.8 + `tokio` 1.x + `notify` 8.x (debouncer) | Tokio ekosistemi fiilî standart; SSE/WebSocket desteği |
| Yönetim paneli | `axum` (API), TypeScript + `preact` (arayüz, kendi rolldown hattımızla), `rustix` (`openat2`) | Dev sunucuyla aynı süreç; dosya erişimini çekirdek sınırlar (KR-16) |
| CLI | `clap` 4.x (derive) | Standart, otomatik yardım ve tamamlama |
| Yapılandırma | `serde` 1 + `toml` | TOML Rust ekosisteminin standardı |
| Highlighting | `syntect` 5.3 + `two-face` 0.4 (temalar) + Typst'in `RAW_SYNTAXES` sözdizimi seti + `typst_syntax::highlight` | Typst ile aynı dil kapsamı ve aynı sürümler, CSS sınıflı çıktı |
| CSS | `lightningcss` | Parcel'in motoru; küçültme, nesting, ön ek. (Sürüm hâlâ `1.0.0-alpha`, R-5) |
| Görsel | `image` 0.25 (+ `ravif` AVIF için, isteğe bağlı) | Saf Rust, olgun |
| Arama | `pagefind` (Rust kütüphanesi olarak) | Statik siteler için kanıtlanmış, JS'siz indeks üretimi |
| Hash | `blake3` 1.x | Hızlı, önbellek anahtarları ve fingerprint için |
| Log | `tracing` 0.1 + `tracing-subscriber` | Yapılandırılmış log, span bazlı süre ölçümü |
| Tanılama | `codespan-reporting` (typst-kit `emit-diagnostics`) | Typst CLI ile aynı hata görünümü |
| Test | `insta` 1.x, `html5ever` (doğrulama), `proptest` | Snapshot, HTML geçerliliği, özellik testleri; hız ölçümü kendi testimizle (`tests/speed.rs`) |
| Yayın | Docker (çok aşamalı) + Caddy 2 | Coolify uyumlu, otomatik HTTPS, sıkıştırma |
| CI/Dağıtım | GitHub Actions + `cargo-dist` + `cargo-deny` | Hazır ikili dosyalar, lisans/güvenlik denetimi |

## 7. Bileşenler

### 7.1 typeset-html (HTML ara katmanı)

- **Sorumluluk:** Typst'ten bağımsız HTML veri modeli (DOM IR), güvenli serileştirme, IR üzerinde çalışan dönüşüm geçişleri (pass) altyapısı.
- **Arayüzler:** `Node` (`Element`, `Text`, `Raw`, `Comment`), `Element { tag, attrs, children }`, `fn serialize(&Node, &SerializeOptions) -> String`, `trait Pass { fn run(&self, doc: &mut Document, cx: &PassContext) }`.
- **İç yapı:** Etiket ve öznitelik adları doğrulanır; metin ve öznitelik değerleri serileştirmede **her zaman** kaçışlanır (escape). XSS ancak açıkça işaretlenmiş `Raw` düğümüyle mümkündür. Void elemanlar (`<img>`, `<br>`) ve boşluk duyarlı elemanlar (`<pre>`) kurallara göre yazılır. Küçültme (5.1c) serileştiricinin değil, bitmiş sayfanın (şablon dahil) işidir: `typeset_html::minify`, `build.minify` açıksa her sayfaya uygulanır. Kurallar: yorumlar silinir; metindeki boşluk dizileri tek boşluk olur; blok ve üst veri etiketlerinin (`p`, `div`, `li`, `head` içeriği, tablo parçaları …) yanındaki yalnızca boşluktan oluşan metin silinir; satır içi öğeler arasındaki boşluk tek boşluk olarak kalır; `pre`, `code`, `textarea`, `script`, `style` içeriği ve etiketlerin içi (öznitelikler) olduğu gibi kalır. Bedel: `display: inline-block` yapılmış bir blok öğesinin yanındaki boşluk (görünür aralık) kaybolur; temalar flex/grid kullanır. Kabul testi: deneme blogunun her sayfası küçültülmüş ve küçültülmemiş hâlde aynı öğe ağacını, öznitelikleri, metni ve `pre`/`code` içeriğini verir (`crates/typeset-site/tests/minify.rs`).
- **Bağımlılıklar:** Yok (yalnızca `ecow` / `serde`).
- **Değiştirilebilirlik:** Çıktı biçimini tek noktada toplar. İleride başka bir çıktı (ör. EPUB/XHTML) yalnızca serileştirici seçeneğidir.

### 7.2 typeset-typst (Typst entegrasyonu)

- **Sorumluluk:** Typst'e dokunan tek crate. `World`, kendi `Routines` tablosu, kendi `Output` tipi ve derleme döngüsü, realize edilmiş Content → DOM IR dönüştürücü, SVG yedeği, kod renklendirme, frontmatter okuma, tanılama, `@typeset/web` sanal paketi.
- **Arayüzler (dışa):**
  ```rust
  pub struct Compiler { /* World, fontlar, paketler */ }
  impl Compiler {
      pub fn compile_page(&self, req: &PageRequest) -> PageResult; // Send + Sync, paralel çağrılabilir
      pub fn render_png(&self, req: &OgRequest) -> Result<Vec<u8>>; // OG görselleri
      pub fn render_pdf(&self, req: &PageRequest) -> Result<Vec<u8>>;
  }
  pub struct PageResult {
      pub body: typeset_html::Document, pub frontmatter: serde_json::Map<String, serde_json::Value>,
      pub toc: Vec<TocEntry>, pub footnotes: Vec<..>, pub assets: Vec<AssetRef>,
      pub links: Vec<LinkRef>, pub deps: Vec<Dependency>, pub diagnostics: Vec<Diagnostic>,
  }
  ```
- **İç yapı:**
  - `world.rs`: `TypesetWorld`. Dosya erişimi proje köküyle sınırlı (`FsRoot`), font deposu (gömülü + `fonts/` + isteğe bağlı sistem), paketler (`typst-kit` Universe + yerel `vendor/` + sanal `@typeset`). Her dosya erişimi `deps` listesine kaydedilir (artımlı derleme için). `today()` = derleme tarihi (`SOURCE_DATE_EPOCH` desteklenir, FOG-4).
  - `routines.rs`: `ROUTINES` (native kurallar: `typst_layout::register` (Paged, SVG yedeği için) + kendi Html kurallarımız).
  - `rules.rs`: Html hedefi için satır içi işaretleme kuralları (aşağıdaki not).
  - `engine.rs`: `WebDocument: Output` (`Target::Html`), stabilize olana dek en fazla 5 tur derleme döngüsü, `ElementIntrospector` tabanlı introspector.
  - `convert/`: Eleman başına bir modül (`heading.rs`, `list.rs`, `table.rs`…). `trait ElementHandler` ile kayıt tablosu; bilinmeyen eleman → SVG yedeği + uyarı.
  - `svg.rs`: `layout_frame` (Target::Paged) → `typst_svg::svg` → `em` birimli boyut, `role="img"`, `aria-label`. Aynı içerik için sonuç önbelleğe alınır.
  - `highlight.rs`, `frontmatter.rs` (Typst `Value` → JSON; `datetime` → ISO 8601), `diag.rs`.
  - `image.rs` (6.3): `Environment::render_og_image`. Şablon aynı derleme döngüsüyle (`compile_impl::<PagedDocument>`, `Target::Paged`) dizilir, ilk sayfası `typst-render` ile PNG'ye çevrilir. Varsayılan sayfa 600 × 315 pt'dir, 2 piksel/pt ile 1200 × 630 piksel olur. Gömülü şablon `@typeset/web` paketinin `og.typ` dosyasıdır.
  - `typeset_pkg/`: `@typeset/web` paketinin Typst kaynakları (`include_str!` ile gömülü), sürümlü.
- **Bağımlılıklar:** `typst-*` (`=0.15.1`; 6.3'ten beri PNG için `typst-render` de), `typeset-html`.
- **Değiştirilebilirlik:** Typst güncellemesi yalnızca bu crate'i etkiler. Dışarıya Typst tipi sızdırılmaz (`PageResult` tamamen kendi tiplerimiz).

### 7.3 typeset-site (site motoru)

- **Sorumluluk:** Yapılandırma, içerik keşfi, URL yönlendirme, site indeksi, iki geçişli derleme orkestrasyonu, dönüşüm geçişlerinin uygulanması, şablon render, üreteçler (feed, sitemap, robots, yönlendirmeler, 404, arama, OG), bağlantı denetimi, artımlı önbellek, çıktı yazımı.
- **Arayüzler:** `Site::load(root, &Options) -> Result<Site>`, `Site::build(&mut self, &BuildOptions) -> BuildReport`, `Site::rebuild(&mut self, changed: &[PathBuf]) -> BuildReport` (dev için).
- **İç yapı:**
  - `config.rs`: `site.toml` şeması, `schema_version`, ortam profilleri (`[env.production]`), öncelik: CLI bayrağı > `TYPESET_*` ortam değişkeni > `site.toml` > varsayılan.
  - `discover.rs`, `route.rs`: Dosya → `PageId` → URL; dil ve slug kuralları; çakışan URL hata verir.
  - `index.rs`: `SiteIndex` (sayfa özetleri, koleksiyonlar, taksonomiler, çeviriler) → `@typeset/web` için JSON parçaları.
  - `build.rs`: İki geçiş (§9.1), `rayon` ile paralel.
  - `passes.rs`, `links.rs` (3.9):
    - Kök göreli yollar: `/` ile başlayan (`//` değil) `href`/`src` değerlerinin önüne `base_url`'in yolu eklenir.
    - Sayfanın kullandığı dosyaların yayın URL'si: proje içindeki yolu, `content/` öneki olmadan (`/content/haberler/foto.jpg` → `/haberler/foto.jpg`, sayfanın yanında). Paket ve üretilmiş dosyalar `/_typeset/...` altında kalır.
      - Her dosya bir kez yayınlanır (`Compilation.assets`).
      - Aynı URL'ye farklı içerikli iki dosya düşerse hata verilir.
    - `page-link` çözümü.
    - İçindekiler (`toc`): `id`'li başlıklardan iç içe liste; `<nav>` içindekiler (outline'ın kendi başlığı) atlanır.
    - Başlık `id`'leri ve dipnotlar dönüştürücüde üretilir. Sayfadaki SVG'lerde tekrar eden tanımlar (içerik özetinden adlandırıldıkları için aynı `id` = aynı tanım) `typeset-typst`'te sayfa sonunda silinir.
    - `rel="noopener"` eklenmez: yalnızca `target="_blank"` ile anlamlıdır ve modern tarayıcılar bunu zaten uygular; `typeset` `target` koymaz.
    - Sonra eklenenler: `srcset` ve görsel varyantları (5.1b), küçültme (`minify`, 5.1c, bitmiş sayfada), kırık iç bağlantı denetimi (3.10).
  - `templates.rs`: minijinja ortamı, tema + site katmanları, filtreler (`date`, `url`, `asset`, `t` (çeviri), `markdownify` yok).
  - `feeds.rs` (5.2): Atom, RSS 2.0 ve JSON Feed; `sitemap.rs` (5.3): `sitemap.xml` ve `robots.txt` (kurallar §10.2'de). Üretilen dosyalar (`GeneratedFile`) sayfalarla birlikte çıktı planına girer. `seo.rs` (5.4): Open Graph, Twitter kartları, JSON-LD; `aliases.rs` (5.5): yönlendirme sayfaları ve `_redirects.caddy`; gömülü `404.html` şablonu (5.5). `search.rs` (6.2): Pagefind arama indeksi. `og.rs` (6.3): Open Graph görselleri. `pdf.rs` (6.5): sayfaların PDF sürümleri; `math.rs` (6.4): matematik fontu ve stili.
  - `cache.rs`: `.typeset/cache/` (§8.2).
- **Bağımlılıklar:** `typeset-typst`, `typeset-html`, `typeset-assets`, `minijinja`, `rayon`.
- **Değiştirilebilirlik:** Geçişler ve üreteçler, kod içinde düzen için trait arkasında durur; bu bir iç yapıdır, dışarıya eklenti arayüzü olarak açılmaz (KR-11). Şablon motoru `trait Renderer` arkasındadır.

### 7.4 typeset-assets (varlık hattı)

- **Sorumluluk:** `assets/` içindeki CSS'i işleme (küçültme, nesting, `@import` birleştirme), görselleri yeniden boyutlandırma ve AVIF üretme, içerik özetli dosya adları (`style.3f9a1c2b7d.css`) ve `asset()` eşleme tablosu.
- **Arayüzler:** `typeset_assets::process(root, dirs, &Options) -> (Assets, Vec<AssetError>)`; `Assets::files` mantıksal yol (`css/style.css`) → `Published { path, data }`. Typst'ten bağımsızdır; hatalar `AssetError { file, position, message }` olarak döner, `typeset-site` bunları konumlu `Diagnostic`'e çevirir.
- **Kurallar (5.1a):**
  - Klasörler sırayla okunur: önce temanın `themes/<tema>/assets/`'i, sonra sitenin `assets/`'i; aynı mantıksal yoldaki dosyada site kazanır.
  - Her dosya `assets/<yol>/<ad>.<10 haneli blake3>.<uzantı>` olarak yayınlanır; HTML ile birlikte `Cache-Control: immutable` ile sunulabilir.
  - Adı `_` ile başlayan dosyalar yalnızca içe aktarılır, yayınlanmaz; gizli dosyalar (`.`) yok sayılır; klasör dışına çıkan sembolik bağlantı hatadır.
  - CSS (`lightningcss`): `@import`'lar mantıksal yollarla çözülüp birleştirilir (site, temanın tek bir parçasını değiştirebilir); hedef tarayıcılar son iki yılınkiler (V-3: Chrome/Edge 120, Firefox 121, Safari 17.2) — gereken önekler eklenir, desteklenmeyen sözdizimi indirgenir; `build.minify` ile küçültülür. Dış `@import`'lar olduğu gibi kalır (birleştirilenlerden önce gelmelidir).
  - CSS içindeki göreli `url()` başka bir varlığa varmalıdır, yoksa konumlu hata; yayınlanan adına, CSS dosyasına göre **göreli** olarak yeniden yazılır (`?sorgu` ve `#parça` korunur). Böylece CSS `base_url`'den bağımsızdır. `data:`, `http(s):`, `/` ile başlayan ve `#` adresleri dokunulmaz.
  - Şablonda `{{ asset("css/style.css") }}` yayın URL'sini (`base_url` yolu dahil) verir; olmayan varlık şablon hatasıdır.
  - Derleme aşaması olarak `--timings`'te "assets" görünür; hatalar derleme hatasıdır, `typeset dev` tarayıcı panelinde gösterir.
- **TypeScript (9.2–9.10, KR-13):**
  - `.ts` dosyaları (`.d.ts` dahil) olduğu gibi yayınlanmaz. Bir giriş dosyası (adı `_` ile başlamayan, `.d.ts` olmayan `.ts`) varsa: bütün `.ts`'ler mantıksal yollarıyla `.typeset/scripts/src/`'e, Typeset'in `tsconfig.json`'u (`strict`, ES2022, `dom`, `moduleResolution: bundler`) yanına yazılır; TypeScript'in kendi `tsc`'si `--pretty false` ile denetleyip `out/`'a derler. Herhangi bir hata varsa betik yayınlanmaz; mesajlar sitenin dosyalarına (`assets/…` ya da `themes/…/assets/…`) satır ve sütunla çevrilir.
  - Bütün giriş dosyaları tek bir `rolldown` çalıştırmasında ES modüllerine birleştirilir (tree-shaking açık), `build.minify` ile küçültülür; her giriş `js/main.ts` mantıksal yoluyla, `assets/js/main.<özet>.js` adıyla yayınlanır. `rolldown` asenkron olduğu için kendi iş parçacığında kendi Tokio çalışma zamanıyla çalışır (`typeset dev`'in çalışma zamanının içinden de çağrılabilsin diye).
  - Parçalar (9.3): birden çok girişin ortak kodu ve `import()` ile yüklenen kod `assets/chunks/<ad>.<özet>.js`'e ayrılır. Özetler `rolldown`'undur ama diğer varlıklarınkiyle aynı biçimde (10 onaltılık hane); parçalar birbirini bu adlarla içe aktardığı için özet Typeset'in `blake3`'üyle sonradan konamaz. Parçalar `Assets::parts`'ta durur (mantıksal yolları yoktur); her girişin çalışmadan önce yüklediği parçalar (dolaylılar dahil, `import()` hariç) `Assets::preload`'da.
  - Şablonda `{{ script("js/main.ts") }}`: her ön yüklenecek parça için `<link rel="modulepreload">`, ardından `<script type="module" src>`. Yalnızca `.ts` için; diğer dosyalar `asset()` ile.
  - Worker'lar: `new URL("./is.ts", import.meta.url)` deseni (Vite'ın ve tarayıcı belgelerinin deseni). `tsc` bu metni değiştirmez; Typeset'in iç `rolldown` eklentisi (`Workers`, kullanıcıya açık bir eklenti sistemi değildir) dizgiyi `out/`'taki derlenmiş dosyaya çevirir, onu ayrı bir giriş olarak paketletir (`emit_chunk`) ve dizginin yerine `import.meta.ROLLUP_FILE_URL_<id>` koyar. Metin taraması `tsc`'nin çıktısında yapılır (`tsc` bu ifadeyi tek biçimde yazar); yalnızca `./` ya da `../` ile başlayan, `.ts` ile biten düz dizgiler. Olmayan dosya, dosyayı adlandıran bir hatadır.
  - JSON ve WebAssembly: `.json` ve `.wasm` dosyaları da `src/`'ye (ve `out/`'a) yazılır. `import veri from "./_veri.json"` (`resolveJsonModule`) veriyi betiğe koyar. Başka her `new URL("./x.wasm", import.meta.url)` `rolldown`'un `resolve_new_url_to_asset` seçeneğiyle dosyayı `chunks/`'a özetli adıyla yayınlar ve URL'si olur. `rewriteRelativeImportExtensions` açık: `import "./x.ts"` de yazılabilir.
  - Etkileşimli parçaların props'u (15.5, `props.rs`): sayfalar işlendikten sonra, her parça için küçük bir dosyayla `tsc -p tsconfig.props.json` (`noEmit`); sonuç `.typeset/cache/scripts/props.json`'da, props ve betikler değişene dek saklanır.
  - `tsc`'nin bulunması ve indirilmesi `typescript.rs`'te (KR-13); aynı süreçte aynı anda tek indirme. Giriş dosyası olmayan site için `tsc` aranmaz, indirilmez.
  - Ayarlar (9.4): sitenin kökündeki `tsconfig.json`'u `tsc` iki kez okur: `--listFilesOnly` yanlışları yerleriyle bildirir (`--showConfig` anlamadığını sessizce atar; "girdi yok", TS18003, sayılmaz), `--showConfig` yorumları ve `extends`'i çözülmüş seçenekleri JSON olarak verir. Typeset bunları kendi varsayılanlarının (`DEFAULTS`) üstüne koyar, dosya düzenini belirleyenleri atar (`DROPPED`: `baseUrl`, `outFile`, `noEmit`, `declaration…`, `sourceMap…` vb.) ya da kendisi koyar (`FORCED`: `module`, `moduleResolution`, `rootDir`, `outDir`, `resolveJsonModule`, `rewriteRelativeImportExtensions`). `jsx: "preserve"`/`"react-native"` hatadır (çıktı `.jsx` olurdu). `paths` hedefleri site köküne göre çözülür; bir varlık klasörünün (temanın ya da sitenin) içindeyse `./src/…` olur, değilse mutlak yol kalır. `tsc` takma adları çıktıda değiştirmediği için aynı `paths`, `out/`'a ve `.js`'e çevrilmiş olarak `tsconfig.bundle.json`'a yazılır ve `rolldown`'a açıkça verilir (`TsConfig::Manual`; kendi aramasıyla `tsconfig.json`'u bulmasın diye).
  - `.tsx` dosyaları `.ts` gibidir; yayın adı `.js`.
  - `import.meta.env` (9.4): değerler `site.toml`'un `[scripts] env`'i (profille değişebilir) ve Typeset'inkiler (`TYPESET_ENV` = profil, `DEV` = profil `development` mi, `BASE_URL` = sitenin yolu, `/` ile biter). `rolldown`'un `define`'ı hem `import.meta.env.AD`'ı hem `import.meta.env`'in tamamını değerle değiştirir; böylece `if (import.meta.env.DEV)` dalları atılır. Türleri `env.d.ts` olarak üretilir (`ImportMetaEnv`). `[scripts] minify` yalnızca betikleri etkiler; yazılmazsa `[build] minify`.
  - npm paketleri (9.5): `tsc` ve `rolldown` paketleri `.typeset/scripts/`'ten yukarı doğru arayarak sitenin `node_modules/`'unda bulur (`.typeset/` sitenin içinde). `rolldown` `Platform::Browser` ile `exports`'un `browser` koşulunu ve `browser` alanını seçer, CommonJS'i ESM'e çevirir. `process.env.NODE_ENV` `define` ile `"production"` (`DEV`'de `"development"`) olur. Paketlerin lisans yorumları koddan atılır (`rolldown`'un varsayılanı); bunun yerine paketlerdeki her modülün paket klasörü (`…/node_modules/<ad>` ya da `@kapsam/ad`) bulunur, adı, sürümü, `license` alanı ve `LICENSE*`/`LICENCE*`/`COPYING*`/`NOTICE*` dosyaları `assets/scripts-licenses.txt`'e yazılır (bir parça olarak, özetsiz kalıcı adla).
  - npm kurucusu (`npm.rs`, 9.5): npm'in kendi kilit dosyası `package-lock.json` (sürüm 3; 2 de okunur) okunur ve yazılır, böylece npm ile Typeset aynı ağacı kurar. Çözme: kökün `dependencies`, `devDependencies`, `optionalDependencies`, `peerDependencies`'i sırayla, sonra her paketin bağımlılıkları genişlik öncelikli; sürüm, eski kilitte olup aralığa uyan, yoksa `latest` uyuyorsa o, yoksa uyan en büyük (`nodejs-semver`, npm'in aralık kuralları). Yerleştirme Node'un arama kuralıyla: bağımlı paketin klasöründen köke doğru ilk görünen aynı adlı paket uyuyorsa kullanılır; uymuyorsa çakışmanın bir altındaki en üst boş yere (gerekirse bağımlının kendi `node_modules/`'una). Peer'ler isteyen paketin yanına (üst klasörüne) konur; isteğe bağlı peer'ler eklenmez. `dev`/`optional` bayrakları sonradan, kökten erişilebilirlikle hesaplanır. `os`/`cpu` kilitte kalır; bu makineye uymayan paket kurulmaz. git, dosya, URL ve `npm:` takma ad bağımlılıkları desteklenmez (açık hata).
  - Tür denetimi (9.6): `Options::type_check` (`TypeCheck::Errors`/`Warnings`/`Off`), `typeset-site` bunu `[scripts] typecheck` (`auto`/`always`/`off`) ve `SiteOptions::dev`'den seçer: `auto` `typeset check`/`build`'de hata, `typeset dev`'de uyarı. `Off`'ta `tsc --noCheck` çalışır. `Warnings`'te `tsc` normal çalışır (hata olsa da yazar, `noEmitOnError` atılmıştır); hata varsa bir kez daha `--noCheck --noEmit` ile çalışır: orada da kalan hatalar (sözdizimi, bulunamayan dosya) hatadır ve hiçbir şey yayınlanmaz, yoksa ilk çalışmanın hataları `Assets::warnings` olur ve betikler paketlenir. Çalışma klasörü mutlak yoldur (göreli `--root`'ta `rolldown` `tsconfig.bundle.json`'u bulamıyordu). Düzenleyiciler için `env.d.ts` her derlemede `.typeset/scripts/`'te durur; `typeset create`'in yazdığı `tsconfig.json` onu `include` eder. Typeset'in Docker imajı `tsc`'yi `/usr/local/share/typeset/typescript/<sürüm>/`'e koyar (`docker/typescript.sh`, sürüm, adres ve özetleri `typescript.rs`'ten okur).
  - `typeset dev` (9.7): `compile` girdilerinin özetini (Typeset ve TypeScript sürümleri, ayarlar, betik dosyaları, çözülmüş iki `tsconfig`, kök ve `node_modules/` kilit dosyaları; `blake3`) çalışma klasörü başına bellekte tutar; özet aynıysa önceki sonuç döner, `tsc` ve `rolldown` çalışmaz (yalnızca site ayarları için iki kısa `tsc` çağrısı kalır). `tsc` çalıştırılamadıysa sonuç saklanmaz. Kaynak haritaları (`Options::scripts_source_maps`, yalnızca `typeset dev`): `tsc --sourceMap --inlineSources`, `TscMaps` eklentisinin `load` kancası her `out/` dosyasını haritasıyla (kaynaklar mutlak yola çevrilmiş) `rolldown`'a verir, `rolldown` zinciri birleştirir ve haritayı betiğin içine yazar (`SourceMapType::Inline`); `sourcemap_path_transform` kaynakları sitedeki adlarıyla yazar (`/assets/js/main.ts`, `/themes/t/assets/…`, `/node_modules/…`). `Workers`'ın `transform`'u değişikliğini `string_wizard` (rolldown'un MagicString'i) ile haritalı yapar; haritasız dönüş zinciri o dosya için koparıyordu. Kilit dosyaları içerikleri değişmedikçe yeniden yazılmaz: her derlemede yazılan `node_modules/.package-lock.json` `typeset dev`'i sonsuz yeniden derlemeye sokuyordu (9.5 hatası).
  - Sayfaya özel betikler (9.8): `@typeset/web`'in `script(path)` ve `data(name, value)`'su `raw-html` gibi etiketli `metadata` işaretleridir (`typeset-script`, `typeset-data`). Dönüştürücü `script`'i yer tutucuya (`<script data-typeset-script="js/x.ts">`, `typeset_typst::SCRIPT_ATTR`), `data`'yı `<script type="application/json" id="typeset-data-<ad>">`'a çevirir: değer frontmatter'ın serbest alanları gibi JSON'a döner (`frontmatter::json`), `<`, `>`, `&` JSON kaçışlarıyla yazılır (betik içinde hiçbir şey çözülmez, `</script>` erken kapatamaz); ad sayfada bir kez. Frontmatter'ın `scripts`'i (metin dizisi) sayfa gövdesinin sonuna yer tutucu ekler. `typeset-site` (`passes::scripts`, `root_relative`'den önce) yer tutucuları yayınlanan betiğe ve parçalarının `modulepreload`'larına çevirir, aynı betiği ikinci kez eklemez, olmayan betiği sayfanın hatası yapar; beslemeler betikleri ve önyüklemeleri atar (`passes::without_scripts`). Betikler veriyi `typeset` modülüyle okur: `TypesetModule` eklentisi `"typeset"`'i sanal modüle (`\0tfw`) çözer; türleri `env.d.ts`'te (`declare module "typeset"`).
  - Güvenlik ve tekrarlanabilirlik (9.9): `[scripts] integrity` (`Options::scripts_integrity`) her giriş betiği ve `.js` parçası için SHA-384'ü (`Assets::integrity`, çıktıdaki yola göre) hesaplatır; şablonun `script()`'i (gizli `__typeset_integrity` değişkeni, adrese göre) ve `passes::scripts` betiğe ve `modulepreload`'lara `integrity` yazar. `import()` parçalarına ve worker'lara SRI verilemez (import map'in `integrity`'si satır içi betik ister, CSP'ye aykırı). Çıktı yoldan bağımsızdır: modül adları `out/`'a göre, kaynak haritası adları siteye göre, lisanslar sıralı; aynı kaynakların iki ayrı klasörde aynı baytları verdiği test edilir. Disk önbelleği: `compile`'ın sonucu `.typeset/cache/scripts/<özet>.json`'da (kod ve parçalar base64) saklanır, yalnızca son sonuç kalır, geçici dosyaya yazılıp yeniden adlandırılır, bozuk dosya ıska sayılır; bellekteki önbellekten sonra bakılır. `--no-cache` kapatır. CSP'de değişiklik gerekmedi: betikler, worker'lar `'self'`, WebAssembly `'wasm-unsafe-eval'` (Pagefind için zaten vardı).
  - Belgeler, örnekler, tarayıcı testi (9.10): kullanıcı belgesi `docs/scripts.md`'de toplandı. Bir sayfada şablonun `script()`'i ile sayfa betiği aynı betiği ya da parçayı isteyebilir; şablondan sonra `passes::dedupe_scripts` işlenmiş HTML'de Typeset'in kendi yazdığı `<script type="module" src>` ve `<link rel="modulepreload">` etiketlerinin tekrarlarını atar (tam metin eşitliği; küçültmeden önce). Showcase'in teması kod kopyalama betiği, "TypeScript betikleri" bölümü `data()` + sayfa betiğiyle grafik taşır. `the_scripts_run_in_a_browser` showcase'i derler, `deploy/Caddyfile`'ın CSP başlığıyla küçük bir HTTP sunucusundan verir ve headless Chromium/Chrome'un `--dump-dom` çıktısında betiklerin çalıştığını denetler; tarayıcı yoksa yalnızca CI'da başarısız olur.
  - Kurulum: her paket `resolved` adresinden indirilir, `integrity` ile (SHA-512; çok eski paketlerde SHA-1) denetlenir ve `~/.cache/typeset/npm/<algoritma>-<özet>.tgz` olarak saklanır. Arşivden yalnızca düz dosyalar ve klasörler, ilk klasör (`package/`) atılarak çıkarılır; bağlantılar ve dışarı çıkan yollar atlanır. Kurulum betikleri hiç çalıştırılmaz. Kurulan, npm gibi `node_modules/.package-lock.json`'a yazılır; yalnızca orada kayıtlı paketler silinir, değişen bir paketin klasörü içindekilerle birlikte yeniden kurulur. İndirmeler `rayon` ile paralel.
  - Ne zaman: `typeset install` / `add` / `remove` çözer ve kilidi yazar; kilit `package.json`'a hâlâ uyuyorsa yalnızca kurar. Bir giriş betiği olan her derleme (`typeset build`, `typeset dev`) önce `prepare` çağırır: kilit dosyasını değiştirmez, `node_modules/`'u ona eşitler; kilit yoksa ya da `package.json`'un bağımlılıkları kilidin kökündekilerle aynı değilse "`typeset install` çalıştırın" hatası. `yarn.lock`, `pnpm-lock.yaml`, `bun.lock(b)` varsa Typeset `node_modules/`'a hiç dokunmaz. Kayıt deposu `https://registry.npmjs.org`, ya da sitenin `.npmrc`'sindeki `registry=`.
  - `.js` dosyaları derlenmez (bilinçli, sahibinin kararı), diğer dosyalar gibi yayınlanır.
- **Görsel varyantları (5.1b, KR-12):**
  - Sayfaların Typst `image()` ile kullandığı JPEG ve PNG'ler için: `[images].widths`'ten görselin kendi genişliğinden küçük her genişlikte orijinal biçimde bir kopya, `avif = true` ise her birinin ve tam genişliğin AVIF'i. SVG, GIF ve WebP olduğu gibi kalır.
  - Adlar: `/haberler/manzara.jpg` → `manzara-480w.jpg`, `manzara-480w.avif`, `manzara-900w.avif`; başka bir dosyayla çakışırsa hata.
  - EXIF yönü uygulanır; varyantlarda meta veri (kamera, GPS) yoktur. Orijinal dosya olduğu gibi yayınlanır.
  - `<img>` → `<picture><source type="image/avif" srcset sizes><img srcset sizes ...></picture>`; `sizes` = `(max-width: Wpx) 100vw, Wpx` (W = görselin genişliği). Yalnızca AVIF varsa `<img>`'de `srcset` olmaz; AVIF kapalıysa `<picture>` olmaz.
  - JPEG kalitesi 82, AVIF hızı 6; her AVIF tek iş parçacığıyla kodlanır (tekrarlanabilirlik). Varyantlar `.typeset/cache/images/`'te girdi + ayar özetiyle saklanır (`--no-cache` kullanmaz); `--timings`'te "images" aşaması.
  - Okunamayan görsel uyarıdır; varyantsız yayınlanır.
- **İç yapı:** Görsel işleme pahalı olduğu için sonuçlar `blake3(girdi + ayarlar)` anahtarıyla önbelleğe alınır.
- **Bağımlılıklar:** `lightningcss`, `image`, `ravif` (özellik bayrağı), `blake3`; TypeScript için `rolldown`, `rolldown_common`, `anyhow` (eklentinin hata türü), `nodejs-semver` (npm sürüm aralıkları), `sha1` ve `base64` (npm özetleri), `tokio`, `ureq`, `flate2`, `tar`, `sha2`, `dirs`.
- **Değiştirilebilirlik:** Ağır bağımlılıklar bu crate'te izole; CSS motoru değişirse yalnızca burası etkilenir.

### 7.5 typeset-server (geliştirme sunucusu)

- **Sorumluluk:** `typeset dev`: HTTP sunucusu, dosya izleme, değişiklikte `Site::rebuild`, canlı yenileme (Server-Sent Events), hata ekranı.
- **İç yapı (4.2):**
  - **Bellekten sunum:** Site bellekte derlenir (`Site::build`) ve oradan sunulur; diske bir şey yazılmaz.
  - **Adres:** Sunucu önce dinlemeye başlar, sonra site `base_url` = sunucunun adresi olacak şekilde derlenir; böylece bütün bağlantılar yerelde çalışır. `--base-url` reddedilir.
  - **Profil:** Varsayılan profil `development`'tır (taslaklar ve ileri tarihli yazılar profil ya da `--drafts`/`--future` ile görünür).
  - **İzleme:** `notify-debouncer-full` site klasörünü izler. 100 ms içindeki değişiklikler birlikte işlenir. Çıktı klasörü, `target/`, `node_modules/` ve gizli klasörler (`.git`, `.typeset`) yok sayılır. İzleme ilk derlemeden önce başlar (19.1): o sürerken yapılan değişiklik kaçmaz. Derleme sürerken gelen değişiklikler bir sonraki derlemede toplanır.
  - **Derleme:** Ayrı bir thread'de çalışır; her değişiklikte site yeniden yüklenir (`site.toml` ve şablon değişiklikleri de geçerli olur).
  - **Yenileme:** Başarılı derleme sunulan siteyi değiştirir ve `/__typeset/events` (SSE) üzerinden `reload` olayı gönderilir. HTML yanıtlarına bunu dinleyen küçük bir script eklenir (yalnızca dev). Her olayın verisi vardır (`data: reload`): tarayıcılar verisiz olayı yok sayar; 10.4'e kadar olay verisiz gidiyordu ve tarayıcı kendiliğinden yenilenmiyordu (testler akışı doğrudan okuduğu için görmemişti; test yardımcısı artık veri ister).
  - **Yalnızca stil (10.4):** Değişen dosyaların hepsi `.css` ise ve yeni çıktı sunulandan yalnızca CSS dosyalarında ve sayfaların bunları yükleyen `<link>` etiketlerinde ayrılıyorsa (`styles_only`; arama dosyaları sayılmaz, önceki derleme hatalıysa yine `reload`), `css` olayı gönderilir. Script sayfanın yeni hâlini çeker, `link[rel~=stylesheet]` etiketlerini sırayla karşılaştırır, değişenin yenisini eskisinin yanına ekler ve yeni yüklenince eskisini kaldırır (sayfa stilsiz görünmez). Adı değişmeyen kendi dosyaları (`static/`) `?typeset=` ekiyle yeniden çekilir; sayı tutmazsa ya da bir şey ters giderse sayfa yenilenir. Sayfalar zaten önbellekten gelir; kaydırma yeri ve sayfadaki durum korunur.
  - **Yalnızca etkileşimli parçalar (15.7):** Değişen dosyaların hepsi `assets/` altındaysa ve çıktılar yalnızca derlenmiş betiklerde, stillerde ve sayfalardaki `data-island` adreslerinin özetinde ayrılıyorsa (`islands_only`) `islands` olayı gönderilir. `live.js` sayfanın yeni hâlinden yeni betik adlarını alır; değişen parçaları söker (`signal` + temizleme), ilk HTML'lerini geri koyar ve yeni betikle başlatır. Çalışma zamanı bunun için `typeset:dev` olayını dinler. Temizlenemeyen parça ve yeniden tanımlanan özel öğe sayfayı yeniler. Bileşen stilleri bileşen başına tek `CSSStyleSheet`'tedir, yerinde değişir.
  - **Hata:** Hatalı derlemede son başarılı sürüm sunulmaya devam eder, hatalar terminalde gösterilir. Hiç başarılı derleme yoksa 503 sayfası sunulur; o da düzelince yenilenir.
  - **İstekler:** `/x` → `/x/` yönlendirilir (301), bilinmeyen adres 404'tür; sitenin 404 sayfası varsa (adresin dil klasöründeki `en/404.html`, yoksa `404.html`) o, 404 durumuyla gösterilir. Yanıtlar `Cache-Control: no-store` ile gönderilir.
  - **Bellek:** Typst önbelleği her derlemeden sonra `comemo::evict(10)` ile sınırlanır.
  - **Açılış (19.1):** `DevServer::bind` dinlemeye başlar (adres belli olur), `run` derler ve sunar. `run`'a verilen ikinci uygulama (`Companion`, yönetim paneli) kendi adresinde, ilk derleme beklenmeden sunulur. Ctrl+C sunucuyu hemen kapatır; açık sekmelerin olay bağlantısı beklenmez.
  - **Hata ekranı (4.3):**
    - Hatalı derlemede `/__typeset/events` üzerinden `errors` olayı gider: dosya, satır, sütun, kod satırı, uzunluk, ipuçları (JSON). Hata varken bağlanan tarayıcı da önce bunu alır.
    - İstemci betiği (`crates/typeset-server/src/client/live.js`) hataları sayfanın üstünde bir panelde gösterir.
      - Panel Shadow DOM içindedir, sitenin CSS'inden etkilenmez.
      - Metinler `textContent` ile yazılır (HTML olarak yorumlanmaz).
      - `role="alertdialog"` taşır ve kapatılabilir.
    - Başarılı derleme `reload` gönderir; sayfa yenilenince panel kapanır. `site.toml` gibi yükleme hataları da aynı panelde gösterilir.
  - **Sonra gelecekler:**
    - Yalnızca etkilenen sayfaları derleme (4.4).
    - CSS değişikliğinde yalnızca stilin yenilenmesi (varlık hattıyla, Faz 5).
- **Bağımlılıklar:** `axum`, `tokio`, `notify-debouncer-full`, `typeset-site`.
- **Değiştirilebilirlik:** Tokio yalnızca bu crate'te ve `typeset-admin`'de; derleme yolu senkron kalır.

### 7.6 typeset-cli

- **Sorumluluk:** Komut satırı ayrıştırma, log/tanılama biçimi, çıkış kodları, `typeset create` iskeletleri (gömülü şablon site).
- **Çıkış kodları:** `0` başarılı, `1` derleme hatası (`--strict` ile uyarı da), `2` yapılandırma/kullanım hatası. Kırık dış bağlantılar (`typeset check --external`) uyarıdır; ayrı bir çıkış kodu yoktur.
- **Bağımlılıklar:** `clap`, `tracing-subscriber`, diğer tüm crate'ler.

### 7.7 @typeset/web (Typst tarafı API)

- **Sorumluluk:** Yazarın Typst içinden siteyle konuşması (FG-5, FG-6). `World` tarafından sanal olarak sunulan, sürümlü bir Typst paketi: `#import "@typeset/web:0.1.0": *`.
- **Örnek API:**
  ```typst
  #import "@typeset/web:0.1.0": site, page, pages, collection, page-link, class, raw-html, as-svg
  #for p in collection("haberler").slice(0, 5) [
    - #page-link(p.path)[#p.title] (#p.date)
  ]
  #class("uyari")[Bu bir uyarı kutusudur.]          // <div class="uyari">
  #class("rozet", inline: true)[yeni]                // <span class="rozet">
  #raw-html("<iframe src=...></iframe>")             // denetlenmeden, açıkça
  #as-svg(alt: "Akış şeması")[#diagram(...)]         // zorla SVG
  ```
- **Veri API'si (3.4):**
  - `site`: `site.toml`'dan `title`, `author`, `base_url`, `default_lang`, `languages`, `menus`, `extra`. `title` ve `menus` sayfanın dilindekilerdir (`[lang.<kod>]`, 6.1c).
  - `pages()`: Bütün sayfalar, URL sırasıyla. Alanlar: `path`, `url`, `lang`, `title`, `date`, `updated`, `summary`, `draft`, `noindex`, `weight`, `translation_key`, `translations`, `authors`, `terms` (taksonomi başına), `frontmatter`.
    - `translations` (6.1): sayfanın diğer dillerdeki karşılıkları (`lang`, `url`, `title`), `site.toml`'daki `languages` sırasıyla; sayfanın kendisi dahil değildir.
    - `authors`: sayfanın frontmatter'daki `author`'ı, yoksa `site.toml`'daki `author` (tek elemanlı), o da yoksa boş dizi. Üretilen sayfalarda (liste, terim) site yazarıdır.
    - `path` site köküne göredir ve `/` ile başlar (`/content/haberler/ilk.typ`); doğrudan `page-link`'e verilebilir.
    - `url` bağlantıya hazırdır. Typst'te sitedeki yoldur (`/haberler/ilk/`): `base_url`'in yolunu sayfanın bütün bağlantıları gibi `passes::root_relative` ekler (16.5'e kadar iki kez ekleniyordu). Şablonlarda yolu içerir (`/blog/haberler/ilk/`).
    - `date` ve `updated` Typst `datetime` değeridir (`.display()` ile biçimlenir).
    - `reading_time` (16.4): dakika. Site verisini okuyan sayfalarda Typst tarafında `none`, şablonda dolu (aşağıda).
    - Sorgular (16.4): `pages(collection:, lang:, taxonomy:, term:, where:, sort:, limit:, offset:)` ve `group-by(sayfalar, neye)` yalnızca `lib.typ`'dedir; sıralama ham JSON üzerinde yapılır (saatli ve saatsiz tarihler Typst'te karşılaştırılamaz), metinler dilin alfabe sırasındadır (§10.2, koleksiyon sıralaması). Şablondaki karşılıkları `queries.rs`'tedir: `pages` hem liste hem işlev olan bir minijinja nesnesi, `group_by` bir filtre. `tests/relations.rs` ikisini aynı sorgularla karşılaştırır. `data/index.json`'daki `complete`, geçiş 1'de `false`'tur: eksik veride "böyle bir alan yok" hatası verilmez.
  - `page()`: Sayfanın kendisi, `pages()` öğeleriyle aynı biçimde; ayrıca `word_count` ve ilişkiler.
  - **İlişkiler (16.4, `relations.rs`):** `related`, `series`, `previous`/`next`, `backlinks`. Dizinden, koleksiyonlardan, taksonomilerden ve sayfaların bağlantılarından bir kez hesaplanır, dizindeki konumlar olarak tutulur; `page()` (`data.rs`) ve şablon (`render.rs`) aynı sonucu kullanır.
    - Yalnızca `page` üzerindedir, `pages()` öğelerinde yoktur: dizin büyümez ve bir sayfanın metni değişince dizini okuyan sayfalar yeniden derlenmez. Aynı nedenle `word_count` da yalnızca `page`'dedir; dakika olan `reading_time` nadiren değiştiği için dizindedir.
    - Site verisini okuyan sayfanın metni ancak geçiş 2'den sonra kesindir ve geçiş 2'nin verisine bağlıdır. Bu döngüyü kırmak için o sayfaların bağlantıları `backlinks`'e girmez (Typst'te de şablonda da), `reading_time`'ları geçiş 2'nin verisinde `none`'dur. Geçiş 1'in geçici metninden alınsaydı sonuç önbellekli ve temiz derlemede farklı olurdu.
  - **Menüler (16.5, `menus.rs`):** `site.toml` öğeleri ile sayfaların `menu` alanı, dil ve ad başına bir kez birleştirilir. Sıra: `weight`, sonra elle yazılanlar, sonra sayfalar (başlık, yol). `parent`, menüdeki bir öğenin adresidir; bulunmayan ya da döngü kuran `parent` hatadır, elle de yazılmış sayfa uyarıdır.
    - Şablonda `site.menus` birleşmiş menüdür; `current`/`active` her sayfa için hesaplanır, birleşmiş menüler paylaşılan girdilerin özetine girer.
    - Typst'te `site` sayfaların frontmatter'ına bağlı olamaz (içe aktarılınca okunur), bu yüzden `site.menus` yalnızca `site.toml`'dur; birleşmiş menüyü `menu()` `data/index.json`'dan verir ve `active`'i kendisi hesaplar. `page.json`'a konmaz: yoksa her menü değişikliği bütün paylaşım görsellerini yeniden çizdirirdi.
  - `page-link(yol)[metin]`: Kaynak dosyaya bağlantı verir.
    - Yol sayfanın klasörüne göredir (`"ilk.typ"`, `"../hakkinda.typ"`). `/` ile başlıyorsa site köküne göredir. `#parça` alabilir.
    - Önce `<a href="typeset-page:...">` olur; derleme sonunda site motoru bunu hedefin son URL'sine çevirir (hedefin `slug`'ı da hesaba katılır).
    - Olmayan sayfaya bağlantı hata verir. Metin verilmezse yol gösterilir.
  - `terms(taksonomi, lang: auto)`: Taksonominin terimleri (`name`, `slug`, `url`, `pages`), sayfanın dilinde. Bilinmeyen taksonomi hata verir.
  - `site.taxonomies`: Tanımlı taksonomilerin adları.
  - `collection(ad, lang: auto)`: Koleksiyonun sıralı sayfaları (`pages()` öğeleri), sayfanın dilinde. Bilinmeyen ad hata verir ve var olanları listeler.
  - `data-file(ad)` (16.1): `data/` içindeki veri dosyası, uzantısız yoluyla. Paket, sanal `data/files.json`'dan (ad → uzantı) biçimi öğrenir ve `data/files/<ad>.<uzantı>`'yı Typst'in kendi `toml`/`json`/`yaml`/`csv` işleviyle okur; `World` bu yolu sitenin ya da temanın gerçek dosyasına çevirir. Yeniden derleme geçişi gerektirmez. Dosyanın şeması varsa (16.2) okunan, denetlenmiş değerden üretilen JSON'dır (§10 "İçerik şemaları").
- **İki geçiş:**
  - Geçiş 1'de veri geçicidir: indeks bütün sayfaların yolunu, dilini ve `slug` öncesi URL'sini içerir, frontmatter alanları `none`'dır.
  - Yalnızca `page()` ya da `pages()` çağıran sayfalar (Typst tarafında hangi veri dosyasının okunduğu izlenir) geçiş 2'de, geçiş 1'den kurulan indeksle yeniden derlenir. `site`, `class` gibi araçlar yeniden derleme gerektirmez.
  - Geçiş 1'de veri eksik olduğu için hata veren bir sayfa (ör. henüz `none` olan bir `date`'i biçimleyen) geçiş 2'de yeniden denenir. Orada derlenirse geçiş 2'nin indeksinde eksik kalmıştır: geçiş 3, indeksi okuyan sayfaları bu sayfayı da içeren indeksle bir kez daha derler. Frontmatter site verisine bağlı olamadığı için geçiş 3'ün indeksi kesindir; geçiş 3 yalnızca böyle bir sayfa varsa çalışır.
  - Böyle bir sayfanın yalnızca başı, frontmatter'ının sonuna kadar, geçiş 1'de yeniden derlenir (16.6, `compile_frontmatter`): sayfa geçiş 2'de kendi tarihini, serisini ve etiketlerini dolu görür ve indekste yer alır, geçiş 3 gerekmez. Frontmatter'ı başka yerde çıkan sayfada (ör. içerilen dosyada) eski yol geçerlidir.
  - Frontmatter'ı iki geçiş arasında değişen sayfa hata verir (frontmatter site verisini kullanamaz, döngü olur).
- **İç yapı:** Veriler paketin sanal JSON dosyalarından okunur (`data/site.json`, `data/page.json`, `data/index.json`; sayfaya göre değişen bu dosyalar paket önbelleğine girmez). İşaretleme (sınıf, ham HTML, SVG zorlama), Typst'in kararlı **etiket (label)** mekanizmasıyla yapılır: `[#block(body)#label("typeset-class:uyari")]`. Dönüştürücü bu etiketleri tanır. Typst'in iç API'sine dokunmaz.
  - Paket dosyaları `crates/typeset-typst/src/typeset_pkg/` altında, ikili dosyaya gömülüdür. `@typeset` ad alanı ayrılmıştır: diskte ya da internette aranmaz, `vendor/` ile ezilemez.
  - Ayrılmış etiketler:
    - `typeset-class:<sınıflar>`: `block` → `<div class>`, `box` → `<span class>`.
    - `typeset-raw-html`: gövdedeki `metadata` metni olduğu gibi HTML'e yazılır.
    - `typeset-svg` / `typeset-svg:<alt>`: gövde SVG olur. Blok ise `<div class="frame">` içine konur. Erişilebilirlik etiketi `alt`'tır, yoksa gövdenin düz metni kullanılır.
  - Her işaret `inline: true` ile satır içinde kullanılabilir. PDF çıktısında işaretlerin içerik dışında bir etkisi yoktur.
  - `raw-html` için uyarı verilmez. Verilseydi uyarı yazarın satırını değil, paketin içini gösterirdi. Ayrıca `raw-html` yazarın açık bir tercihidir.
- **Değiştirilebilirlik:** Paket sürümlüdür; yeni sürüm eklenince eski sürümler sunulmaya devam eder (geriye uyumluluk).

### 7.8 typeset-admin (yönetim paneli)

- **Sorumluluk:** `typeset admin`: sitenin dosyalarını tarayıcıdan düzenleyen panel (KR-16). `typeset-server`'ın yanında, aynı süreçte çalışır: tek izleyici, tek derleme. `typeset build` bu crate'i kullanmaz; yayındaki sitede panel yoktur.
- **Parçalar:**
  - `access.rs`: kim kullanabilir. Bağlantıdaki anahtar oturum başlatır; her istekte `Host`, API'de `Sec-Fetch-Site`, değiştiren istekte `Origin` ve belirteç denetlenir. Panelin adresi bir değerdir (`http://127.0.0.1:1112`); sunucu kipinde (19.12) `https://…` olur, denetimler değişmez.
  - `files.rs`: dosyalar. Yol önce metin olarak denetlenir (`SitePath`: göreli, `..` yok, kapalı klasör yok), sonra çekirdek sitenin klasörünün dışına çıkmayı ve sembolik bağları reddeder (`openat2`, `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS`; Linux 5.6+). Dosya, açıldığı sürümün özetiyle (BLAKE3) kaydedilir; diskteki sürüm başkaysa yazılmaz ve diskteki döner. Yazma geçici dosya (`.typeset-…`, izleyici görmez) ve yeniden adlandırmadır; yeni dosya var olanın yerine geçemez (`RENAME_NOREPLACE`).
  - `panel.rs`: son derlemenin durumu; sunucunun olaylarından (`Event`) beslenir ve açık panellere SSE ile iletilir: `build`, `changed` (dosya yolları, derleme başlamadan).
  - `api.rs`: `/api/v1/…` (JSON). **İç** bir API'dir: yalnızca aynı sürümle gelen arayüz kullanır, açık yüzeye (13.1) girmez. Hatalar `{ "error": { "code", "message" } }`; arayüz her kodun kendi dilindeki karşılığını bilir.
  - `ui.rs`, `ui/`, `bundle/`: arayüz. `ui/` TypeScript + Preact'tir; `typeset-assets`'in hattı (tsc + rolldown + lightningcss) onu `bundle/`'a derler, `build.rs` `bundle/`'ı programa gömer. Derlenmiş paket depodadır: Typeset'i derlemek TypeScript ve npm istemez. `tests/bundle.rs` paketin kaynaklarıyla aynı olduğunu her CI'da denetler (`UPDATE_BUNDLE=1` yeniler).
- **Bağımlılıklar:** `typeset-server`, `typeset-site`, `axum`, `rustix`.

## 8. Veri

### 8.1 Veri modeli

Doğruluk kaynağı (source of truth): git'teki proje dosyaları. `dist/` ve `.typeset/cache/` türetilmiş veridir, silinebilir.

```mermaid
erDiagram
    SITE ||--o{ PAGE : contains
    SITE ||--o{ COLLECTION : defines
    SITE ||--o{ TAXONOMY : defines
    COLLECTION ||--o{ PAGE : groups
    TAXONOMY ||--o{ TERM : has
    TERM }o--o{ PAGE : tags
    PAGE ||--o{ PAGE : translation_of
    PAGE ||--o{ ASSET : references
    PAGE ||--o{ ALIAS : redirects_from
```

| Varlık | Temel alanlar |
|---|---|
| `Page` | `id` (kaynak yolu), `url`, `lang`, `kind` (page/list/term), `frontmatter`, `title`, `date`, `updated`, `summary`, `draft`, `weight`, `template`, `toc`, `word_count`, `reading_time`, `translations`, `body_html` |
| `Collection` | `name`, `path`, `sort_by`, `paginate`, `template`, `feed: bool`, `pages` |
| `Taxonomy` / `Term` | `name`, `slug`, `pages`, `feed: bool` |
| `Asset` | `logical_path`, `published_path`, `hash`, `variants` (boyut/biçim) |
| `CacheEntry` (`cache.rs`) | `format`, ortam parmak izi, kaynak yolu, `site` özeti (okunduysa), `dependencies` [(diskteki yol, BLAKE3)], gövde DOM'u, dosyalar, frontmatter (JSON), uyarılar |

### 8.2 Depolama ve yaşam döngüsü

- **Kaynak:** Proje klasörü (git).
- **Çıktı:** `dist/`. Her derlemede atomik olarak yazılır: önce `dist.tmp/`, sonra yer değiştirme. Yarım kalmış bir derleme yayınlanmaz.
- **Önbellek (4.4):**
  - **Yer ve biçim:** `.typeset/cache/pages/` (gitignore'da). Sayfa başına bir kayıt; `postcard` ile kodlanır. Dosya adı kaynak yolunun özetidir.
  - **Bağımlılık kaydı:** `typeset-typst` derleme sırasında sayfanın okuduğu her dosyayı (kaynak, görsel, paket dosyası) diskteki yolu ve içeriğin BLAKE3 özetiyle kaydeder. Gömülü `@typeset` paketi programın parçasıdır, kaydedilmez.
  - **Kayıt kullanılma koşulları:**
    - Ortam parmak izi aynı olmalıdır: `typeset` sürümü, çalıştırılabilir dosyanın boyutu ve değişme zamanı (yeniden derlenen `typeset` eski kayıtları kullanmaz), font klasörlerindeki dosyalar, sistem fontu seçeneği ve paket klasörleri.
    - Kaydedilen her dosyanın içeriği aynı olmalıdır (her dosya derleme başına bir kez özetlenir).
    - Sayfa `site` verisini okuduysa, o veri de aynı olmalıdır. Böylece `site.toml` değişince yalnızca `site`'ı okuyan sayfalar yeniden derlenir.
    - Sayfa `data-file()` kullandıysa (16.1) okuduğu veri dosyaları sıradan bağımlılıktır; ayrıca veri dosyalarının listesi (ad, uzantı, yol) aynı olmalıdır. Böylece sitenin, temanınkinin yerine geçen yeni bir dosyası da fark edilir.
    - Sayfa başka sayfaların verisini okuduysa (`page()`, `pages()`, `collection()`, `terms()`; 10.3), kayıt okuduğu verinin (sayfanın kendi verisi ve bütün sayfaların dizini) özetini tutar. 1. geçişte veri henüz kesin olmadığından kayıt geçici olarak kullanılır; 2. geçişte kesin veriyle denetlenir, özet tutmazsa sayfa yeniden derlenir. Böylece bir yazının yalnızca metni değişince dizin aynı kalır ve dizini okuyan sayfalar da önbellekten gelir; bir başlık ya da tarih değişince yeniden derlenirler.
  - **Hiç kaydedilmeyenler:**
    - Bugünün tarihini soran sayfalar.
    - Hata veren sayfalar.
  - **Bozuk kayıt:** Bozuk ya da eski kayıt sessizce yok sayılır ve sayfa yeniden derlenir; yazma hataları da derlemeyi etkilemez. Kayıtlar yan dosyaya yazılıp yeniden adlandırılır.
  - **Open Graph görselleri (6.3):** `.typeset/cache/og/`. Anahtar şablonun yolu, dil, sayfanın verisi (`page()`) ve dilin `site` verisinin özetidir. Kayıt, şablonun okuduğu dosyaları ve (`pages()` okuduysa) bütün sayfaların verisinin özetini tutar; geçerlilik sayfa kayıtlarındaki gibi denetlenir. Sayfa verisi değişince anahtar da değiştiği için, her derleme o derlemede kullanılmayan görsel kayıtlarını siler. Bugünün tarihini soran şablonun görseli kaydedilmez.
  - **Kullanım:** `typeset build`, `typeset check` ve `typeset dev` önbelleği kullanır; `--no-cache` kapatır. Özette önbellekten gelen sayfa sayısı gösterilir. Önbellek bir derlemeyi hızlandırabilir, asla değiştiremez (4.5'te test edilir).
- **Paketler:** typst-kit önbelleği (`~/.cache/typst/packages`) veya `vendor/packages/` (`typeset vendor` ile, çevrimdışı/Docker için).
- **Şema sürümleme:** `site.toml` içinde `schema_version = 1`. Kırıcı değişiklikte `typeset migrate` dosyayı yeni şemaya çevirir. `@typeset/web` paketi semver ile sürümlenir.

## 9. Temel akışlar

### 9.1 Tam derleme (`typeset build`)

İki geçiş, çünkü bazı sayfalar (ana sayfa, liste sayfaları) diğer sayfaların bilgisine ihtiyaç duyar:

1. **Keşif:** `site.toml` okunur, `content/` taranır, her dosyaya URL atanır.
2. **Geçiş 1 (paralel):** Tüm sayfalar derlenir. `@typeset/web` site indeksi bu geçişte "boş" sunulur ve hangi sayfaların indekse eriştiği kaydedilir.
3. **İndeks:** Frontmatter'lardan koleksiyonlar, taksonomiler ve çeviriler oluşturulur.
4. **Geçiş 2 (paralel):** Yalnızca indeksi okuyan sayfalar gerçek indeksle yeniden derlenir. Frontmatter'ı indekse bağlı olan sayfa hata verir (döngü).
5. **Geçişler:** IR üzerinde anchor, dipnot, görsel, bağlantı geçişleri çalışır; kırık iç bağlantılar toplanır.
6. **Şablon:** Her sayfa minijinja ile render edilir; liste/terim/sayfalama sayfaları üretilir.
7. **Üreteçler:** Feed, sitemap, robots, yönlendirmeler, 404, arama indeksi, OG görselleri.
8. **Yazım:** `dist.tmp/` → `dist/` atomik değişim; rapor (süreler, uyarılar).

```mermaid
sequenceDiagram
    participant C as typeset-cli
    participant S as typeset-site
    participant T as typeset-typst
    participant A as typeset-assets
    participant D as dist
    C->>S: build(options)
    S->>S: site.toml + content/ keşfi
    par Geçiş 1
        S->>T: compile_page (boş indeks)
        T-->>S: PageResult + indeks kullanımı
    end
    S->>S: SiteIndex oluştur
    par Geçiş 2 (yalnız indeks kullananlar)
        S->>T: compile_page (gerçek indeks)
        T-->>S: PageResult
    end
    S->>A: assets/ işle
    A-->>S: AssetManifest
    S->>S: IR geçişleri + şablon + üreteçler
    S->>D: dist.tmp → dist (atomik)
    S-->>C: BuildReport (hatalar, uyarılar, süreler)
```

**İskelet ve yeni sayfa** (4.1, `crates/typeset-cli/src/new.rs`):

- **`typeset create`** (12.4):
  - Boş ya da olmayan bir klasöre gömülü iskeleti yazar: `site.toml` (başlık klasör adından, `[env.development]` taslakları gösterir), ana sayfa, hakkında sayfası, bir yazı koleksiyonu ve ilk yazısı, `.gitignore` (`dist/`, `.typeset/`).
  - Şablon kopyalanmaz; gömülü şablonlar kullanılır.
  - `--lang tr` Türkçe, diğer diller İngilizce örnek metin verir.
  - İskelet hatasız ve uyarısız derlenir (test edilir).
- **`typeset new page yol`** (12.4):
  - `content/yol.typ` dosyasını oluşturur. Başlık dosya adından gelir (`-`/`_` → boşluk; büyük harfe çevrilmez, çünkü bu dile bağlıdır). Tarih bugündür (UTC, `SOURCE_DATE_EPOCH`). `draft: true`'dur.
  - `typeset new page yol` sayfanın koleksiyonunun şeması varsa zorunlu alanları da yazar (16.2).
  - `typeset new collection yol` `_collection.toml` ve listeleyen bir `index.typ` oluşturur.
  - Var olan dosyanın üzerine yazmaz; `content/` dışına çıkan yolu reddeder.
- Tema kurulumu: `typeset create --theme` ve `typeset theme add` ([docs/themes.md](themes.md)).

**Çıktı** (3.10, `output.rs`):

- **Dosya yerleşimi:**
  - `/haberler/ilk/` adresindeki sayfa `haberler/ilk/index.html` olarak yazılır.
  - Sayfaların kullandığı dosyalar URL'lerine yazılır.
  - `static/` olduğu gibi kopyalanır; `.well-known/` gibi gizli klasörler dahildir. Sembolik bağlantılar `static/` dışına çıkamaz.
  - Aynı yola iki çıktı düşerse hata verilir (ör. `content/hakkinda.typ` ile `static/hakkinda/index.html`).
- **Bağlantı denetimi:**
  - Bitmiş HTML (şablonlar dahil) gerçek bir HTML ayrıştırıcısıyla (`scraper`/html5ever) okunur.
  - Denetlenen öğeler: `a`, `area`, `link`, `img`, `script`, `source`, `iframe`, `video`, `audio`, `track`. Her iç bağlantı bir çıktıya, `#parça` da hedef sayfadaki bir `id`'ye varmalıdır.
  - `/x/`, `/x/index.html` ve `/x` aynı sayfa sayılır; yüzde kodlaması (`%E6…`) çözülür.
  - Başka sunuculara ve `base_url` yolunun dışına giden http(s) bağlantıları derlemede denetlenmez, yalnızca toplanır (`Build::external_links`, `#parça` atılmış hâlde).
  - Aynı kırık hedef bir kez raporlanır; onu kullanan ilk üç sayfa ve kalan sayı gösterilir.
  - `typeset check` de bu denetimi yapar.
- **Erişilebilirlik denetimi** (`crates/typeset-site/src/a11y.rs`, her derlemede, aynı ayrıştırmayla):
  - `<html lang>` yok ya da boş; `alt` özniteliği olmayan `img` (boş `alt` süs görseli sayılır, geçerlidir); başlık seviyesi atlaması (`h2` → `h4`; `role="heading" aria-level` dahil); metni, `aria-label`'ı, `title`'ı ya da `alt`'lı görseli olmayan bağlantı.
  - Uyarıdır, hata değildir (`--strict` ile başarısız sayılır). Aynı sorun bir kez, onu taşıyan sayfalarla raporlanır.
  - Typst `image()`'ından gelen `alt`'sız görseller derlemede kaynak konumuyla zaten uyarıldığından burada tekrar raporlanmaz.
- **Dış bağlantı denetimi** (`typeset check --external`, `crates/typeset-site/src/external.rs`):
  - Her dış bağlantı bir kez, 8 eşzamanlı istekle, 10 sn zaman aşımıyla sorulur: önce `HEAD`, başarısızsa `GET`; yönlendirmeler izlenir.
  - 400 ve üstü ya da ulaşılamayan sunucu uyarıdır. 401, 403 ve 429 genellikle "robot istemiyorum" anlamına geldiği için raporlanmaz.
  - Çalışan bağlantılar `.typeset/cache/links.json`'da bir gün hatırlanır; kırık ve belirsiz olanlar her seferinde yeniden sorulur. `--no-cache` hafızayı kullanmaz.
  - `--offline` ile birlikte kullanılamaz. User-Agent `typeset-link-check/<sürüm>`'dür; kullanıcıya dair bilgi gönderilmez.
- **Yazma:**
  - Herhangi bir hata varsa hiçbir şey yazılmaz.
  - Yoksa çıktı önce yandaki `.<ad>.tmp/` klasörüne yazılır, sonra eski klasörle yer değiştirir (`.<ad>.old/` üzerinden); eski çıktı ancak yeni çıktı tamamen yazıldıktan sonra silinir.
- **Çıktı klasörünün güvenliği:**
  - Sitenin klasörü, onu içeren bir klasör ya da kaynak klasörlerinden biri (`content`, `static`, `templates`, `themes`, `assets`, `fonts`, `vendor`, `i18n`, `data`) reddedilir.
  - Site dışında, içi dolu bir klasör de reddedilir.

**Sayfa bilgileri** (3.3): Frontmatter'ın tanınan alanları `PageMeta` olarak okunur. Frontmatter'daki `lang`, sayfanın klasöründen ya da dosya adından gelen dille aynı olmalıdır; dil yalnızca yoldan belirlenir. `site.toml`'daki özel taksonomilerin alanları (ör. `series`) metin ya da metin dizisi olmalıdır. Site indeksi her sayfanın URL'sini, dilini, tanınan alanlarını ve bütün frontmatter'ını URL sırasıyla tutar. Derleme sonucu, iş parçacığı sayısından bağımsız olarak aynıdır.

**Hata durumları:** Bir sayfada Typst hatası → o sayfa atlanmaz, derleme sonunda tüm hatalar birlikte raporlanır ve çıkış kodu `1` olur; `dist/` değiştirilmez. Paket indirilemezse → açık hata ("paket indirilemedi, internet veya `typeset vendor`"). Görsel işlenemezse → orijinal dosya kopyalanır, uyarı verilir.

### 9.2 Geliştirme döngüsü (`typeset dev`)

```mermaid
sequenceDiagram
    participant E as Editör
    participant W as Dosya izleyici
    participant S as typeset-site
    participant V as typeset-server
    participant B as Tarayıcı
    E->>W: sayfa.typ kaydedildi
    W->>S: rebuild([sayfa.typ]) (100 ms debounce)
    S->>S: etkilenen sayfaları bul (deps + index_deps)
    S->>S: yalnız onları derle ve yaz
    alt başarılı
        S-->>V: değişen URL'ler
        V-->>B: SSE "reload"
    else hata
        S-->>V: tanılama
        V-->>B: SSE "error" (hata ekranı)
    end
```

**Bellekte tutulanlar (10.3):** `typeset dev` her değişiklikte siteyi yine baştan yükler ve derler; ama işin büyüğü tekrarlanmaz:

- Sayfalar disk önbelleğinden gelir (dizini okuyan sayfalar da, §8.2); Typst'in `comemo` önbelleği süreç boyunca yaşar.
- **Şablon sonuçları (`typeset_site::reuse::Reuse`):** Sunucu bir `Reuse` tutar ve her derlemeye verir. Her çıktı URL'sinin HTML'i, onu üreten girdilerin BLAKE3 özetiyle saklanır: ayarlar, bütün şablonların metni ve dil sözlükleri (`Templates::fingerprint`), bütün sayfa girdilerinin özeti, `site`, `assets`, `preload`, `integrity`, şablon adı, sayfanın listeleri ve sayfanın kendi bağlamı. Özet aynıysa şablon, betik tekilleştirme ve küçültme çalışmaz. Koleksiyon, taksonomi ve terim listeleri derleme başına bir kez şablon değerine çevrilir ve özetlenir. Saklananlar yalnızca son derlemenin sayfalarıdır. `typeset build` `Reuse` kullanmaz.
- Sayfa başına işler (betikler, köke göre URL'ler, bağlantılar, içindekiler, beslemeler, bağlantı denetimi, site dizininin JSON'u) paralel yapılır; sayfaların HTML'i (`Arc<str>`) çıktıya ve arama dizinine kopyalanmadan geçer.

Ölçüm (1000 yazılık site, `tests/speed.rs`): kaydetme→yenileme p95 0,97 s'den (8.4) 0,22 s'ye indi; yeniden derleme yaklaşık 90 ms, kalanı 100 ms debounce.

**Hata durumları:** Derleme hatasında sunucu son başarılı sürümü sunmaya devam eder, tarayıcıda hata ekranı gösterilir; düzeltilince ekran kendiliğinden kapanır. İzleyici olay kaçırırsa (ör. git checkout) → tam yeniden tarama.

**Tema (14.7):** Site klasörünün tamamı izlendiği için tema dosyaları (bağlanmış klasörler dahil) da izlenir; tema klasörünün gizli dosyaları (`themes/<ad>/.git/`) yok sayılır. `site.toml` ya da `theme.toml` değişip çıktı yalnızca CSS'te farklıysa `css` olayı gider (karar dosya adına değil, iki çıktının karşılaştırmasına dayanır). Değişen bir ayar yalnızca `site`'ı okuyan sayfaları yeniden derler: sayfa önbelleği `site`'ın özetini yalnızca onu okuyan sayfanın kaydında tutar. Yükleme hataları (`LoadError::diagnostics`) dosya, satır ve satırın metniyle hata ekranına gider.

### 9.3 Tek sayfanın Typst derlemesi

1. `TypesetWorld` bu sayfa için `main` dosyasını ayarlar (fontlar ve paketler paylaşılır, `comemo` önbelleği sayfalar arasında ortaktır).
2. `typst_eval::eval` → `Content`.
3. Döngü (≤ 5 tur): `realize(Document)` → dönüştürücü IR üretir ve `TagElem`'leri introspector'a besler → introspector stabil mi kontrol edilir.
4. Frontmatter `query_label(<frontmatter>)` ile okunur; içindekiler başlıklardan, dipnotlar introspector'dan alınır.
5. Dosya erişimleri `deps` olarak döner.

## 10. Arayüzler ve API'ler

### 10.1 CLI

```text
typeset create <klasör> [--lang tr]     Yeni site iskeleti (Türkçe ya da İngilizce örnek metinler)
typeset build [--root] [--env] [--drafts] [--future] [--base-url <url>] [--out dist] [--offline] [--no-cache] [-j N] [--strict] [--timings] [--format human|json]
typeset dev [--port 1111] [--host 127.0.0.1] [--open] [--root] [--env] [--drafts] [--future] [--offline] [-j N]
typeset admin [--port 1112] [--site-port 1111] [--no-open] [dev ile aynı seçenekler, --host hariç]   Yönetim paneli (KR-16, §7.8); Faz 19 bitene kadar --help'te gizli
typeset check [build ile aynı seçenekler, --out hariç] [--external]   Bütün sayfaları derler, bağlantıları ve erişilebilirliği denetler, yazmaz
typeset new page <yol> [--root]         Frontmatter'lı yeni sayfa (taslak)
typeset new collection <yol> [--root]   Yeni koleksiyon (_collection.toml + listeleyen index.typ)
typeset util render <dosya.typ> [--root] [--offline]   Tek dosyanın HTML gövdesini yazar (hata ayıklama)
typeset util highlight-css [--list] [--light <şema>] [--dark <şema>] [--light-only]   Kod renklendirme CSS'i
typeset vendor [--root] [--env] [--offline] [-j N]   Sayfaların kullandığı paketleri vendor/packages/'a kopyalar (gerekirse indirir)
typeset install [--root] [--offline]    package.json'daki npm paketlerini kurar, package-lock.json'u yazar (9.5, Node.js'siz)
typeset add <paket>… [-D] [--root]      Paketleri package.json'a ekler ve kurar
typeset remove <paket>… [--root]        Paketleri package.json'dan ve node_modules/'dan çıkarır
typeset clean [--root] [--out dist]     dist/ (ve yarım kalmış derlemenin artıklarını) ve .typeset/ siler; yalnızca site klasörünün içindekileri
typeset preview [--root] [--out dist] [--port 1111] [--host 127.0.0.1] [--open]   dist/'i Caddy gibi sunar: _redirects.caddy 301'leri, dil klasörüne göre 404, klasöre / yönlendirmesi (12.5, typeset-server/src/preview.rs)
typeset info [--format human|json]      Sürümler (Typeset, Typst, TypeScript, rolldown), hedef, önbellek klasörleri (12.5)
typeset doctor [--root] [--env] [--out dist]   Sayfaları derlemeden denetler: site.toml, içerik, şablonlar, çıktı klasörü, fontlar, paket klasörleri, önbellek
```

`typeset vendor` (5.6, `crates/typeset-site/src/vendor.rs`):

- Bütün sayfaları önbelleksiz derler (taslaklar ve ileri tarihliler dahil; önbellekten gelen sayfa paket açmaz). Typst'in o sırada açtığı her paket, başka paketlerin içe aktardıkları da, kullanılmış sayılır. `@typeset` paketleri gömülüdür, kopyalanmaz.
- Her paket Typst'in onu bulduğu yerden (indirme önbelleği, kullanıcının `@local` paketleri; `--offline` değilse eksikler Typst Universe'ten indirilir) `vendor/packages/<ad alanı>/<ad>/<sürüm>/`'e kopyalanır. Kopya önce geçici bir kardeş klasöre yazılır, sonra yeniden adlandırılır; yarım kalan kopya ortada kalmaz.
- `vendor/`'da zaten olan paketlere dokunulmaz; hiçbir şey silinmez. Hiçbir sayfanın kullanmadığı vendor paketleri raporlanır ("elle silebilirsiniz").
- Derleme hataları raporlanır (çıkış kodu 1), ama o ana kadar bulunan paketler yine kopyalanır. Böylece Docker derlemesi `--offline` ile ağsız çalışır (`vendor/packages` paket aramasında ilk sıradadır).

Ortak raporlama seçenekleri (`build` ve `check`):

- `--strict`: uyarılar da derlemeyi başarısız sayar (CI için).
- `--timings`: aşama süreleri (yükleme, derleme 1. ve 2. geçiş, dizin ve bağlantılar, şablonlar, çıktı planı, yazma) ve en yavaş 10 sayfa.
- `--format json`: stdout'a tek satır JSON: `status` (`ok`, `failed`, `setup-error`), `pages`, `cached`, `excluded` (`path`, `reason`), `errors` ve `warnings` (`severity`, `message`, `hints`, `location`: `file`, `line`, `column`, `line_text`, `length`), `build`'de `output` (`dir`, `files`), `--timings` ile `timings` (`total_ms`, `phases`, `pages`). Bu biçimde stderr'e bir şey yazılmaz.

### 10.2 `site.toml`

```toml
schema_version = 1
title = "Showcase"
author = "Ad Soyad"           # isteğe bağlı; beslemelerde yazar
base_url = "https://example.com"
default_lang = "tr"
languages = ["tr", "en"]      # tek dilli sitede yazılmaz
theme = "default"             # isteğe bağlı, themes/default

[menu]
main = [
  { title = "Haberler", url = "/haberler/" },
  { title = "Hakkında", url = "/hakkinda/" },
]

[lang.en]                     # bir dile özel ayarlar (6.1c)
title = "Showcase EN"
menu.main = [{ title = "News", url = "/en/news/" }]

[taxonomies]
tags = { feed = true }

[build]
minify = true
pdf = false
search = true
og_images = false
drafts = false
future = false
sitemap = true                # sitemap.xml
robots = true                 # robots.txt (static/robots.txt yoksa)
not_found = true              # gömülü 404.html (content/404.typ ya da static/404.html yoksa)

[images]                      # sayfalardaki JPEG/PNG görseller (KR-12)
widths = [480, 800, 1200, 1600, 2000]
avif = true
quality = 70                  # AVIF kalitesi, 1–100

[feeds]                       # feed = true olan koleksiyon ve taksonomiler için
formats = ["atom", "rss", "json"]
limit = 20                    # beslemedeki en yeni sayfa sayısı

[seo]                         # bağlantı önizlemeleri (isteğe bağlı)
image = "/images/kart.png"    # kendi image'ı olmayan sayfaların görseli
twitter = "@hesap"            # sitenin X hesabı

[extra]                       # şablonlar için serbest değerler
author = "..."

[env.development]
base_url = "http://localhost:1111"
```

Kurallar (`crates/typeset-site/src/config.rs`):

- **Zorunlu alanlar:** `schema_version`, `title`, `base_url`. Dosya profiller olmadan da tek başına geçerli olmalıdır; profiller yalnızca üzerine yazar.
- **`base_url`:** Mutlak bir `http(s)` adresi olmalıdır. Sorgu (`?`) ya da `#` içeremez. Sonuna `/` kendiliğinden eklenir.
- **Diller:**
  - `default_lang` için varsayılan `en`'dir.
  - `languages` boşsa `[default_lang]` sayılır. Doluysa `default_lang`'ı içermelidir.
  - Dil kodları `tr`, `en-US` biçimindedir.
  - `[lang.<kod>]` (6.1c): bir dilin kendi `title`'ı ve menüleri (`menu.<ad>`). Kod `languages`'ta olmalıdır; `title` boş olamaz. Dilin menüsü yalnızca aynı adlı menünün yerine geçer; dilin tanımlamadığı menüler `[menu]`'den gelir. O dildeki sayfalarda `site.title` ve `site.menus` (Typst'te ve şablonlarda), besleme başlıkları, Open Graph `og:site_name`, JSON-LD ve sayfa yolundaki (breadcrumb) site adı bunları kullanır.
- **`theme`:** `themes/` altında bir klasör adıdır (harf, rakam, `-`, `_`).
- **Menü:** Her bağlantı (`[lang.<kod>]` menüleri dahil) `/` ile başlar ya da mutlak bir URL'dir.
- **Taksonomiler:** `[taxonomies]` yoksa `tags` ve `categories` vardır. Varsa yalnızca orada yazılanlar vardır. Her taksonomi `feed` ve `paginate` (terim sayfaları için, en az 1) alabilir: `tags = { paginate = 20 }`.
- **`[build]`:** Varsayılanlar: `minify = true`, `pdf = false`, `search = true`, `og_images = false`, `drafts = false`, `future = false`, `sitemap = true`, `robots = true`, `not_found = true`.
- **`[images]`:** `widths` 16–8192 piksel arasıdır (sıralanır, tekrarlar atılır); `quality` 1–100'dür.
- **`author`:** İsteğe bağlıdır, boş olamaz. Kendi `author`'ı olmayan sayfaların yazarıdır. Yoksa yazar gereken yerlerde (beslemeler, Open Graph, JSON-LD) site başlığı yazılır.
- **`[feeds]`:** `formats` `atom`, `rss`, `json`'dan en az birini içerir (varsayılan üçü de); `limit` en az 1'dir (varsayılan 20).
- **`[extra]`:** Serbest değerlerdir; şablonlara JSON olarak geçer.
- **Profiller:**
  - Profil adı şu sırayla belirlenir: `--env` seçeneği, `TYPESET_ENV` ortam değişkeni, komutun varsayılanı (`typeset build` → `production`, `typeset dev` → `development`).
  - `production` ve `development` `typeset`'in kendi profilleridir: `site.toml`'da yazılı olmaları gerekmez, yazılı değillerse `--env`/`TYPESET_ENV` ile seçildiklerinde de hata vermez, üzerine bir şey yazmazlar (5.8; Dockerfile `--env production` kullanır). Açıkça seçilen başka bir profil yoksa hata verilir.
  - Profil, tabloları anahtar anahtar birleştirir: `[env.development] build = { drafts = true }` dosyadaki öteki `[build]` ayarlarını silmez.
  - Profil `schema_version` ve `env` alanlarını değiştiremez.
  - Seçilmemiş profiller de her derlemede denetlenir.
- **Ortam değişkenleri:**
  - `TYPESET_<ANAHTAR>` biçimindedir; tablo düzeyleri `__` ile ayrılır: `TYPESET_BASE_URL`, `TYPESET_BUILD__MINIFY=false`.
  - Değer TOML değeri olarak okunur (`true`, `3`, `["a"]`). Okunamazsa düz metin sayılır.
  - `TYPESET_ENV` ayrılmıştır.
- **Öncelik:** komut satırı > ortam değişkeni > profil > `site.toml` > varsayılan.
- **Hatalar:**
  - Bilinmeyen anahtar hata verir.
  - Hata kaynağını adlandırır: `site.toml:7:1`, `[env.staging] in site.toml`, `environment variable TYPESET_X` ya da `option --x`.

**Çeviriler** (6.1, `translations.rs`):

- Aynı `translation_key`'i taşıyan sayfalar birbirinin çevirisidir (`hakkinda.typ` ↔ `en/about.typ`).
- `translation_key`'i olmayan sayfa, dil klasörü ve dil eki çıkarıldıktan sonra kaynak yolu aynı olan sayfalarla eşleşir: `content/x.typ`, `content/en/x.typ` ve `content/x.de.typ` aynı sayfadır.
- Bir dilde aynı `translation_key`'i taşıyan iki sayfa hatadır.
- `noindex`'li ya da kanonik adresi başka yeri gösteren çeviri `hreflang`'e girmez, ama `page.translations`'ta görünür (dil seçici için).
- **Typst'te sayfanın dili** (6.1b): Sayfanın dili `text.lang` ve `text.region`'ın varsayılanıdır (`en-GB` → `lang: "en"`, `region: "GB"`; Typst'in tanımadığı parçalar, ör. yazı sistemi, atlanır). Böylece akıllı tırnaklar (`de`: „…“) ve dile bağlı öteki kurallar sayfanın diline uyar. Sayfadaki `#set text(lang: …)` bunu ezer. Siteden bağımsız `typeset util render` Typst'in varsayılanını (`en`) kullanır.

**İçerik klasörü ve URL'ler** (`discover.rs`, `route.rs`):

- **Sayfalar:**
  - `content/` altındaki her `.typ` dosyası bir sayfadır. `index.typ` bulunduğu klasörün sayfasıdır.
  - Adı `_` ile başlayan dosya ve klasörler (`_lib.typ`, `_partials/`) ve gizli dosyalar (`.x`) sayfa değildir; yardımcı olarak `import` edilebilirler.
  - `_collection.toml` klasörü koleksiyon yapar.
  - Öteki dosyalar (görsel vb.) sayfa değildir; bir sayfa kullandığında yayınlanır.
- **URL'ler:**
  - Klasör ve dosya adları başlık `id`'leriyle aynı kuralla URL parçasına çevrilir (`typeset_html::slug`): `Ünlü Yazılar/İlk.typ` → `/unlu-yazilar/ilk/`.
  - Harf ya da rakam içermeyen ad hata verir.
  - URL'ler `base_url`'e göredir; her zaman `/` ile başlar ve biter: `content/index.typ` → `/`, `content/haberler/index.typ` → `/haberler/`, `content/haberler/ilk.typ` → `/haberler/ilk/`.
- **Çok dilli site** (`languages` birden fazlaysa):
  - Dil, üst düzey dil klasöründen (`content/en/…`) ya da dosya adı ekinden (`hakkinda.en.typ`) gelir. İkisi çelişirse hata verilir.
  - Ne klasör ne ek varsa sayfa varsayılan dildedir.
  - Varsayılan dil kökte durur, diğer diller `/en/…` önekini alır.
  - Tek dilli sitede bu kurallar uygulanmaz (`en/x.en.typ` → `/en/x-en/`).
- **`slug`:**
  - Frontmatter'daki `slug` dosyanın URL parçasının yerine geçer.
  - Zaten URL'ye uygun olmalıdır. Uygun değilse hata, uygun biçimi önerir (`Not OK` → `not-ok`).
  - `index.typ` içinde kullanılamaz; klasörün adı değiştirilmelidir.
- **404 sayfası (5.5):** `content/404.typ` → `/404.html`, dil klasöründe `content/en/404.typ` → `/en/404.html` (sunucuların bilinmeyen adreste gösterdiği dosya). Bu sayfada `slug` hatadır; sayfa her zaman `noindex`'tir, site haritasına, koleksiyona ve JSON-LD'ye girmez.
  - Bir dilin 404 sayfası yoksa (`content/404.typ`, `content/en/404.typ`), `static/`'te de yoksa (`static/404.html`, `static/en/404.html`) ve `[build] not_found` açıksa gömülü `404.html` şablonuyla o dilde bir sayfa üretilir (6.1d): başlık ve metin `not_found.title`, `not_found.text`, `not_found.home` sözcüklerinden; dilin ana sayfasına bağlantı. Typeset'in bu sözcükleri olmayan dillerde İngilizcesi kullanılır; site kendi `i18n/<dil>.toml`'unda verebilir.
  - Sayfa her adreste gösterileceği için bağlantıları kök göreli olmalıdır; Typeset'in ürettiği bütün bağlantılar zaten öyledir.
- **Çakışma:** Aynı URL'yi alan sayfalar hata verir; hepsi listelenir (ör. `haberler.typ` ile `haberler/index.typ`, `a b.typ` ile `a-b.typ`).
- **Klasör tarama:**
  - Klasörler ad sırasıyla okunur; sonuç her makinede aynıdır.
  - Sembolik bağlantılar izlenir, ama `content/` dışına çıkamaz. Döngüler hata verir.
  - Bütün sorunlar tek seferde raporlanır.

`content/haberler/_collection.toml`:

```toml
title = "Haberler"   # üretilen liste sayfasının başlığı (isteğe bağlı)
sort_by = "date"     # date | weight | title (varsayılan date)
order = "desc"       # varsayılan: tarihte desc, diğerlerinde asc
paginate = 10        # isteğe bağlı; en az 1
template = "collection.html"
feed = true
```

Koleksiyon kuralları (`collections.rs`):

- **Üyelik:**
  - Bir sayfa, kendisini içeren en yakın koleksiyon klasörüne aittir; alt klasörler de dahildir.
  - İç içe koleksiyonda sayfa iç koleksiyona aittir.
  - Klasörün `index.typ`'si üye değil, koleksiyonun liste sayfasıdır. `index.typ` yoksa liste sayfası üretilir.
- **Ad:** Koleksiyonun adı, klasörün URL'deki yoludur: `haberler`, `blog/notlar`.
- **Diller:**
  - Koleksiyon her dil için ayrıdır.
  - `content/haberler/_collection.toml` bütün dillere uygulanır. Dil klasöründeki (`content/en/haberler/_collection.toml`) yalnızca o dile uygulanır ve önceliklidir.
  - Varsayılan dil dışındaki bir dilde ne üye ne liste sayfası varsa o dilde koleksiyon oluşmaz.
- **Sıralama:**
  - Tarih ya da başlığı olmayan sayfalar her iki sırada da sona düşer. Başlıklar dilin alfabe sırasındadır, büyük/küçük harf fark etmez (aşağıda).
  - Eşitlikte önce başlık, sonra kaynak yolu belirler; sıra her zaman aynıdır.
  - Alfabe sırası (`typeset-typst`'teki `Collation`): Unicode'un sıralama kuralları ve CLDR'nin dile özel ekleri (`icu_collator`; Typst kaynakçayı onunla sıraladığı için zaten ağaçtadır). Harf ve aksan sayılır, büyük/küçük harf sayılmaz. Kod noktası sırası Ç, İ, Ö, Ş, Ü'yü Z'den sonraya koyar. Aynı sıra koleksiyonlarda, menülerde, şablonlardaki `sections`'ta ve iki taraftaki `pages(sort)`'ta kullanılır. Typst'in bunu yapan bir işlevi yoktur; `lib.typ` için kütüphaneye `typeset-sort-key(metin, dil)` eklenir (açık yüzeyde değildir).
- **Sayfalama:**
  - İlk liste sayfası koleksiyonun URL'sindedir, sonrakiler `<url>page/2/`, `<url>page/3/`… adreslerindedir.
  - Bu URL'ler de çakışma denetimine girer.
- **Şablon:** Liste sayfasının şablonu sırasıyla `index.typ`'nin `template`'i, `_collection.toml`'un `template`'i, sonra `collection.html`'dir (gömülü varsayılan vardır).
- **Hatalar:** Bilinmeyen anahtar ya da geçersiz değer hata verir; hata dosya, satır ve sütunla gösterilir.

İçerik şemaları (16.2; `schema.rs`, `content_schema.rs`):

- **Tek motor:** `_collection.toml` `[schema]`, `data/<ad>.schema.toml` ve `theme.toml` `[options]` aynı motordan geçer. `page` ve `ref` yalnızca içerik şemalarındadır; tema siteyi bilmez. `strict` içerik şemalarında bir alan değil, anahtardır (`true`/`false`; tablo yazılırsa o adda bir alandır).
- **Sayfa önbelleğinden sonra:** Önbellek ham frontmatter'ı saklar, şema her yüklemede yeniden uygulanır. Bu yüzden şema değişince hiçbir sayfa yeniden derlenmez; site dizini değişeceğinden yalnızca onu okuyan sayfalar ikinci geçişten geçer.
- **Başvurular** bütün sayfalar okununca, tek adımda denetlenir. Hedef taslak ya da ileri tarihliyse nedeni yazılır; derlenemeyen bir sayfa "yok" sayılmaz (kendi hatası zaten vardır).
- **Typeset'in okuduğu alanlar** daraltılır, türü değişmez. Liste de olabilen bir alan (`author`, `tags`) tek metin olarak tanımlanırsa en çok bir öğeli listedir.
- **Boş değer:** `none`/`null` yazılmamış sayılır. Yazılmamış alan varsayılanını, yoksa `null` alır; Typeset'in kendi alanlarında `null` bırakılmaz.
- **Veri dosyası:** Şeması olan dosyanın Typst'e giden hali denetlenmiş değerdir: varsayılanlar eklenmiş, CSV hücreleri türüne çevrilmiş olarak üretilen JSON (tarihler Typst'in `json()`'ının `datetime` yaptığı biçimde). Sayfa önbelleği bunu dosyanın kendisi yerine üretilen içeriğin özetiyle izler. Şeması olmayan dosya Typst'in kendi okuyucusuna olduğu gibi gider.
- **Hata yeri:** frontmatter'da alanın anahtarı (sözdizim ağacından; bulunamazsa `#metadata`), TOML'da anahtar, JSON/YAML'da değer (o yola inen ve orada duran bir `serde` okuyucusuyla), CSV'de satır. Eksik alan, onu içermesi gereken tabloyu gösterir.
- **TypeScript:** `env.d.ts`'teki `typeset` modülü `PageData`, `Collections` ve `CollectionPage<Ad>` türlerini verir; şeması olan veri dosyasının türü şemadandır.

Veriden sayfalar (16.3; `from_data.rs`):

- **Sayfa = sanal kaynak:** `_from_data.toml` her öğe için bir `Source` üretir. `path`'i, dosyası olsaydı taşıyacağı addır (`content/ekip/ayse.typ`, başka dilde `ayse.en.typ`); sayfaları yoluyla tanıyan her şey (koleksiyon, bağlantı, çeviri, besleme, önbellek) bu yüzden değişmeden çalışır. Derlenen dosya `Source::file()`'dır: öğenin şablonu.
- **Öğe** `@typeset/web`'in sayfaya özel `data/item.json`'ından okunur (`SiteData::item`, tarihler Typst tarihi). `[fields]` değerleri Rust'ta, sayfa önbelleğinden sonra frontmatter'a yazılır; türleri frontmatter'ınkilerle aynı denetlenir.
- **Önbellek:** Kaydın kimliği sayfanın yolu, şablonu ve öğenin özetidir; PDF ve paylaşım görselinin anahtarına da öğe girer. Bir öğe değişince yalnızca onun sayfası derlenir.
- **Hatalar:** Öğe hataları site yüklenirken, veri dosyasındaki yerleriyle verilir (bir `_from_data.toml` için en çok 20'si). Şablondaki bir hata bütün sayfalarda aynıdır: bir kez, ilk öğenin yeri ve kaç sayfada olduğuyla gösterilir.
- **Ölçek** (`speed_of_pages_from_data`, 12.12.2026, release, 20 çekirdekli geliştirme makinesi): 5.000 öğe, sayfalı ve beslemeli koleksiyon, arama açık: temiz derleme 5,4 s, değişiklik yokken 2,4 s, tek öğe değişince 5,2 s (4.999 öğe önbellekten; süre çoğu, arama dizininin baştan kurulması).

Taksonomi kuralları (`taxonomies.rs`):

- **Adresler:**
  - Bir taksonomi, terimi olan her dilde vardır.
  - Terim listesi `/<taksonomi>/` adresindedir (diğer dillerde `/en/<taksonomi>/`), her terimin sayfası `/<taksonomi>/<slug>/` adresindedir.
  - Bu URL'ler de çakışma denetimine girer.
- **Terim adları:**
  - Terim adları, başlık ve dosya adlarıyla aynı kuralla slug'a çevrilir; `Typst` ile `typst` tek terimdir.
  - Görünen ad, onu kullanan ilk sayfanın (yol sırasıyla) yazımıdır.
  - Harf ya da rakam içermeyen terim, sayfasında hata verir.
- **Sıralama:** Terimler slug sırasıyla dizilir. Bir terimin sayfaları en yeniden eskiye sıralanır (tarihe göre sıralanan koleksiyon gibi). `paginate` varsa terim sayfaları da `page/N/` ile bölünür.
- **Tanımlı olmayan taksonomiler:** `site.toml`'da tanımlı olmayan bir taksonominin alanı (ör. `[taxonomies]` yalnızca `series` içeriyorsa `tags`) serbest frontmatter alanı sayılır, sayfa üretmez.
- **Veri:** Her sayfanın verisinde, tanımlı her taksonomi için `terms` (adlar) ve `term_links` (`name`, `url`) bulunur. Bunlar boş olsa da her zaman vardır; böylece verinin biçimi iki geçişte de aynı kalır.

Beslemeler (5.2, `feeds.rs`):

- **Hangi listeler:** `_collection.toml`'unda `feed = true` olan koleksiyon, var olduğu her dilde; `feed = true` olan taksonominin her terimi.
- **Adresler:** Liste sayfasının yanında: `/haberler/atom.xml` (Atom 1.0), `/haberler/rss.xml` (RSS 2.0), `/haberler/feed.json` (JSON Feed 1.1); terimler için `/tags/typst/atom.xml`, diğer dillerde `/en/haberler/atom.xml`. Yalnızca `[feeds].formats`'taki biçimler üretilir.
- **Çakışma ve bağlantılar:** Besleme dosyaları çıktı planına girer; aynı yola düşen başka bir çıktı (ör. `static/haberler/rss.xml`) hata verir ve iki kaynak da adlandırılır. Sayfalardaki besleme bağlantıları bağlantı denetiminden geçer.
- **Sıra:** Koleksiyonun sırası ne olursa olsun en yeni tarihli sayfa önce gelir; tarihsiz sayfalar sona düşer. İlk `limit` sayfa gösterilir.
- **Başlık:** `<site başlığı> – <liste adı>`. Liste adı, koleksiyonda `index.typ`'nin başlığı, `_collection.toml`'un `title`'ı ya da koleksiyonun adıdır; terimde terimin adıdır. Açıklama `index.typ`'nin `summary`'sidir (RSS'te yoksa başlık).
- **Öğeler:** Kimlik ve bağlantı sayfanın tam adresidir. Başlık yoksa adres kullanılır. `summary` → Atom `summary`, JSON `summary`, RSS `description` (yoksa RSS `description` içeriktir). İçerik sayfanın bütün gövdesidir (şablonsuz), **küçültülmez**; RSS'te `content:encoded`'dadır. Sayfanın bütün taksonomi terimleri kategori/etiket olur.
- **Mutlak adresler:** Bütün bağlantılar tam adrestir. İçerikteki `href`, `src`, `srcset`, `poster`, `cite`, `data`, `action` değerleri sayfanın tam adresine göre çözülür (`#dipnot` → `https://…/yazi/#dipnot`). `svg` ve `math` içine dokunulmaz (oradaki `href="#id"` aynı öğeyi gösterir); `raw-html` ile yazılan HTML olduğu gibi kalır.
- **Tarihler:** Typst tarihlerinde saat dilimi yoktur; UTC sayılır. Atom ve JSON'da RFC 3339 (`2026-12-01T00:00:00Z`), RSS'te RFC 822 (`Tue, 01 Dec 2026 00:00:00 +0000`). Sayfanın `updated`'ı yoksa `date`'idir; beslemenin güncellenme tarihi sayfalarının en yenisidir, hiçbirinin tarihi yoksa derleme zamanıdır (`SOURCE_DATE_EPOCH`). Tarihsiz sayfada yayın tarihi (`published`, `pubDate`) yazılmaz.
- **Yazar:** Beslemenin yazarı `site.toml`'daki `author`, yoksa site başlığıdır (Atom yazar ister). Kendi `author`'ı olan sayfanın öğesine yazarları ayrıca yazılır: Atom'da her biri için `<author><name>`, RSS'te `<dc:creator>` (RSS'in kendi `<author>`'ı e-posta ister), JSON Feed'de `authors`. Yazarı site yazarıyla aynı olan öğede yazar tekrarlanmaz (beslemeden miras alır).
- **Güvenlik:** XML'de `& < > " '` kaçışlanır, XML 1.0'ın izin vermediği denetim karakterleri atılır.
- **Keşif:** Şablonlarda `feeds` değişkeni vardır; gömülü `base.html` her biri için `<link rel="alternate">` yazar.

Site içi arama (6.2, `search.rs`):

- **Kütüphane:** Pagefind (`pagefind` crate'i, `=1.6.0`, `default-features = false`), ayrı bir program değil. Render edilmiş HTML bellekten verilir (`add_html_file`), dosyalar bellekten alınır (`get_files`); diske yazılıp okunmaz. Pagefind'ın async API'si için o an küçük bir tokio çalışma ortamı açılır.
- **İndekse girenler:** Derlenen her sayfa; site haritasına giren (`noindex` değil, kanonik adresi kendisi) ve 404 olmayan. Liste, taksonomi ve terim sayfaları girmez. URL'ler `base_url`'in yolunu içerir (`/blog/x/`).
- **Pagefind'ın kendi kuralları:** Dil `<html lang>`'den (her dile ayrı indeks ve kök bulma), başlık ilk `<h1>`'den, metin `data-pagefind-body` işaretli öğeden (yoksa `<body>`); `data-pagefind-ignore` dışarıda bırakır.
- **Çıktı:** `/pagefind/` altında indeks, Pagefind'ın JavaScript'i, wasm ve arayüz dosyaları. Aynı sayfalar aynı dosyaları verir (dosyalar ada göre sıralanır). Örnek sitede ≈ 780 KB, çoğu Pagefind'ın kendi dosyaları.
- **Önbellek (10.2):** Pagefind sayfaları kendi kilidi altında tek tek işler; 1.000 sayfada derlemenin yarısından çoğu buydu (§Test, 8.4). Son dizin `.typeset/cache/search.bin`'de saklanır (postcard; tek kayıt, geçici dosyadan yeniden adlandırılarak); anahtar ortamın parmak izi (Typeset'in kendisi, dolayısıyla Pagefind sürümü), taban yol ve dizine giren her sayfanın URL'si ve HTML'i. Aynı sayfalar Pagefind çalıştırılmadan bu dosyalardan yayınlanır; bozuk ya da eski kayıt yok sayılır. `--no-cache` kullanmaz.
- **`typeset dev`'de beklenmez (10.2):** `Site::build_with(SearchIndex::Later(son dosyalar))` dizini kurmadan döner: çıktıda sunulan son dizinin dosyaları durur (bağlantı denetimi de onları görür), `Build::pending_search` kurulacak dizindir. Sunucu sayfaları hemen sunup tarayıcıyı yeniler, dizini ayrı bir iş parçacığında kurar ve sunulan site hâlâ o derlemeninkiyse `/pagefind/` dosyalarını yenisiyle değiştirir (yeni bir derleme geldiyse sonucu atar; o kendi dizinini kurar). Arada arama sayfaların önceki hâlini bulur. İlk derlemede son dizin olmadığından dizin hemen kurulur (çoğunlukla önbellekten). Dizin hatası terminalde gösterilir, sunulan site değişmez.
- **Şablonlar:** `search` değişkeni arama dosyalarının adresidir (`/blog/pagefind/`); arama kapalıysa boş. Gömülü `typeset/search.html` parçası Pagefind'ın Component UI'ından `<pagefind-searchbox>`'ı koyar: başlatma betiği gerekmez (CSP'de satır içi betik yok), yazıları `<html lang>`'e göre çevrilir. Gömülü `base.html` bunu başlıkta gösterir ve `<main>`'e `data-pagefind-body` koyar.
- **Süre:** `--timings`'te ayrı aşama (`search index`); örnek sitede ≈ 0,1 s.
- **Caddy:** CSP'de `'wasm-unsafe-eval'`; `.pf_*` dosyaları bir yıl, öteki `/pagefind/` dosyaları her ziyarette denetlenir.
- **Lisans:** `minicbor` (Pagefind'ın bağımlılığı) Blue Oak 1.0.0 lisanslıdır; izin verici olduğu için `deny.toml`'a eklendi.
- **Kapatma:** `[build] search = false`.

Site haritası, `robots.txt` ve kanonik URL (5.3, `sitemap.rs`):

- **`sitemap.xml`:** Sitenin kökündedir. Yayındaki her sayfayı içerir (üretilen liste, taksonomi ve terim sayfaları, sayfalama sayfaları dahil); URL sırasıyla, tam adresle.
  - Dışarıda kalanlar: `noindex: true` olan sayfalar ve kanonik adresi kendisi olmayan sayfalar (site haritası yalnızca kanonik adresleri listeler).
  - `lastmod`: sayfanın `updated`'ı, yoksa `date`'i. Yalnızca tarih ise `2026-12-01`, saatli ise UTC sayılır: `2026-12-01T09:30:00Z`. Üretilen sayfalarda yoktur.
  - Çevirisi olan sayfada bütün diller, sayfanın kendisi ve `x-default` (varsayılan dildeki sürüm) `<xhtml:link rel="alternate" hreflang>` olarak listelenir (6.1).
  - 50 000 adres (protokol sınırı) aşılırsa `sitemap-1.xml`, `sitemap-2.xml`… dosyalarına bölünür, `sitemap.xml` bunların dizini (`sitemapindex`) olur.
- **`robots.txt`:** Her şeye izin verir ve site haritasını gösterir (`Sitemap: https://…/sitemap.xml`; site haritası kapalıysa bu satır yoktur).
  - `static/robots.txt` varsa o kullanılır, üretilmez (çakışma hatası olmaz).
  - Tarayıcılar `robots.txt`'yi yalnızca sunucunun kökünde okur; `base_url`'in yolu varsa (`https://example.com/blog/`) üretilmez.
- **Kapatma:** `[build] sitemap = false`, `robots = false`.
- **Kanonik URL:** Her sayfanın `<head>`'inde `<link rel="canonical">` vardır (gömülü `base.html`, `page.canonical`).
  - Varsayılan sayfanın kendi tam adresidir; sayfalama sayfalarında o sayfanın adresidir.
  - Frontmatter'daki `canonical` bunu değiştirir: `/` ile başlayan site yolu (`base_url`'e göre, `"/haberler/ilk/"`) ya da mutlak `http(s)` adresi (başka bir sitede ilk yayımlanmış yazı). Başka bir şey (göreli yol, `//…`, başka şema) derleme hatasıdır.
- **`noindex`:** `noindex: true` olan sayfaya `<meta name="robots" content="noindex">` yazılır ve site haritasından çıkar. Sayfa yine yayımlanır ve bağlanabilir.
- **`typeset new` (bugün `typeset create`):** İskelet artık `static/robots.txt` yazmaz; dosya üretilir.

Open Graph ve Twitter kartları (5.4b, `seo.rs`):

- **Görsel:** Sayfanın frontmatter `image`'ı, yoksa `[seo] image`.
  - `image` üç biçimde yazılır: tam `http(s)` adresi; `/` ile başlayan site yolu (`base_url`'e göre, ör. `static/`'teki bir dosya); sayfanın dosyasına göre yol (`kapak.jpg`, `../ortak/kart.png`). Üçüncüsünde dosya, sayfa görselleri gibi proje yolundan yayımlanır (`content/haberler/kapak.jpg` → `/haberler/kapak.jpg`), küçük sürümleri üretilmez. Dosya okunamazsa ya da yol siteden çıkarsa derleme hatasıdır; `//…` ve başka şemalar da hatadır.
  - `[seo] image` yalnızca site yolu ya da tam adres olabilir.
  - `og:image` bağlantı denetiminden geçer: site içindeki bir adres var olmayan dosyayı gösteriyorsa hatadır.
- **Tür:** Tarihli sayfa `article`'dır: `article:published_time`, `article:modified_time` (`updated`, yoksa `date`; UTC), her yazar için `article:author`, her terim için (bütün taksonomilerden, tekrarsız) `article:tag`. Diğer sayfalar (üretilen liste ve terim sayfaları dahil) `website`'tır.
- **Diğer etiketler:** `og:title` (sayfa başlığı, yoksa site başlığı), `og:url` (kanonik adres), `og:site_name`, `og:description` (`summary`), `og:locale` (yalnızca bölgeli dillerde: `en-US` → `en_US`; bölge tahmin edilmez), `<meta name="author">` (yazarlar, virgülle).
- **Twitter:** Görsel varsa `summary_large_image`, yoksa `summary`. `[seo] twitter` varsa `twitter:site`; `@` yazılmasa da eklenir, ad 1–15 harf, rakam ya da `_`'dir. Başlık, açıklama ve görsel için X, Open Graph etiketlerini okur; tekrarlanmaz.
- **Şablonlar:** Değerler `page.seo`'dadır (`type`, `title`, `description`, `image`, `locale`, `published`, `modified`, `authors`, `tags`, `twitter_card`, `twitter_site`); gömülü `base.html` etiketleri bunlardan yazar.

Open Graph görselleri (6.3, `og.rs`):

- **Açma:** `[build] og_images = true` (varsayılan kapalı).
- **Hangi sayfalar:** Frontmatter'ında `image` olmayan her derlenmiş sayfa; 404 sayfaları hariç. Üretilen liste, taksonomi ve terim sayfaları `[seo] image`'ı kullanır. Taslak ve ileri tarihli sayfalar yayından çıktığı için görselleri de üretilmez.
- **Şablon:** `templates/og.typ`, yoksa temanın `themes/<ad>/templates/og.typ`'si, yoksa gömülü şablon. Şablon klasörlerindeki `.typ` dosyaları HTML şablonu olarak okunmaz.
- **Veri:** Şablon, sayfanın kendisiyle aynı `@typeset/web` verisini görür (ikinci geçişten sonraki son `page()`, dilin `site`'ı, bütün sayfalar). Varsayılan stiller sayfanın dili (`text.lang`, `text.region`) ve 600 × 315 pt sayfa boyutudur.
- **Çıktı:** İlk sayfa, 2 piksel/pt ile PNG. Birden çok sayfa çıkarsa uyarı verilir ve yalnızca ilki kullanılır. Adres `/og/<sayfa adresi>.<içerik özetinin ilk 10 hanesi>.png`; ana sayfa `/og/index.<özet>.png`. Özet adında olduğu için Caddy kuralı (`@hashed`) bunu bir yıl saklar. Aynı adreste başka bir dosya varsa hatadır.
- **Hatalar:** Şablon hatası her sayfada aynı olacağı için her hata (ileti ve yer) bir kez, ilk sayfanın adıyla bildirilir: `Open Graph image of content/x.typ: …`. Uyarılar da tekilleştirilir.
- **Süre:** `--timings`'te ayrı aşama: `open graph images`.

JSON-LD (5.4c, `seo.rs`):

- Her sayfanın `<head>`'inde tek bir `<script type="application/ld+json">` vardır: `{"@context": "https://schema.org", "@graph": [...]}`.
- **Ana sayfa** (dilin kökü: `/`, diğer dillerde `/en/`): `WebSite` (`name` site başlığı, `url`, `inLanguage`, varsa `description`).
- **Tarihli sayfa:** `Article`: `headline`, `url` ve `mainEntityOfPage` (kanonik adres), `inLanguage`, `datePublished`, `dateModified`, `author` (her yazar bir `Person`; yazar yoksa site adıyla `Organization`), `publisher` (site adıyla `Organization`), varsa `description`, `image` (önizleme görseli), `keywords` (terimler).
- **Ana sayfa dışındaki her sayfa:** `BreadcrumbList`: dilin ana sayfası (site başlığıyla), sonra sayfanın üstündeki klasörlerden sayfası olanlar (sayfa başlığı; koleksiyonda `_collection.toml`'un `title`'ı ya da adı; taksonomi ve terim adı), en sonda sayfanın kendisi. Sayfası olmayan klasör (`/haberler/2026/`) atlanır.
- **Güvenlik:** JSON'daki `<`, `>`, `&` `\u003c`, `\u003e`, `\u0026` olarak yazılır; içerik betiği hiçbir zaman kapatamaz.
- **Şablonlar:** Hazır metin `page.json_ld`'dedir (güvenli, kaçışlanmaz); boşsa gömülü `base.html` betiği yazmaz.

Taslaklar ve ileri tarihli sayfalar (3.8):

- **Yayından çıkanlar:**
  - `draft: true` olan sayfa, `build.drafts` açık değilse yayından çıkar.
  - Tarihi (`date`) şimdiden sonra olan sayfa, `build.future` açık değilse yayından çıkar.
  - Şimdi, UTC olarak derlemenin başındaki andır (`SOURCE_DATE_EPOCH` verilmişse o an).
  - Yalnızca tarihi olan (saatsiz) sayfa o gün boyunca yayındadır; saatli tarih saniyesine kadar karşılaştırılır.
- **Dahil etme:** `[env.development] build = { drafts = true, future = true }` profiliyle, `TYPESET_BUILD__DRAFTS=true` ortam değişkeniyle ya da `--drafts` / `--future` seçenekleriyle dahil edilir.
- **Yayından çıkan sayfaların durumu:**
  - Derlenirler (taslak olup olmadıkları frontmatter'dan anlaşılır), hataları raporlanır.
  - Ama ikinci geçişe girmezler. Site verisinde, koleksiyonlarda, taksonomilerde ve çıktıda yer almazlar, URL çakışmasına katılmazlar.
- **Bağlantılar:** Yayındaki bir sayfanın yayından çıkmış sayfaya `page-link`'i hata verir ("`content/x.typ` is a draft and not published").
- **Özet:** `typeset check` özetinde yayından çıkan sayfalar sayılır.

### 10.3 Frontmatter

```typst
#metadata((
  title: "İlk haber",
  date: datetime(year: 2026, month: 12, day: 1),
  summary: "Kısa açıklama",
  tags: ("duyuru", "typst"),
))<frontmatter>
```

Kurallar:

- Sayfada en fazla bir `<frontmatter>` olabilir ve `metadata` içinde bir sözlük olmalıdır. Başka bir dosyadan `#include` ile de gelebilir. Frontmatter'ı olmayan sayfanın frontmatter'ı boştur.
- Tanınan alanların türü denetlenir. Tür yanlışsa derleme hata verir ve hata `#metadata` satırını gösterir.
  - `title`, `summary`, `template`, `slug`, `lang`, `translation_key`, `image`, `canonical` metin olmalıdır. İçerik (`[...]`) de kabul edilir ve düz metne çevrilir.
  - `date`, `updated` tarih içeren bir `datetime` olmalıdır. JSON'a ISO 8601 olarak yazılır: `2026-12-01` ya da `2026-12-01T09:30:00`. Saat dilimi yazılmaz, çünkü Typst tarihlerinde saat dilimi yoktur.
  - `draft`, `noindex` mantıksal değer (bool), `weight` tam sayı olmalıdır.
  - `tags`, `categories`, `aliases`, `author` metin dizisi olmalıdır. Tek bir metin, tek elemanlı dizi sayılır. Böylece `("a")` yazımındaki yaygın Typst tuzağı da sorun çıkarmaz.
  - Değeri `none` olan tanınan alan yazılmamış sayılır.
- `aliases` (5.5): sayfanın eski adresleri; `canonical` gibi `base_url`'e göre site yolları (`/eski/yazi/` ya da `/eski/yazi.html`). Dil öneki eklenmez. Son parçasında nokta olmayan yol `/` ile biter (`/eski` → `/eski/`). `/` ile başlamayan, `//`, `.`/`..` parçası, boş parça, boşluk, `?`, `#`, `\` ya da `"` içeren yol ve sayfanın kendi adresi hatadır.
  - Her takma ad için küçük bir HTML sayfası üretilir: `<meta http-equiv="refresh" content="0; url=…">`, `rel="canonical"` ve `noindex`, tam adresle bağlantı. Site haritasına girmez.
  - Bütün takma adlar ayrıca sitenin kökündeki `_redirects.caddy` dosyasına `redir /eski/yazi/ /yeni/yazi/ permanent` satırları olarak yazılır (`base_url`'in yoluyla); Caddyfile (5.8) bunu içe aktarır ve gerçek 301 verir. Takma ad yoksa dosya yoktur.
  - Takma adın yolunda başka bir çıktı varsa (sayfa, `static/` dosyası) çıktı çakışması hatasıdır, iki kaynak da adlandırılır.
- `author` (5.4): yazarın ya da yazarların adı (`author: "Ada"`, `author: ("Ada", "Can")`). Adların başındaki ve sonundaki boşluk atılır; boş ad hatadır. Yoksa sayfanın yazarı `site.toml`'daki `author`'dır.
- Serbest alanlar olduğu gibi JSON'a çevrilir:
  - `none` → `null`; mantıksal değer, sayı ve metin aynı kalır.
  - İçerik düz metin olur, `datetime` ISO 8601 olur, dizi ve sözlük iç içe çevrilir.
  - Uzunluk, renk ve fonksiyon gibi JSON karşılığı olmayan değerler hata verir. Hata alanın yolunu gösterir, ör. `extra.size`.
- Alanların yazılış sırası korunur.

### 10.4 Şablonlar ve şablon bağlamı

**Arama sırası:**
- Bir şablon önce sitenin `templates/` klasöründe, sonra temanın `themes/<ad>/templates/` klasöründe, en son `typeset`'e gömülü şablonlarda aranır.
  - Gömülü şablonlar `base.html`, `page.html`, `collection.html`, `taxonomy.html`, `term.html` ve `404.html`'dir; sade, erişilebilir bir iskelet sunarlar.
  - Gömülü `typeset/head.html` parçası `<head>`'in Typeset'e ait bölümünü yazar: açıklama, `noindex`, kanonik adres, yazar, Open Graph, Twitter, JSON-LD ve besleme bağlantıları. Kendi `base.html`'i olan tema bunu `{% include "typeset/head.html" %}` ile alır; böylece yeni SEO özellikleri temalara kendiliğinden gelir.
  - Böylece şablonsuz bir site de çalışır, site de temanın herhangi bir şablonunu tek başına ezebilir.
  - Şablon adları klasör yoluyla verilir (`partials/header.html`).
- Bir sayfa frontmatter'daki `template` ile şablon seçer; seçmezse `page.html` kullanılır.

**Denetim:**
- Bütün şablonlar site yüklenirken derlenir; sözdizimi hataları dosya ve satırla hemen raporlanır.
- Tanımsız değer hata verir (katı mod); isteğe bağlı değerler için `is defined` ya da `default` kullanılır.
- `.html` şablonlarında değerler kaçışlanır (`& < > " '`). `page.content` güvenli HTML'dir, kaçışlanmaz.

**Bağlam:**
- `site`: Typst'teki `site` ile aynıdır.
- `page`: `pages` öğelerinin alanlarına ek olarak `permalink` (tam URL), `canonical` (frontmatter'daki `canonical`'ın tam URL'si, yoksa `permalink`), `content` (gövde HTML'i), `seo` (Open Graph ve Twitter değerleri, 5.4b), `json_ld` (5.4c) ve `toc` (iç içe başlıklar: `level` (HTML düzeyi, `h2` → 2), `id`, `title`, `number`, `children`).
- `pages`: Bütün sayfalar, Typst'teki `pages()` ile aynı biçimde (`url` bağlantıya hazırdır).
- `lang`: Sayfanın dili.
- `home` (6.1d): Sayfanın dilindeki ana sayfanın adresi (`/en/`); o dilin ana sayfası yoksa sitenin ana sayfası (`/`).
- `page.translations` (6.1): Sayfanın diğer dillerdeki karşılıkları (`lang`, `url`, `title`). Liste, taksonomi ve terim sayfaları da birbirine bağlıdır: aynı adlı koleksiyonun, aynı taksonominin ve aynı `slug`'lı terimin diğer dillerdeki sayfası.
- `page.alternates` (6.1): `hreflang` için sayfanın bütün dillerdeki tam adresi (`lang`, `url`): kendisi, dizine girebilen çevirileri ve `x-default`. Çevirisi yoksa, sayfa `noindex` ise ya da sayfalı listenin 2. ve sonraki sayfasıysa boştur. Gömülü `typeset/head.html` bunları `<link rel="alternate" hreflang>` olarak yazar.
- `collections`: Sayfanın dilindeki koleksiyonlar, ada göre (`collections.haberler`), sıralı sayfalarıyla.
- Liste sayfalarında ayrıca şunlar vardır:
  - `collection`: `name`, `lang`, `url`, `title`, `pages` (bütün sıralı sayfalar).
  - `paginator`: `number`, `total`, `pages` (bu sayfadakiler), `urls`, `previous`, `next`.
  - `page.url` ve `page.permalink` o anki liste sayfasının adresidir.
- `taxonomies`: Sayfanın dilindeki taksonomiler, ada göre: `url`, `terms` (`name`, `slug`, `url`, `count`).
- `feeds`: Sayfanın dilindeki koleksiyonların beslemeleri, terim sayfasında ayrıca terimin beslemeleri: `title`, `type` (`application/atom+xml` …), `format` (`atom`, `rss`, `json`), `url`. Beslemesi olmayan sitede boştur.
- Taksonomi sayfasında `taxonomy`, terim sayfasında ayrıca `term` (`name`, `slug`, `url`, `taxonomy`, `pages`) ve `paginator` vardır. Şablonları `taxonomy.html` ve `term.html`'dir.
- `data` (16.1, `data_files.rs`): Veri dosyaları, adlarıyla; klasörler iç içedir.
  - Dosyalar site yüklenirken (`pre_build` kancalarından sonra) bir kez okunur, katmanlar üst tema < tema < site'dir ve aynı adda sonraki katmanın dosyası geçerlidir.
  - Değer tembeldir ve şablonun hangi dosyaya ya da klasöre baktığını kaydeder. `typeset dev` bitmiş sayfayı bu dosyaların özetleriyle saklar: veri değişince yalnızca onu okuyan sayfalar yeniden çizilir.
  - Betiklerde aynı veri `typeset/data/<ad>` modülüdür; türleri veriden çıkarılıp `env.d.ts`'e yazılır. Bir dosyanın değeri betik önbelleğinin anahtarına yalnızca betiklerde adı geçiyorsa girer.
- `none` değeri hiçbir şey yazdırmaz.

**Fonksiyonlar ve filtreler:**
- `url("/yol/")`: `base_url`'in yolunu ekler; `url("/yol/", absolute=true)` tam URL verir.
- `date` filtresi: Typst'in `display` biçimiyle çalışır (`[day].[month].[year]`); biçim verilmezse `[year]-[month]-[day]`.
  - `padding:none` baştaki sıfırı atar (`[day padding:none]` → `3`).
  - `[month repr:long]` ve `[month repr:short]` ayın adını sayfanın dilinde verir (`months.long`, `months.short`; 6.1d).
- `asset("css/main.css")`: `assets/`'teki dosyanın içerik özetli adresi.
- `t("anahtar", ad=değer)` (6.1d): Arayüz sözcüğü, sayfanın dilinde; metindeki `{ad}` verilen değerle değişir. Bkz. **Arayüz sözcükleri**.

**Hazır temalar** (14.8, `builtin_themes.rs`): `default` ve `docs`'un kaynağı `examples/showcase/themes/`'tedir; `typeset-site`'ın `build.rs`'i dosyalarını ikiliye koyar. `Source::Builtin` (`docs` ya da `typeset:docs`) onları ağsız kurar, kilit dosyası `typeset:docs` yazar; `theme upgrade` çalışan Typeset'in içindeki sürümü alır. `docs`'un menüsü `sections` değişkeninden gelir: `render.rs` (`Sections`) koleksiyonları adlarındaki klasörlere göre ağaca dizer (kardeşler liste sayfasının `weight`'i, sonra başlık).

**Arayüz sözcükleri** (6.1d, `i18n.rs`):

- Sözcükler sitenin `i18n/<dil>.toml`'undan, sonra temanın `themes/<tema>/i18n/<dil>.toml`'undan, en son Typeset'e gömülü sözcüklerden (Türkçe, İngilizce) gelir; aynı anahtarda önce gelen kazanır.
- Tablolar noktalı anahtara açılır: `[nav] next = "…"` → `t("nav.next")`. Değer metin ya da metin listesidir; başka türler hatadır.
- `en-GB` gibi bir dil önce kendi dosyasına, sonra `en`'e bakar.
- Gömülü şablonların sözcükleri (`not_found.*`) bulunamazsa İngilizcesi kullanılır. Öteki her eksik sözcük (ay adları dahil) derlemeyi durdurur ve hangi dosyaya ekleneceğini söyler: `there is no `next` in `de`; add it to `i18n/de.toml``.
- `months.long` ve `months.short` on iki ay adından oluşan listelerdir; Typeset Türkçe ve İngilizce adları içerir.
- `i18n/` klasöründe yalnızca `<dil>.toml` dosyaları bulunur; diğerleri hatadır.
- Dosyalar her derlemede okunur; `typeset dev` değişikliği hemen gösterir.

```toml
# themes/default/i18n/tr.toml
next = "Sonraki"
date = "[day padding:none] [month repr:long] [year]"   # {{ page.date | date(t("date")) }}
count = "{n} yazı"                                      # {{ t("count", n=3) }}
```

```jinja
{% extends "base.html" %}
{% block main %}
<article>
  <h1>{{ page.title }}</h1>
  {% if page.date %}<time datetime="{{ page.date }}">{{ page.date | date("[day].[month].[year]") }}</time>{% endif %}
  {{ page.content }}
</article>
{% endblock %}
```

### 10.5 Eleman → HTML eşleme tablosu

| Typst elemanı | HTML | Not |
|---|---|---|
| `heading` | `<h2>`–`<h6>` + `id` | Sayfa başlığı şablondaki tek `<h1>`'dir; bu yüzden Typst 1. düzey → `<h2>` (typst-html ile aynı). 6. düzey ve sonrası → `<div role="heading" aria-level>` + uyarı. Numara varsa `<span class="heading-number">`. `id` etiketten ya da başlık metninden (Türkçe karakterler ASCII'ye çevrilir) |
| `par` | `<p>` | |
| `text`, `space` | metin; sayfanın dış stilinden farkı: kalın `<b>`, eğik `<i>`, renk/boyut (`em`)/yazı tipi/diğer kalınlıklar `<span style>`, dil `<span lang>` | Her zaman kaçışlanır. Fark, sayfanın dış stillerine (Typst varsayılanları + Typeset'in verdiği dil) ve dönüştürülen öğelerin yerleşik show-set stillerine (başlık boyutu, `strong` kalınlığı) göre; bunlar temanın işi. Aynı görünüşteki ardışık metin tek sarmalayıcıda (`convert/style.rs`, 7.4) |
| `linebreak` | `<br>` | |
| `strong` / `emph` | `<strong>` / `<em>` | |
| `smartquote` | `“ ” ‘ ’` | Dile göre |
| `underline`, `strike`, `overline` | `<span class="underline">`, `<s>`, `<span class="overline">` | `<u>` modern HTML'de altı çizili değil, "açıklama" anlamı taşır; bu yüzden sınıf kullanılır |
| `sub`, `super` | `<sub>`, `<sup>` | |
| `highlight` | `<mark>` | `fill` rengi aktarılmaz; renk temadan |
| `smallcaps` | `<span class="smallcaps">` (`all: true` → `class="smallcaps all"`) | Görünüm tema CSS'inden; satır içi stil yazılmaz |
| `list` / `enum` / `terms` | `<ul>` / `<ol start reversed type>` / `<dl>` | `enum` özel numaraları `value` ile. Numara biçimi: varsayılan `1.` temaya kalır; `a.`, `A.`, `i.`, `I.` → `type`; diğerleri (`a)`, `(1)`, `full`, işlev) Typst'in hesapladığı metinle her `<li>`'de `style="list-style-type: 'a) '"`. `list.marker`: varsayılan madde işaretleri temaya kalır, başka metin işareti `<ul style>` ile. İç içe listelere `depth`/`parents` aktarılır (7.3) |
| `link` | `<a href>` | `/` ile başlayan yollara `base_url`'in yolu eklenir; iç bağlantılar denetlenir (3.10) |
| `ref` | `<a href="#id">` veya başka sayfaya | Metni Typst üretir ("Şekil 2") |
| `cite` / `bibliography` | `<span class="citation" id="cite-N"><a href="#bib-N" role="doc-biblioref">` / `<section class="bibliography" role="doc-bibliography"><ul><li id="bib-N">` + ilk atıfa geri bağlantı | Metni Typst'in CSL motoru üretir; yan yana atıflar tek grupta; temanın `ul` işaretlerini gizlemesi gerekir |
| `raw` (inline / blok) | `<code class="language-x hl-code">` / `<pre class="hl-code"><code class="language-x">` | Her TextMate kapsamı bir `<span>`: `keyword.control` → `class="hl-keyword hl-control"`; Typst kodu da aynı şemada. Bilinmeyen dil veya `theme: none` → düz metin. `raw(syntaxes:)` desteklenir (dosya yeniden yüklenir). Renkler `typeset util highlight-css` çıktısından |
| `table` | `<table>`, `<thead>`, `<tbody>`, `<tfoot>`, `<th scope>`, `<td colspan rowspan>` | |
| `grid` | `<div class="grid" data-columns="N">` + hücre başına `<div>` (`data-colspan`, `data-rowspan`) | Okuma sırasıyla; hücre konumları ve birleşmeler Typst'in çözdüğü ızgaradan. Düzeni tema CSS'i kurar (ör. `.grid[data-columns="2"]`), satır içi stil yazılmaz |
| `figure` | `<figure>` + `<figcaption>` | Numara Typst'ten |
| `image` | `<img src alt width height loading="lazy" decoding="async">` / `<picture>` | `src` = proje içi yol (`/content/x.png`), paket görseli `/_typeset/packages/...`, üretilmiş veri `/_typeset/generated/<hash>.<uzantı>`; dosya `Page.assets` ile döner, site motoru yayınlar. `alt` yoksa uyarı. Typst boyutları (`width: 50%`) taşınmaz (KR-5). PDF ve ham piksel görsel (7.8): `typst-svg`'nin `WebImage`'i ile PDF sayfası SVG'ye, piksel verisi PNG'ye çevrilir, `/_typeset/generated/<hash>.svg|png` olarak yayınlanır; kaynak PDF yayınlanmaz. JPEG/PNG → `<picture>`: AVIF `<source>` + `srcset`/`sizes` (5.1b, KR-12) |
| `quote` | satır içi `<q>`; blok `<blockquote>`; kaynak varsa `<figure class="quote"><blockquote cite>…</blockquote><figcaption>— …</figcaption></figure>` | Satır içi tırnakları tarayıcı dile göre koyar |
| `footnote` | `<sup id="fnref-N"><a href="#fn-N">N</a></sup>` + sayfa sonunda `<section class="footnotes" role="doc-endnotes"><ol><li id="fn-N">` + geri dönüş bağlantısı | Numara Typst'ten; temanın `ol` numarasını gizlemesi gerekir |
| `outline` | `<nav class="toc" role="doc-toc">` + başlık + iç içe `<ol><li><a href="#id"><span class="prefix">1.</span> Başlık</a>` | |
| `line` (yatay, tam genişlik, bloklar arasında) | `<hr>` | `line(length: 100%)`; diğer çizgiler → SVG |
| `box`, `block`, `align`, `pad`, `h`, `v` | Görünüşü olmayan sarmalayıcı yok, gövde işlenir; `block`/`pad` zemin, kenarlık, köşe, iç boşluk ya da boyut verirse `<div style>`, `box` verirse `<span style="display: inline-block; …">` (siyah kenarlık `currentColor`). Diğerlerinde (blok sarmalayıcıda satır içi içerik `<p>` olur); `h` → tek boşluk, `v` → hiçbir şey | Görsel düzen CSS'in işi (KR-5). Yatay hizalama (`align`, `set align`, `set par(justify: true)`) sayfanın dış stilinden ve yerleşik show-set stillerinden farklıysa `<p>`/başlıkta `style="text-align: …"`; tablo ve ızgara hücreleri Typst'in çözdüğü hizayı alır (7.5) |
| `stack` | `<div class="stack" style="display: flex; flex-direction; gap">` + çocuk başına `<div>` | Şeklin içinde ortalamayı tema yapar (7.5b) |
| `place` | gövde akışta kalır | Web sayfasında yerleştirilecek sayfa yok; metin SVG'ye gömülmez |
| `columns` | `<div class="columns" data-count="N">` + gövde | Sütunları tema CSS'i kurar; küçük ekranda tek sütun olabilir |
| `html.elem` (ve `html.div` gibi tipli işlevler) | o öğe, öznitelikleriyle | 7.7. Gövde Typst içeriğidir: paragraf içinde satır içi, yoksa tek başına satır içi içerik paragrafsız (Typst'in HTML dışa aktarımı gibi). `<script>`/`<style>`: metin kaçışlanmadan, `</script` içeremez; boş öğe (`br`) gövde alamaz; `html`/`head`/`body` hata (şablonların işi). PDF'te, paylaşım görselinde, SVG'de ve denklem içinde (hepsi `paged` hedefi) içeriği gösterilir: `rules.rs`'teki `paged` kuralı (Typst'te bu hedefte kural yok, öğe uyarıyla düşerdi) |
| `html.frame` | satır içi SVG ya da `<div class="frame">` | 7.7. `as-svg` gibi |
| `math.equation` | `<span class="math">`/`<div class="math">` + `<math>` (MathML Core; `[build] math = "svg"` ya da çevrilemeyen yapıda SVG); numaralı denklemde numara HTML metni: `<span class="equation-number">` | KR-6. MathML Typst'in matematik IR'ından (`resolve_equation`) yazılır; operatör sözlüğü `typst-assets`. `alt` MathML'de `aria-label` olur; SVG'de `alt` yoksa `aria-label` denklemin düz metni. Denklem `paged` hedefiyle çözülür: `strong`, `emph`, `text`, `underline`, `highlight`, `smallcaps` öğelerdeki CSS'e (`font-weight`, `color`, `text-decoration-line`…) döner; bağlantı öğenin içinde `<a>`; `box` ve öteki içerik `<mtext>` içinde HTML (şekiller satır içi SVG); eğik kesir pay `⁄` payda. Yalnızca `cancel` (ve 7.7'ye kadar `html.*`) denklemi SVG'ye düşürür (7.6) |
| Çizim (`rect`, `square`, `circle`, `ellipse`, `line`, `curve`, `polygon`), `place`, `stack`, `rotate`, `scale`, `skew`, `move`, `repeat`, `layout` | inline SVG; bloklar arasında `<div class="frame">` içinde | Uyarı yok. Siyah (`#000000`) `currentColor` olur (koyu tema). Görünür bir şey yoksa (`hide`) çıktı yok. Yüzdeli boyutlar PDF'teki gibi sayfanın yazı alanı genişliğine göre çözülür (`set page` dikkate alınır) |
| Bilinmeyen eleman | inline SVG + uyarı | `pagebreak`, `colbreak` sessizce atlanır |
| `divider` / `title` | `<hr>` / `<h1>` | |
| `metadata`, `counter.update`, `state.update` | hiçbir şey | Yalnızca introspection |
| `hide`, `pdf.attach` | hiçbir şey | Paragrafı bölmez; gizli içerik web'e taşınmaz |
| `pdf.artifact` | `<div aria-hidden="true">` + gövde | Süs içerik: görünür, ekran okuyucudan gizli |
| Yalnızca boşluktan oluşan paragraf (`#h(1em)`) | hiçbir şey | |
| `pagebreak`, `colbreak`, `page` | `pagebreak`/`colbreak` sessizce atlanır; `page[...]` gövdesi işlenir | Web sayfasında sayfa yok |
| `@typeset/web` işaretleri | `class` → `<div class>` / `<span class>`, `raw-html` → ham HTML, `as-svg` → `<div class="frame"><svg role="img" aria-label>` (satır içinde yalın `<svg>`) | Etiket tabanlı (§7.7); `as-svg` uyarı vermez |

### 10.6 Sayfa içi çapalar (`id`)

- Başlık: etiketi varsa etiket adı, yoksa metninden üretilen kısa ad (`Giriş Bölümü` → `giris-bolumu`; Türkçe harfler ASCII'ye, diğer harf/rakamlar korunur, gerisi `-`).
- Figür: etiket adı ya da `figure-N`. Dipnot: `fnref-N` (metindeki işaret), `fn-N` (sayfa sonundaki girdi).
- Diğer etiketli eleman: etiket adı; eleman tek bir HTML elemanı ürettiyse ona, üretmediyse önüne boş bir `<span id>` konur.
- Sayfada tekrar eden id'ler `-2`, `-3` ile ayrılır. `typeset-` önekli etiketler ayrılmıştır.
- İç bağlantılar hedefin id'sini önceki derleme turundan alır; Typst'in introspection döngüsü sayesinde ileri referanslar da çözülür.

### 10.7 Sürümleme politikası

- `typeset`: SemVer. 1.0'a kadar küçük sürümler kırıcı olabilir, her biri `CHANGELOG.md`'de geçiş notuyla.
- **Yayın (6.6):** `Cargo.toml`'daki sürüm yükseltilir, `CHANGELOG.md`'ye `## x.y.z - tarih` bölümü yazılır, `vx.y.z` etiketi push edilir. `release.yml` (`cargo-dist` 0.34, `dist-workspace.toml`'dan üretilir) şunları yapar:
  - Linux x86_64 ve ARM64 için programları derler (Ubuntu 22.04: glibc ≥ 2.35);
  - kurulum betiğini (`sh`; `~/.typeset/bin`) üretir ve GitHub Release'i CHANGELOG notlarıyla oluşturur;
  - `docker.yml` ile `ghcr.io/efe-clk/typeset` imajını yayınlar: aynı Linux programlarından, derleme yapmadan, iki mimari; önce x86_64 imajı örnek siteyi `--strict` derler. Etiketler `x.y.z`, `x.y`, `latest`.
  - dist 0.34.0'ın şablon hatası (`uses: $/…`) her `dist generate`'ten sonra elle düzeltilir (`dist-workspace.toml`'da yazılı).
- `site.toml`: `schema_version` + `typeset migrate`.
- `@typeset/web`: SemVer; eski sürümler en az bir büyük `typeset` sürümü boyunca sunulur.
- HTML çıktısı: Sınıf adları ve yapı, temaların sözleşmesidir; değişiklik CHANGELOG'da "çıktı değişikliği" olarak işaretlenir.

## 11. Temel kararlar

| ID | Karar | Durum |
|---|---|---|
| KR-1 | typst-html yerine kendi Routines + Output + dönüştürücümüz | Kabul edildi (7.7'de daraltıldı: `html` modülünün öğe tanımları typst-html'den) |
| KR-2 | Typst'ten bağımsız HTML ara katmanı (DOM IR) ve geçiş hattı | Önerildi |
| KR-3 | Typst sürümünü tam sabitleme ve tek crate'te izolasyon | Kabul edildi |
| KR-4 | İki geçişli, paralel, artımlı derleme | Önerildi |
| KR-5 | Semantik HTML; görsel stil CSS'ten (yazı biçimleri 7.4'ten beri taşınır) | Değiştirildi |
| KR-6 | Matematik: MathML (+ SVG yedek), Typst'in matematik fontuyla | Kabul edildi (6.4) |
| KR-7 | Şablon motoru: minijinja | Kabul edildi |
| KR-8 | Typst tarafı API: sanal `@typeset/web` paketi, etiket tabanlı işaretleme | Kabul edildi |
| KR-9 | Dev sunucu: axum + SSE | Kabul edildi |
| KR-10 | Kod renklendirme: syntect + two-face, CSS sınıfları | Kabul edildi |
| KR-11 | Eklenti sistemi yok; kapsamlı tek parça program | Kabul edildi |
| KR-12 | Görsel varyantları: AVIF + orijinal biçim, WebP yok | Kabul edildi |
| KR-13 | Betikler: TypeScript'in kendi derleyicisi (`tsc` 7) + `rolldown` ile paketleme | Kabul edildi (9.1) |
| KR-14 | TypeScript kancaları: `rolldown` + `tsc` derler, sistemdeki Node.js/Bun/Deno çalıştırır | Kabul edildi (13.4) |
| KR-15 | Vue, Svelte ve Solid bileşenleri: çerçevenin kendi derleyicisi, sitenin paketlerinden, ayrı süreçte | Kabul edildi (15.4) |

### KR-1: typst-html yerine kendi HTML katmanımız

- **Durum:** Kabul edildi
- **Bağlam:** H-1, H-3, KS-1. `typst-html` deneysel; çıktısı her sürümde değişebilir.
- **Değerlendirilen seçenekler:**

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: `typst-html` (resmi, `--features html`) | Düşük (deneysel) | Orta | Düşük (çıktı Typst'in elinde) | Düşük | Az kod | Kolay |
| B: Typst → PDF/SVG sayfa | Yüksek | Yüksek | Düşük (metin seçilemez, SEO yok) | Düşük | Az kod | Kolay |
| C: Kendi `Routines` + `Output` + dönüştürücü | Yüksek (prototiple doğrulandı) | Yüksek | Yüksek | Orta | ~3–5 bin satır | Claude yazar |
| D: Pandoc ile Typst → HTML | Orta | Yüksek | Orta | Düşük | Dış bağımlılık | Kolay |

- **Karar ve gerekçe:** C. Typst'in derleme hattı açık arayüzlerle kurulu: `Output` trait'i dışarıdan implement edilebiliyor, `LibraryBuilder::from_routines` kendi native kural tablomuzu kabul ediyor, `realize` native kural bulamadığı elemanı olduğu gibi bırakıyor, `ElementIntrospectorBuilder` herkese açık. Böylece kullanıcının show/set kuralları uygulanmış, ama `heading`, `list` gibi semantik elemanları korunmuş içerik elde edilir.
  **Satır içi elemanlar (Faz 1.4'te bulundu):** Paragraf gruplaması yalnızca metin, boşluk, `box` gibi birkaç tipi paragrafta tutar; `strong`, `emph`, `link`, satır içi `raw` vb. paragrafı böler. typst-html bunu kendi HTML elemanına çevirerek çözer. Biz Html hedefi için kendi native kurallarımızı kaydederiz: satır içi semantik eleman, ayrılmış `typeset-inline` etiketli bir `box`'a, blok varyantı (`raw`/`equation`/`quote` blok) `typeset-block` etiketli bir `block`'a sarılır. `realize` kutunun içine girmediği için eleman dönüştürücüye kullanıcı kuralları uygulanmış haliyle ulaşır; dönüştürücü işareti açıp `<strong>` vb. üretir. (Elemanı kendi native kuralından aynen döndürmek `realize`'ı sonsuz döngüye sokar; sarmalama bunu da önler.) `typeset-` önekli etiketler Typeset'e ayrılmıştır. D, Typst'in show kurallarını, paketlerini ve `context`'i değerlendiremez (H-2'yi karşılamaz).
- **Sonuçlar:** HTML çıktısı tamamen bizde. Bedel: dönüştürücünün yazımı ve bakımı. Typst'in `html.*` modülü kullanılamaz; yerine `@typeset/web` (KR-8) sunulur.
- **Not (Faz 1.3'te doğrulandı):** `typst-realize`, `typst-html`'e derleme zamanında bağımlıdır; yalnızca `HtmlElem` tipini tanımak için. Bu tip yalnızca `html` modülüyle oluşturulabilir ve biz o modülü tanımlamadığımız için bu kod yolu hiç çalışmaz. Yani `typst-html` ikili dosyaya girer ama HTML üretiminde kullanılmaz. Bizim kodumuzun `typst-html`'i veya `typst` ön yüz crate'ini doğrudan kullanmadığını bir test denetler (`crates/typeset-typst/tests/architecture.rs`).
- **Değişiklik (7.7, sahibin kararı):** Typst'in `html` modülü (`html.elem`, `html.frame`, `html.div` …) desteklenir. Modül ve öğe tanımları (`HtmlElem`, `FrameElem`) ile bir öğenin MathML olup olmadığını söyleyen `html_mathml_body` `typst-html`'den alınır: `typst-realize` paragraf gruplaması için zaten `HtmlElem`'i tanır, davranış Typst belgeleriyle birebir aynı olur. `typst-html`'in HTML üretimi ve show kuralları yine kullanılmaz; `HtmlElem`'i dönüştürücümüz yazar (`convert/html.rs`). Kütüphane `Feature::Html` ile kurulur (bu özellik yalnızca `html` modülünü ekler). İzin verilen adların listesini `tests/architecture.rs` denetler; yalnızca `typeset-typst` kullanabilir.

### KR-2: HTML ara katmanı (DOM IR) ve geçiş hattı

- **Durum:** Önerildi
- **Bağlam:** H-1, H-3, FOG-5, FOG-8. Typst'ten çıkan içerik; anchor atama, dipnot toplama, görsel yolu çözme, bağlantı denetimi gibi sayfa çapında işlemlerden geçmeli.
- **Değerlendirilen seçenekler:**

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: Dönüştürücü doğrudan string yazar | Orta | Düşük | Düşük | Düşük | Az | Kolay |
| B: Kendi küçük DOM IR + geçişler | Yüksek | Yüksek | Yüksek | Orta | ~800 satır | Claude yazar |
| C: `html5ever`/`kuchikiki` DOM'u | Orta (kuchiki bakımı zayıf) | Orta | Yüksek | Orta | Ağır bağımlılık | Orta |

- **Karar ve gerekçe:** B. Kaçışlama (escape) yapısal olarak garanti edilir (FOG-8). Typst değişikliği yalnızca dönüştürücüyü etkiler, geçişler ve serileştirici etkilenmez (H-3). Geçişler bağımsız test edilir.
- **Sonuçlar:** Bir katman daha var. Kazanç: esneklik ve güvenlik. `html5ever` yalnızca testlerde doğrulayıcı olarak kullanılır.

### KR-3: Typst sürümünü tam sabitleme ve izolasyon

- **Durum:** Kabul edildi
- **Bağlam:** KS-2, H-3, FOG-9. Kullanılan arayüzler (`Routines`, `Engine`, `realize`, introspector) public ama kararlılık garantisi yok.
- **Seçenekler:** A: `^0.15` (otomatik küçük güncelleme). B: `=0.15.1` + tek crate'te izolasyon + snapshot testleri.
- **Karar ve gerekçe:** B. Typst'e dokunan tüm kod `typeset-typst`'te. Güncelleme süreci: ayrı dal → sürümleri yükselt → derle → snapshot farklarını incele → CHANGELOG. Typst yaklaşık 4–6 ayda bir küçük sürüm çıkarıyor; her yeni sürümün ilk yama sürümünden (`.1`) sonra bir ay içinde geçilir.
- **Sonuçlar:** Güncellemeler bilinçli ve görünür. Bedel: her Typst sürümünde küçük bir uyum işi.

### KR-4: İki geçişli, paralel, artımlı derleme

- **Durum:** Önerildi
- **Bağlam:** FG-5, FG-8, FOG-1, FOG-2, FOG-4.
- **Değerlendirilen seçenekler:**

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: Her seferinde tam, sıralı derleme | Yüksek | Yüksek | Düşük | Düşük | Yavaş (FOG-2 karşılanmaz) | Kolay |
| B: `salsa` tabanlı sorgu motoru | Orta (API sık değişiyor) | Orta | Yüksek | Yüksek | Büyük | Zor |
| C: `rayon` paralellik + dosya bağımlılık takibi + `comemo` bellek içi önbellek + disk önbelleği | Yüksek | Yüksek | Orta | Orta | Orta | Claude yazar |

- **Karar ve gerekçe:** C. `World` her dosya erişimini kaydeder; değişen dosyaya bağlı sayfalar ve değişen koleksiyonu okuyan sayfalar yeniden derlenir. `comemo` (Typst'in kendi önbelleği) dev oturumu boyunca bellek içi artımlılık sağlar. Disk önbelleği soğuk başlangıcı hızlandırır. Önbellek yalnızca hız içindir; şüpheli durumda yok sayılır (doğruluk önce).
- **Sonuçlar:** Önbellek geçersizleştirme mantığı test edilmeli: "önbellekli derleme = temiz derleme" testi CI'da her seferinde çalışır.

### KR-5: Semantik HTML, görsel stil CSS'ten

- **Durum:** Değiştirildi (7.4): sahibinin kararıyla Typst'in yazı biçimleri taşınır. Anlamlı olanlar öğeyle (kalın, italik, eş aralıklı), renk, boyut ve yazı tipi satır içi `style` ile. Deploy'daki CSP `style` özniteliklerine zaten izin veriyor. Sayfa düzeni (kenar boşlukları, sayfa numaraları) yine taşınmaz.
- **Bağlam:** H-1, FOG-5, FOG-7.
- **Seçenekler:** A: Typst'in `text(fill, size)` gibi stillerini inline `style=` olarak taşı. B: Taşıma; görünüm tema CSS'inden, gerekirse `@typeset/web` `class` ile.
- **Karar ve gerekçe:** B. Temiz, önbelleklenebilir, CSP uyumlu çıktı; tema değiştirmek içerik değiştirmeyi gerektirmez.
- **Sonuçlar:** Yazar Typst'te renk verdiğinde HTML'de görmez; bu davranış belgelenir ve `typeset check` bir bilgi mesajı verebilir.

### KR-6: Matematik gösterimi

- **Durum:** Kabul edildi (A: 2. faz, B: 6.4)
- **Bağlam:** FG-2, FOG-6, V-3.

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: Inline SVG (Typst layout) | Yüksek | Yüksek | Orta | Düşük | Az | Kolay |
| B: Kendi MathML Core dönüştürücümüz | Orta | Yüksek (W3C standardı) | Yüksek | Yüksek | ~1.500 satır | Orta |
| C: KaTeX/MathJax (JS) | Yüksek | Orta | Düşük (Typst sözdizimi değil) | Orta | JS yükü | Kolay |

- **Karar ve gerekçe:** Önce A (doğru ve Typst ile birebir aynı görünüm), sonra B (erişilebilirlik, metin seçimi, küçük boyut). MathML'e çevrilemeyen yapı A'ya düşer. C reddedildi: Typst matematiğini TeX'e çevirmek kayıplı.
- **Sonuçlar:** İlk sürümlerde formüller seçilemez ama `aria-label` ile okunabilir. 6.4'ten beri varsayılan B'dir:
  - MathML, Typst'in yerleşimden önceki matematik IR'ından (`typst_library::math::ir`) yazılır; böylece italik harfler, operatör aralıkları, `limits` ve matris boşlukları Typst'in kararlarıdır. Operatör biçimleri ve aralıkları için `typst-assets`'in MathML operatör sözlüğü kullanılır.
  - Tarayıcıların çoğu sistemde iyi bir matematik fontu yoktur. `typeset`, Typst'in fontu New Computer Modern Math'i (GUST Font License, dağıtımı serbest) değiştirmeden WOFF2 olarak gömer ve küçük bir stil dosyasıyla `/assets/typeset/` altında yayımlar; yalnızca MathML içeren sayfalar yükler (`page.math`). Kurallar `:where()` ile sıfır özgüllüktedir; tema her kuralı ezebilir.
  - Çevrilemeyen yapılar (`cancel`) denklemin tamamını SVG'ye düşürür. Matematik içindeki Typst öğeleri (`box`, bağlantı, şekil) 7.6'dan beri `<mtext>` içinde HTML'dir; denklem önce gömülü içerik çevrilmeden bir kez yazılır, böylece SVG'ye düşen denklemin içeriği iki kez çevrilmez.
  - `[build] math = "svg"` eski davranışı (A) seçer.

### KR-7: Şablon motoru

- **Durum:** Kabul edildi (3.5)
- **Bağlam:** FG-12.
- **Seçenekler:** A: minijinja (2.x; uygulamada 3.x). B: Tera (Zola'nın motoru). C: Sayfa iskeletini de Typst'te yazmak.
- **Karar ve gerekçe:** A. Kararlı API, aktif bakım, Jinja2 bilgisi yaygın, kalıtım ve makro desteği. C, HTML iskeleti için ham HTML gerektirir ve `@typeset/web` olgunlaşmadan zor; evrim yolunda yeniden değerlendirilir.
- **Sonuçlar:** Tema yazarı iki dil bilir: Typst (içerik) ve Jinja (iskelet).

### KR-8: Typst tarafı API — `@typeset/web` sanal paketi

- **Durum:** Kabul edildi (işaretler 2.8'de uygulandı; veri API'si 3.4'te)
- **Bağlam:** FG-5, FG-6, H-2, KR-1 (Typst'in `html` modülü yok).
- **Seçenekler:** A: `sys.inputs` ile veri geçmek. B: Typst iç makrolarıyla kendi native fonksiyonlarımızı tanımlamak. C: Sanal, sürümlü Typst paketi + sanal JSON dosyaları + etiket tabanlı işaretleme.
- **Karar ve gerekçe:** C. Yalnızca Typst'in kararlı, belgelenmiş özelliklerini (paket, `json()`, etiket) kullanır, iç API'ye dokunmaz. Sürümlenebilir (§10.6). A'daki veri her sayfada aynı kütüphaneyi bozar ve önbelleği zayıflatır. B, Typst iç makrolarına bağımlılık getirir (KR-3 ile çelişir).
- **Sonuçlar:** Yazar `#import "@typeset/web:0.1.0"` satırını yazmalı (yeni sayfa şablonları bunu içerir).

### KR-9: Geliştirme sunucusu

- **Durum:** Kabul edildi (4.2)
- **Bağlam:** FG-21, H-5.
- **Seçenekler:** A: `tiny_http` + WebSocket elle. B: `axum` 0.8 + SSE. C: typst-kit `http-server` özelliği.
- **Karar ve gerekçe:** B. Tokio/axum ekosistemi fiilî standart ve uzun ömürlü; SSE tek yönlü yenileme için en basit standart yol. C'nin API'si typst-kit'in iç ihtiyaçlarına göre şekilleniyor ve hata ekranı gibi özellikler için yetersiz.
- **Sonuçlar:** Tokio bağımlılığı yalnızca `typeset-server`'da (ve onun yanında çalışan `typeset-admin`'de, KR-16).

### KR-10: Kod renklendirme

- **Durum:** Kabul edildi
- **Bağlam:** FG-3.
- **Seçenekler:** A: `syntect` + `two-face` (Typst'in kullandığı sözdizimi seti). B: `tree-sitter-highlight` (dil başına C derlemesi). C: Typst'in `raw` çıktısındaki renkleri kullanmak (inline renk, istenmiyor).
- **Karar ve gerekçe:** A. Typst ile aynı dil kapsamı, saf Rust kurulumu, `ClassedHTMLGenerator` ile CSS sınıflı çıktı. Typst kodu için `typst_syntax::highlight` daha doğru olduğundan o kullanılır. Kullanıcının `raw(syntaxes: ...)` ile verdiği özel sözdizimleri desteklenir.
- **Sonuçlar:** Tema CSS'i sınıf adlarıyla eşleşmeli; `typeset` hazır açık/koyu tema CSS'leri üretir (`typeset util highlight-css`).

### KR-11: Eklenti sistemi yok — kapsamlı tek parça program

- **Durum:** Kabul edildi (proje sahibinin kararı)
- **Bağlam:** H-4, FOG-9, KS-3. Araç birkaç sitede yıllarca kullanılacak; davranışı öngörülebilir olmalı.

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: Eklenti sistemi (WASM/script) | Orta (eklenti API'si sürümlenmeli) | Orta | Yüksek | Yüksek | Büyük | Zor |
| B: Tüm özellikler içinde, ayarla açılıp kapanır | Yüksek | Yüksek | Orta | Düşük | Orta | Claude yazar |

- **Karar ve gerekçe:** B. Her özellik aynı testlerden geçer, aynı sürümle gelir; eklenti API'si gibi ayrıca korunması gereken bir sözleşme yoktur. Bu, kararlılığı (FOG-9) doğrudan artırır.
- **Sonuçlar:** Yeni ihtiyaç = `typeset`'e yeni özellik + yeni sürüm. Siteye özel küçük ihtiyaçlar şablonlar, tema CSS'i ve `@typeset/web` ile karşılanır.
- **Güncelleme (sahibinin kararı, 09.12.2026):** Karar iptal edilmez, genişletilir. Dışarıdan Rust/WASM kod yükleyen in-process eklenti sistemi yine yoktur. Genişletme iki yoldan olur: (1) dondurulmuş, belgelenmiş public yüzey (`@typeset/web`, şablon API'si, `site.toml` şeması, frontmatter, dizin düzeni, çıkış kodları); (2) `site.toml`'daki `[hooks]` ile dış komut olarak çalışan derleme kancaları (TypeScript kancaları dahil). Ayrıntı Faz 13'te (`PLAN.md`) yazılır.
- **Sınır (Faz 13, 11.12.2026, sahibin onayı):** Kanca ayrı bir süreçtir ve kabuk kullanılmaz. Typeset'in belleğine ve iç veri yapılarına (IR) erişemez; yalnızca dosyalar ve `TYPESET_*` değişkenleriyle konuşur. Kanca, site sahibinin güvendiği koddur. Kararlı yüzey `docs/reference/surface.md`'dedir ve bir test onu koddan koparmaz. TypeScript kancaları sistemde kurulu bir JavaScript çalıştırıcısıyla (Node.js, Bun ya da Deno) çalışır; gömülü motor yoktur (KR-14). Site betikleri için "Node.js gerekmez" sözü değişmez.

### KR-12: Görsel varyantları — AVIF + orijinal biçim, WebP yok

- **Durum:** Kabul edildi (proje sahibi onayladı, 02.12.2026)
- **Bağlam:** FOG-1 (Lighthouse ≥ 95), FG-13, V-3 (son iki yılın tarayıcıları), KS: C kütüphanesi gerektirmeyen, taşınabilir tek ikili dosya.

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: AVIF (`ravif`, saf Rust) + orijinal JPEG/PNG | Yüksek | Yüksek | Orta | Düşük | AVIF kodlama yavaş → önbellek | Claude yazar |
| B: A + kayıplı WebP (`libwebp`, C) | Orta (C bağımlılığı, derleme ortamı) | Orta | Yüksek | Orta | Daha büyük imaj, çapraz derleme zor | Orta |
| C: A + kayıpsız WebP (`image`, saf Rust) | Yüksek | Yüksek | Orta | Düşük | Fotoğraflarda kazanç az, dosya sayısı artar | Claude yazar |

- **Karar ve gerekçe:** A. AVIF, WebP'den daha iyi sıkıştırır ve V-3'teki tarayıcıların hepsi destekler; desteklemeyen tarayıcıya `<img>` orijinal biçimi verir. Böylece üçüncü biçim yalnızca dosya sayısını artırırdı. C kütüphanesi gerektirmemek taşınabilirliği korur (Docker, Windows/macOS ikilileri).
- **Sonuçlar:** AVIF kodlama görsel başına saniyeler sürebilir; her varyant `.typeset/cache/images/`'te girdi + ayar özetiyle saklanır. rav1e'nin çıktısı iş parçacığı sayısına bağlı olduğundan her görsel tek iş parçacığıyla kodlanır (paralellik görseller arasıdır); tekrarlanabilirlik testi bunu yakaladı. Yeniden değerlendirme: tarayıcı desteği ya da saf Rust kayıplı WebP kodlayıcısı değişirse.

### KR-13: Betikler — TypeScript'in kendi derleyicisi ve `rolldown`

- **Durum:** Kabul edildi (9.1, 06.12.2026; sahibinin isteği: "TypeScript'in kendisi, tam özellikli")
- **Bağlam:** Faz 9. Temalar ve siteler `assets/`'e `.ts` koyar (bilinçli olarak yalnızca TypeScript, sahibinin kararı: `.js` derlenmez, eskisi gibi kopyalanır); Typeset bunları Node.js gerektirmeden işlemeli. TypeScript 7.0 (Kasım 2026'da 7.0.2) Microsoft'un Go'ya taşıdığı derleyicidir: npm'deki `@typescript/typescript-linux-x64` ve `-arm64` paketlerinde tek başına çalışan, statik bağlı bir `tsc` dosyası (24 MB) ve `lib.*.d.ts` dosyaları vardır; Node.js gerekmez. `tsc` tür denetler ve JavaScript yazar, ama dosyaları birleştirmez ve küçültmez.

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: Yalnızca `oxc`/`rolldown` (türleri siler, denetlemez) | Yüksek | Yüksek | Orta (`const enum`, dosyalar arası `namespace` gibi tek dosyada çözülemeyenler yok; tür denetimi yok) | Düşük | Az | Claude yazar |
| B: `tsc` 7 derler ve denetler, `rolldown` birleştirir ve küçültür | Yüksek (ikisi de sabit sürüm) | Yüksek (TypeScript'in resmi derleyicisi) | Yüksek (dilin tamamı, tür denetimi, `tsconfig.json`'un tamamı) | Orta (dışarıdan bir program çalıştırılır) | `tsc` bir kez indirilir | Claude yazar |
| C: `tsc` + Node.js ile `esbuild`/`vite` | Orta | Orta | Yüksek | Yüksek (Node.js gerekir) | Docker imajı büyür | Orta |

- **Karar ve gerekçe:** B. TypeScript dilinin her özelliği ve tür denetimi ancak TypeScript'in kendi derleyicisiyle tam olur; 7.0 ile bu derleyici Node.js'siz tek bir dosyadır. Birleştirme, kullanılmayan kodu atma, parçalara bölme ve küçültme için `rolldown` (Rust, MIT, `=1.3.2`) kullanılır; `tsc`'nin yazdığı JavaScript'i işler. 9.1'deki deneme: enum, `namespace`, dekoratör, özel alanlar ve bir tür hatası olan küçük bir proje `tsc` ile 0,03 s'de denetlenip derlendi, `rolldown` sonucu 3 ms'de birleştirip küçülttü.
- **`tsc` nereden gelir:** Typeset, sabitlenmiş sürümün (`7.0.2`) Linux paketini npm'in resmi deposundan ilk gerektiğinde indirir, koddaki sha512 özetiyle doğrular ve `~/.cache/typeset/typescript/<sürüm>/`'e açar (Typst paketlerinin indirilmesi gibi). Typeset'in Docker imajında hazır gelir; `--offline` derlemede yoksa hata, nasıl indirileceğini söyler. Sürüm yükseltmesi, Typst'inki gibi ayrı ve bilinçli bir değişikliktir.
- **KR-11 ile ilişkisi:** `tsc` bir eklenti değildir: Typeset'in seçip sabitlediği, sitenin değiştiremediği bir araçtır; siteden kod yüklenmez. `rolldown`'un kendi iç eklentileri Rust kodudur ve Typeset'in içinde derlenir.
- **Sonuçlar:**
  - `typeset-assets`'e `rolldown` ve `rolldown_common` gelir (yaklaşık 800 bağımlılık satırı; temiz derleme ~1 dakika uzar). `rolldown_resolver` yeni `oxc_resolver` 11.25 ile derlenmiyor: `Cargo.lock`'ta `oxc_resolver` `rolldown`'un kendi kilit dosyasındaki `11.24.3`'te tutulur; `cargo update` bunu bozmamalı.
  - `rolldown_common`, serde_json'ın `arbitrary_precision` özelliğini açıyor; Cargo özellikleri bütün programda birleştirdiği için şablonlar sayıları `{"$serde_json::private::Number": "1"}` olarak görüyor, Typst'in `json()`'ı da etkilenebiliyordu (9.2'de `collections` testleri yakaladı). Çözüm: `third_party/rolldown_common/` bu özellik olmadan 1.3.2'nin kopyası, kök `Cargo.toml`'da `[patch.crates-io]` ile; ayrıntı ve yükseltme adımları `third_party/rolldown_common/PATCHED.md`'de. JSON içe aktarmalarındaki sayılar f64 olarak okunur (JavaScript'in `JSON.parse`'ı gibi).
  - `tsc` sitenin `tsconfig.json`'unu (yoksa Typeset'in varsayılanını) uzatan, Typeset'in yazdığı bir `tsconfig` ile `.typeset/cache/scripts/`'e derler; `rolldown` oradan birleştirir. npm paketlerini (`node_modules`) ikisi de sitenin kökünden bulur.
  - `tsc`'nin hataları `dosya(satır,sütun): error TSxxxx: ...` biçimindedir; Typeset bunları kendi hata biçimine çevirir.
  - Lisans: TypeScript Apache-2.0 (Docker imajında `LICENSE` ve `NOTICE.txt` ile), `rolldown` ve `oxc` MIT.
  - npm paketleri (9.5'te kararlaştırıldı): Typeset'in kendi kurucusu npm'in `package-lock.json`'unu okur ve yazar (npm ile aynı ağaç), paketleri npm deposundan özet denetimiyle kurar, kurulum betiklerini hiç çalıştırmaz (§7.4); npm/pnpm/yarn/bun'un kurduğu `node_modules` da olduğu gibi çalışır.
  - Yeniden değerlendirme: TypeScript bir gün kendi birleştiricisini getirirse ya da `rolldown`'un Rust API'si bozulursa.

### KR-14: TypeScript kancaları — sistemdeki JavaScript çalıştırıcısı

- **Durum:** Kabul edildi (13.4, 11.12.2026; sahibinin kararı: "Node.js, Bun, Deno olsun")
- **Bağlam:** Faz 13, KR-11'in sınırı. Kanca yazmak için TypeScript bilmek yetmeli (`[hooks] post_build = ["hooks/stats.ts"]`). Bir kancanın dosya okuyup yazması, ağa çıkması, npm paketi kullanması gerekir; yani bir JavaScript çalışma ortamı.

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: Sistemdeki Node.js, Bun ya da Deno (kendiliğinden bulunur, `runtime` ile seçilir) | Yüksek (olgun, yaygın programlar) | Yüksek | Yüksek (npm, dosya, ağ: hepsi) | Düşük | Kancayı çalıştıran makinede biri kurulu olmalı; Docker imajı Node.js'li tabana geçer | Claude yazar |
| B: Typeset'e gömülü bir JavaScript motoru (QuickJS, Boa, V8) | Orta (küçük motorlar olgun değil; V8 ağır) | Orta | Düşük (dosya, ağ, npm uyumluluğu elle yazılmalı) | Yüksek | İkili büyür, derleme uzar | Zor |

- **Karar ve gerekçe:** A. Kanca ayrı bir süreç olarak kalır (KR-11'in sınırı: Typeset'e kod yüklenmez); dil ve kütüphane desteği olgun bir çalıştırıcıdan gelir; Typeset'e yeni ağır bağımlılık girmez.
- **Nasıl çalışır:**
  - Programı `.ts`/`.mts` ile biten kanca önce derlenir: `rolldown` kancayı ve göreli yolla aldığı dosyaları tek bir JavaScript modülünde birleştirir (`.typeset/cache/hooks/<yol>.mjs`, platform `node`); npm paketleri ve çalıştırıcının kendi modülleri (`node:fs`) içe aktarma olarak kalır, çalıştırıcı onları sitenin `node_modules/`'ünden bulur. Türleri `tsc` denetler, betiklerden (KR-13) ayrı ve Typeset'in kendi ayarlarıyla (`lib: es2023`, DOM yok); site `@types/node` ya da `@types/bun` kurduysa onlar da kullanılır. Geçen denetim girdilerinin özetiyle hatırlanır. Tür hataları `[scripts] typecheck`'e uyar (`typeset dev`'de uyarı).
  - `.js`/`.mjs`/`.cjs` kancaları derlenmeden çalıştırılır.
  - Çalıştırıcı: `[hooks] runtime = "auto"` (varsayılan) `PATH`'te sırayla `node`, `bun`, `deno` arar; `"node"`/`"bun"`/`"deno"` birini zorunlu kılar. Deno `run --allow-all` ile çalışır: kanca site sahibinin kendi kodudur.
  - `import { write } from "typeset/hooks"`: yalnızca `node:` modülleriyle yazılmış, üç çalıştırıcıda da aynı çalışan küçük yardımcı modül (`write`, `distFiles`, `readDist`, `changed`, `root`, `outDir`, `distDir`, `baseUrl`, `env`, `dev`). Türleri `.typeset/cache/hooks/typeset-hooks.d.ts`'e yazılır.
- **Neden tür silme için `tsc` değil `rolldown`:** Kanca tek bir dosyaya birleştirilmelidir; `rolldown`'un TypeScript dönüştürücüsü (`oxc`) `enum` dahil kancaların kullandığı her şeyi işler. Dosyalar arası `namespace` birleştirme ve `const enum` gibi tek dosyada çözülemeyenler kancalarda gerekmez.
- **Sonuçlar:** Docker imajı (`ghcr.io/efe-clk/typeset`) `debian:trixie-slim` yerine aynı Debian'ın üstündeki `node:26-trixie-slim`'den yapılır (imaj ~150 MB büyür; Node.js'in `libatomic` gereksinimi yüzünden yalnızca `node` dosyasını kopyalamak yetmedi ve imaj emülasyonsuz yapıldığı için paket kurulamaz). Site betikleri için "Node.js gerekmez" sözü değişmez: Node.js yalnızca TypeScript/JavaScript kancası olan sitede gerekir.
- **Yeniden değerlendirme:** Olgun, küçük ve gömülebilir bir JavaScript motoru çıkarsa ya da sahibi Docker imajının boyutunu sorun ederse.

### KR-15: Vue, Svelte ve Solid bileşenleri — çerçevenin kendi derleyicisi

- **Bağlam:** `.vue` ve `.svelte` dosyalarını ve Solid'in JSX'ini yalnızca o çerçevenin derleyicisi anlar; hepsi JavaScript ile yazılmıştır. Sahibin kararı: bütün araçlar tam desteklensin (12.12.2026).
- **Karar:**
  - Derleyici sitenin `node_modules/`'undan gelir (`vue/compiler-sfc`, `svelte/compiler`, `@solidjs/compiler`; Solid 1 için `babel-preset-solid`) ve KR-14'teki çalıştırıcıda (`[hooks] runtime`) **ayrı süreç** olarak çalışır (`js/compile.mjs`). KR-11'deki sınır korunur: Typeset'in sürecine dış kod girmez.
  - Süreç, `rolldown` ilk bileşen dosyasına rastlayınca başlar; her satırda bir JSON istek alır, bir JSON yanıt verir; paketleme bitince kapanır. Böyle dosyası olmayan sitede hiç başlamaz.
  - Stiller `<style>` ile değil `adoptedStyleSheets` ile girer: sıkı CSP (`style-src 'self'`) `<style>`'a izin vermez. CSS, öteki stil dosyalarıyla aynı hedef tarayıcılara uyarlanır.
- **Sonuç:** Preact, React ve Web Components için çalıştırıcı gerekmez. Bileşen dosyalarının içindeki türler denetlenmez.

### KR-16: Yönetim paneli — dosyaları düzenleyen, siteden ayrı adreste çalışan yerel uygulama

- **Durum:** Kabul edildi (19.1, 12.12.2026; sahibinin kararları: panel sunucuda da çalışsın, düzenleyici Typst metni + canlı önizleme olsun, arayüz Türkçe ve İngilizce olsun)
- **Bağlam:** Sahibi programlama bilmiyor (KS-3); yazı eklemek ve yayımlamak terminal ve kod düzenleyici istememeli. İçerik dosyalarda ve git'te kalmalı (V-2), çıktı statik kalmalı.

| Seçenek | Kararlılık | Uzun ömür | Esneklik | Karmaşıklık | Maliyet | Ekip yetkinliği |
|---|---|---|---|---|---|---|
| A: Hazır git tabanlı CMS (Decap, Keystatic…) | Orta (başkasının takvimi) | Orta | Düşük (Markdown için; Typst'i, şemaları, önizlemeyi bilmez) | Orta | Az | Orta |
| B: Typeset'in içinde panel, sitenin dosyalarını düzenler | Yüksek (aynı testler, aynı sürüm) | Yüksek | Yüksek (aynı derleyici, aynı şemalar) | Yüksek | Büyük | Claude yazar |
| C: Masaüstü uygulaması (Tauri, Electron) | Orta | Orta | Yüksek | Yüksek (ayrı dağıtım) | Büyük; sunucuda çalışmaz | Orta |

- **Karar ve gerekçe:** B. Önizleme gerçek derleyiciden gelir, formlar koleksiyon ve tema şemalarından üretilir, sürüm uyumsuzluğu olmaz. Tarayıcıda çalıştığı için aynı arayüz sunucuda ve telefonda da kullanılır.
- **Dosyalar tek gerçek kaynaktır:** Panelin veritabanı yoktur. Yazdığı her şey sitenin dosyasıdır; kendi tercihleri `.typeset/admin/`'dedir ve silinebilir. Başka düzenleyici ve git panelle birlikte kullanılabilir: her kayıt, dosyanın açıldığı sürümü denetler.
- **Ayrı adres:** Panel sitenin adresinden başka bir kapıdadır (`:1112`, site `:1111`). Panel `site.toml`'u, dolayısıyla program çalıştıran `[hooks]`'u değiştirebilir; site ile aynı adreste olsaydı sayfadaki herhangi bir betik (bir npm paketi, bir analiz betiği) paneli kullanarak bilgisayarda program çalıştırabilirdi. Tarayıcı iki kapıyı ayrı köken sayar; çerez kapıya bakmadığı için API ayrıca `Sec-Fetch-Site` ile `Origin`'i denetler.
- **Önizleme** panelin içinde sitenin adresini gösteren bir çerçevedir; ikisi yalnızca `postMessage` ile konuşur.
- **Sonuçlar:**
  - `typeset-server` bir kitaplık gibi kullanılabilir oldu (`DevServer::bind`, `run`, `Companion`).
  - İkilinin boyutu büyür (hedef +2 MB'tan az).
  - Arayüzün npm paketlerinin lisansları `licenses/ADMIN.txt`'tedir.
- **Reddedilenler:** Arayüzü `build.rs`'te derlemek (Typeset'i derlemek ağ isterdi, rolldown iki kez derlenirdi); paneli sitenin adresinin altında sunmak (yukarıda).
- **Yeniden değerlendirme:** Birden çok yazar gerekirse.

## 12. Ölçeklenebilirlik ve güvenilirlik

- **Yük tahmini (tahmin):** Prototipte küçük bir sayfa, debug derlemede birkaç yüz ms içinde derlendi. Release derlemede sayfa başına ~20–60 ms (eval + realize + dönüştürme), SVG'li sayfalarda +20–100 ms varsayılırsa: 200 sayfa × 60 ms = 12 s sıralı → 4 çekirdekte ~3–4 s + görsel işleme. Görsel işleme ilk derlemede baskın olabilir (görsel başına ~100–300 ms × varyant sayısı); önbellek sonrası ~0. FOG-1 hedefi buna göre güvenli; kesin değerler 1. faz sonunda `criterion` benchmark'larıyla ölçülür.
- **Ölçekleme stratejisi:** Tek makinede dikey: `rayon` tüm çekirdekleri kullanır. İlk beklenen darboğaz: görsel işleme ve geçiş 2'de çok sayıda sayfanın indeksi okuması. Önlem: indeksi koleksiyon bazında parçalamak (yalnızca okunan koleksiyon değişince yeniden derleme).
- **Bellek:** `comemo` önbelleği uzun dev oturumlarında büyür; her yeniden derlemeden sonra `comemo::evict(N)` ile sınırlandırılır.
- **Yedeklilik ve hata toleransı:** Statik çıktı; tek hata noktası derleme. Atomik `dist/` yazımı yarım yayını engeller. Docker imajı yalnızca başarılı derlemeyle oluşur, Coolify eski imajla çalışmaya devam eder.
- **Yedekleme ve geri yükleme:** Kaynak git'te (uzak depo = yedek). Önbellek ve `dist/` yeniden üretilebilir. RPO = son push, RTO = bir Docker derlemesi (~birkaç dakika).
- **Önbellekleme:** (1) `comemo` bellek içi; (2) `.typeset/cache` disk; (3) görsel varyantları; (4) yayında Caddy: fingerprint'li dosyalar `Cache-Control: max-age=31536000, immutable`, HTML `no-cache`.
- **Asenkron işler:** Yok; derleme senkron ve idempotent (aynı girdi → aynı çıktı).

## 13. Çapraz kesen konular

- **Hata yönetimi:** Tüm hatalar `Diagnostic { severity, file, span, message, hints }` tipine çevrilir. Typst hataları Typst'in kendi ipuçlarıyla gelir. `--strict` uyarıları hataya çevirir (CI için). Panik yakalanır ve "bu bir Typeset hatasıdır, şu dosyayla bildirin" mesajına dönüştürülür.
- **Güvenlik:**
  - Typst dosya erişimi proje köküyle sınırlı (`..` ile dışarı çıkılamaz); paketler yalnızca kendi klasörlerini okur.
  - Ağ erişimi yalnızca Typst Universe paket indirme (HTTPS); `--offline` ile tamamen kapatılır.
  - HTML kaçışlama IR serileştiricisinde zorunlu; ham HTML yalnızca `raw-html` ile, yazarın açık tercihiyle girer.
  - Çıktı yolları `dist/` dışına yazamaz (URL'den yol üretiminde doğrulama).
  - Üretilen siteye uygun, sıkı bir `Content-Security-Policy` başlığı `deploy/Caddyfile`'da: inline script ve `<style>` yok; yalnızca `style` özniteliklerine izin var (`style-src-attr 'unsafe-inline'`), çünkü matematik SVG'leri boyutlarını ve taban çizgisi kaymalarını onlarla alır (`vertical-align`'ın SVG öznitelik karşılığı yok). Cloudflare Web Analytics'e izin verilir (`script-src https://static.cloudflareinsights.com`, `connect-src https://cloudflareinsights.com`): alan adında açıksa Cloudflare betiğini sayfalara ekler, engellenirse konsol hatası Lighthouse'un "Best Practices" puanını düşürür (5.11).
  - Yönetim paneli (KR-16, §7.8): yalnızca `127.0.0.1`, siteden ayrı adres, açılışta üretilen anahtar, CSRF ve DNS rebinding denetimleri, çekirdeğin uyguladığı yol hapsi, `default-src 'none'` CSP. Korumaların her biri testte tek tek bozularak denendi.
  - Bağımlılıklar: `cargo-deny` (lisans + RustSec), Dependabot.
- **Gözlemlenebilirlik:** `tracing` span'leri (sayfa, aşama). `--verbose`, `--timings` (en yavaş 10 sayfa ve aşama süreleri; `Build::timings`), `--format json`, `typeset doctor`. Derleme raporu: sayfa sayısı, süre, önbellek isabet oranı, uyarılar.
- **Yapılandırma:** §10.2. Öncelik: CLI > `TYPESET_*` ortam değişkeni > `[env.<ad>]` > `site.toml` > varsayılan. Bilinmeyen anahtar → hata (yazım hatası sessizce yutulmaz).
- **Erişilebilirlik:** `<html lang>`, başlık sırası denetimi (h2'den h4'e atlama uyarısı), `alt`'sız görsel ve metinsiz bağlantı uyarısı (bitmiş HTML'de, şablonlar dahil), SVG'lerde `role="img"` + `aria-label`, dipnotlarda geri dönüş bağlantısı, "içeriğe atla" bağlantısı örnek temada.
- **Test:**
  - Birim: `typeset-html` serileştirme/kaçışlama (`proptest` ile rastgele girdiler), yönlendirme, yapılandırma.
  - Snapshot (`insta`): her eleman için `tests/elements/<eleman>.typ` → `.html`. Her snapshot ayrıca `html5ever` ile ayrıştırılıp hatasızlığı denetlenir.
  - Entegrasyon: `tests/sites/*` küçük siteler tam derlenir, `dist/` ağacı snapshot'lanır.
  - Özellik testleri: "önbellekli derleme = temiz derleme", "iki derleme bayt bayt aynı" (FOG-4).
  - Uçtan uca: `examples/showcase` CI'da derlenir, kırık bağlantı denetimi çalışır.
  - Önbellek kabul testi (Faz 4): `tests/sites/blog`'un kopyasında art arda 13 tür değişiklik (içerik, yardımcı dosya, görsel, ekleme, silme, yeniden adlandırma, `site.toml`, şablon, koleksiyon ayarı, taslak, hata ve düzeltme, başka dil); her adımda önbellekli ve temiz derlemenin bütün çıktı baytları, hataları ve uyarıları aynı olmalıdır (`crates/typeset-site/tests/cached_equals_clean.rs`).
  - `typeset dev` kabul testi (Faz 11.3): aynı dosyada ikiz test, `typeset dev`'in yaptığı gibi derler (`dev`, geliştirme profili, önbellek, kalıcı `Reuse`, `SearchIndex::Later` ve ardından kurulup yerine konan arama dizini) ve sunulacak bütün dosyaları, hataları ve uyarıları aynı ayarlarla önbelleksiz temiz derlemeyle karşılaştırır. Değişiklik dizisi iki teste ortak; 11.3'te stil dosyası, betik (bozulup düzelen dahil) ve taksonomi başlığı adımları eklendi.
  - Art arda kaydetmeler (Faz 11.4, `crates/typeset-cli/tests/dev.rs`): `quick_saves_end_in_what_a_clean_build_gives` 12 sayfalı sitede sabit bir sırayla 40 kaydetme yapar (0–150 ms arayla, biri sayfayı bozar), sonra önbellekte olamayacak bir son değişiklik; sessizleşince sunulan her sayfa (canlı yenileme betiği çıkarılarak), metin dosyası ve `pagefind-entry.json` sunucunun adresiyle yapılan temiz `typeset build`'inkiyle aynı olmalıdır. `an_older_search_index_never_replaces_newer_pages` uzun sayfalarla dizini yavaşlatır: ilk kaydetmenin dizini kurulurken ikinci kaydetme sunulur ve 4 saniye boyunca sayfa eski haline dönmemelidir. İkisi de sunucu kasıtlı bozularak (dizin hiç yerine konmaz / eski dizin yeniyi ezer) denendi.
  - Hız testi (Faz 4, FOG-2): `typeset dev` deneme blogunun kopyasını sunarken bir sayfa 30 kez kaydedilir; kayıttan `reload` olayına kadar geçen sürenin p95'i 300 ms'nin altında olmalıdır. Makineye bağlı olduğu için yalnızca istenince çalışır: `cargo test --release -p typeset-cli --test dev -- --ignored --nocapture`. İlk ölçüm (hata ayıklama derlemesi, 02.12.2026): p50 126 ms, p95 129 ms; bunun 100 ms'si dosya izleyicinin bekleme süresi.
  - Kabul testi: `tests/sites/blog` (Faz 3) hatasız/uyarısız derlenir, farklı iş parçacığı sayılarıyla bayt bayt aynı çıktı verir (`crates/typeset-cli/tests/reproducible.rs`).
  - Çökme yalıtımı (Faz 8.1, 11.1): `typeset_html::guard::catch` bir paniği yakalar, ekrana basmaz, yeri ve "bildirin" notuyla o işin hatası yapar. Korunan işler: sayfa derleme, PDF, Open Graph görseli, şablon ve küçültme (sayfa başına), her CSS dosyası, her görselin küçük sürümleri (uyarı; görsel olduğu gibi yayınlanır), npm kurulumu, betik derlemesi ve birleştirici (kendi iş parçacığında), arama dizini (`typeset dev`'de arkada kurulduğunda da), `typeset dev`'in bütün yeniden derlemesi. Hata ayıklama derlemelerinde `TEST_TYPESET_CRASH=<metin>` açıklamasında o metin geçen korunan işi çökertir; `crates/typeset-cli/tests/crash.rs` her korumayı böyle dener.
  - Rastgele girdi (Faz 8.2, `proptest`): `crates/typeset-typst/tests/random.rs` rastgele ve bozulmuş sayfaları derler (çökme yok, HTML'i tarayıcı aynı ağaç olarak kurar, iki derleme aynı); `crates/typeset-site/tests/random.rs` bozulmuş ve rastgele `site.toml`'lar ile rastgele frontmatter'la siteler kurar (çökme yok, çıktı klasörü dışına yazma yok); 11.2'den beri taksonomi başlıkları ve `[scripts]` anahtarları da. `crates/typeset-assets/tests/random.rs` (11.2) bozulmuş stil dosyaları, `tsconfig.json`'lar, TypeScript betikleri, rastgele betikler (içe aktarma, `import()`, Worker, JSON, WASM, döngüler; ara sıra hatalı satır) ve bozulmuş `package.json`/`package-lock.json` dener: çökme yok, iki çalıştırma aynı; `tsc` çalıştıran denemeler sekizde bir sayıda. Her CI'da 256 deneme, haftalık `stability.yml`'de 5000.
  - Typst'in kendi testleri (Faz 8.3): `scripts/typst-suite.sh` sabitlenmiş Typst sürümünün test klasörünü ve `typst-dev-assets`'i `target/typst-suite`'e indirir, 3684 testin her birini Typeset ile derler (`crates/typeset-typst/tests/typst_suite.rs`, normalde atlanır). Çökme ya da 120 saniyeyi aşan test başarısızlıktır; hatalar ve Typst'in beklenen çıktısı karşılaştırılmaz. Testlerin yardımcıları (`test`, `conifer`…) önlerine eklenen bir giriş bölümüyle tanımlanır. Haftalık `stability.yml`'de çalışır; ilk tarama (05.12.2026): 3684 test, çökme yok.
  - Hız ölçümü (Faz 8.4): `crates/typeset-cli/tests/speed.rs` 1.000 yazılık bir site üretir (matematik, kod, tablo, etiketler, sayfalar arası bağlantı, her sayfanın içe aktardığı bir yardımcı dosya) ve `typeset build` ile temiz derlemeyi, değişiklik yokken önbellekli derlemeyi, tek sayfa ve ortak dosya değişince derlemeyi, `typeset dev`'de kaydet→yenile süresini ölçer. Yalnızca istenince çalışır: `cargo test --release -p typeset-cli --test speed -- --ignored --nocapture` (`SPEED_TEST_PAGES` sayfa sayısı). Haftalık `stability.yml`'de sonuçlar işin özetine yazılır; ölçülenin yaklaşık iki katı olan sınırları (`LIMITS`) aşan ölçüm işi başarısız kılar. İlk ölçüm (05.12.2026, release):

    | 1.000 yazı | GitHub (ubuntu-24.04) | 20 çekirdekli geliştirme makinesi |
    |---|---:|---:|
    | Temiz derleme | 2,15 s | 1,17 s |
    | Önbellekli, değişiklik yok | 1,72 s | 0,98 s |
    | Tek sayfa değişti | 1,70 s | 1,05 s |
    | Ortak dosya değişti | 2,12 s | 1,32 s |
    | `typeset dev` kaydet→yenile p95 | 1,73 s | 0,97 s |

    Bulgu: önbellek sayfa derlemesini kurtarıyor ama sürenin çoğu her derlemede baştan yapılan işlerde: geliştirme makinesinde 1,0 s'lik önbellekli derlemenin 0,59 s'si arama dizini (Pagefind; sayfa ekleme kilit altında sırayla 0,45 s, dizin 0,22 s), 0,13 s'si şablonlar, 0,14 s'si önbellekten okuma. Bu yüzden FOG-2 (p95 < 300 ms) küçük sitede karşılanıyor, 1.000 sayfada karşılanmıyor; düzeltmesi Faz 10'un hız işi.

    Faz 10'dan sonra (06.12.2026, release; arama dizini önbelleği 10.2, şablon sonuçlarının yeniden kullanımı ve paralel sayfa işleri 10.3):

    | 1.000 yazı | GitHub (ubuntu-24.04) | 20 çekirdekli geliştirme makinesi |
    |---|---:|---:|
    | Temiz derleme | 1,32 s | 0,96–1,23 s |
    | Önbellekli, değişiklik yok | 0,26 s | 0,19–0,70 s |
    | Tek sayfa değişti | 0,90 s | 1,02–1,56 s |
    | Ortak dosya değişti | 0,80 s | 0,44–0,51 s |
    | `typeset dev` kaydet→yenile p95 | 0,36 s | 0,22–0,23 s |

    FOG-2 geliştirme makinesinde 1.000 sayfada karşılanıyor (p95 0,22 s; 100 ms'si dosya izleyicinin bekleme süresi, yeniden derleme yaklaşık 90 ms). GitHub'ın 4 çekirdekli makinesinde 0,36 s. `typeset build`'de tek sayfa değişince sürenin çoğu Pagefind'ın dizini baştan kurması (sırayla çalışır, kütüphanesi artımlı kurmayı desteklemiyor); `typeset dev` bunu beklemez. Sınırlar (`LIMITS`) yeni ölçümün yaklaşık iki katına indirildi.

    Faz 17.7 ölçümü (12.12.2026, release, 20 çekirdekli geliştirme makinesi; tema + ayar, `post_build` kancası, island ve veri dosyası ekli): `post_build` kancasının `TYPESET_DIST` kopyası artımlı (`dist.manifest` + paralel BLAKE3) yapılıp dosya izleyici `.typeset/` altını izlemeyi bırakınca `typeset dev` p95 882 ms'den 273 ms'ye indi:

    | Ölçüm | 1.000 yazı (tema + kanca + island + veri) | 5.000 yazı (tema + kanca + island + veri) |
    |---|---:|---:|
    | Temiz derleme | 1,29 s (773 sayfa/s) | 4,81 s (tepe bellek 1,22 GiB) |
    | Önbellekli, değişiklik yok | 0,22 s | 1,68 s (tepe bellek 460 MiB) |
    | Tek sayfa değişti | 0,97 s | — |
    | Ortak dosya değişti | 0,40 s | — |
    | `typeset dev` kaydet→yenile p95 | 0,27 s (p50 0,25 s) | — |
- **Dağıtım ve operasyon:**
  - CI (GitHub Actions): `fmt`, `clippy -D warnings`, `test`, `cargo-deny`, örnek site derlemesi; yalnızca Linux.
  - Uygulama (5.9, `.github/workflows/ci.yml`), dört iş:
    - `gates` (Linux): `fmt`, derleme, test (örnek sitenin `--strict` derlemesi dahil), `clippy -D warnings`.
    - `deny`: `cargo deny check` (`deny.toml`): yalnızca izin verilen açık lisanslar, RustSec güvenlik bildirimleri ve geri çekilmiş sürümler hata, yalnızca crates.io. Bilinçli istisnalar gerekçesiyle `deny.toml`'da: `quick-xml` 0.38 (Typst'in kaynakça stilleri; yalnızca sitenin kendi dosyalarını okur, Typst yükseltmesiyle düzelir) ve `rkyv` 0.7 (lightningcss'in kaynak haritası bağımlılığı; Typeset rkyv arşivi okumaz).
    - `docker`: imaj derlenir (GitHub Actions katman önbelleği), çalıştırılır ve denenir: 200, 404, takma ad 301'i, `_redirects.caddy`'nin yayımlanmadığı, CSP ve önbellek başlıkları.
  - Yollar: hata ve uyarılarda sitenin içindeki yollar her sistemde `/` ile gösterilir (`typeset_site::site::slash_path`); sitenin dışındaki mutlak yollar sistemin biçimiyle kalır. `.gitattributes` metin dosyalarını her sistemde LF tutar; böylece Windows'ta da aynı baytlar derlenir ve karşılaştırılır.
  - Sürüm: etiket (`v0.x.y`) → `cargo-dist` ile hazır ikili dosyalar (private GitHub Releases) + private `ghcr.io/efe-clk/typeset` Docker imajı. Coolify private imajı kayıt defteri kimlik bilgisiyle çeker, ya da site Dockerfile'ı `typeset`'i kaynaktan derler (varsayılan, ek ayar gerektirmez).
  - Site yayını: kökteki `Dockerfile` çok aşamalı: (1) `rust` imajında `typeset` derlenir (ya da hazır `typeset` imajı kullanılır), (2) `typeset build --env production`, (3) `caddy:2-alpine` imajına yalnızca `dist/` + `Caddyfile` kopyalanır. Coolify bu Dockerfile'ı doğrudan kullanır.
  - Uygulama (5.8): kökteki `Dockerfile` örnek siteyi derler (`--build-arg SITE=...` ile depodaki başka bir siteyi). Aşamalar: (1) `rust:1.99.1-slim-trixie` (sürüm `rust-toolchain.toml` ile aynı; BuildKit önbellek bağlamalarıyla `cargo build --release --locked -j 4`, `JOBS` ile değişir; önbellekteki `target/` kopyalanan kaynaklardan yeni olabileceği için `crates/` altındaki `.rs` dosyalarına önce `touch` yapılır, yoksa Cargo eski ikiliyi kullanır), (2) `typeset build --env production --out /dist`; `_redirects.caddy` yayın klasöründen çıkarılır (yoksa boş dosya), (3) `caddy:2.10-alpine`'a `dist/` → `/srv`, `deploy/Caddyfile`, yönlendirmeler `/etc/caddy/redirects.caddy`. `HEALTHCHECK` ana sayfayı ister.
  - `deploy/Caddyfile`: düz HTTP, port 80 (HTTPS'i Coolify'ın vekil sunucusu yapar); `admin off`; zstd/gzip; `import` ile takma adların gerçek 301'leri; güvenlik başlıkları (`nosniff`, `Referrer-Policy`, `Permissions-Policy`, HSTS, CSP, `Server` başlığı atılır); önbellek: adında 10 haneli içerik özeti olan dosyalar 1 yıl `immutable`, sayfalar/beslemeler/metin dosyaları (`/`, `.html`, `.xml`, `.json`, `.txt`) `no-cache`, diğerleri (görseller) 1 gün; 404'te önce ilk yol parçasının klasöründeki `404.html` (`/en/404.html`), yoksa kökteki, 404 durum koduyla.
  - Dependabot Docker imajlarını da izler; `rust` imajı hariç (araç zinciriyle elle güncellenir).
  - Yayın (5.11): örnek site Coolify'da `https://sitedeneme.romlab.dev`'de. Trafik Cloudflare Tunnel'dan (`*.romlab.dev` → sunucudaki Traefik, port 80) gelir; Coolify'daki alan adı bu yüzden `http://`'dir (HTTPS Cloudflare'de). Dockerfile `ARG TYPESET_BASE_URL` alır; Coolify'da derleme değişkeni olarak verilir. Depo SHA-1'dir: Coolify 4.7 commit kimliğini yalnızca 40 haneli kabul eder (`ApplicationDeploymentJob`, `[0-9a-fA-F]{40}`); SHA-256 depoda commit'i `HEAD` sayıp imaj varsa derlemeyi atlıyordu. Depo bu yüzden 03.12.2026'da SHA-1'e çevrildi (geçmiş `git fast-export`/`fast-import` ile aynen taşındı, eski GitHub deposu `typst-for-web-sha256-backup` adıyla saklı). CI `actions/checkout@v7` kullanır. Coolify paneli Cloudflare Access arkasında olduğundan GitHub webhook'u ona ulaşamaz; otomatik yayın için ayrı bir karar gerekir.

## 14. Evrim ve genişleme yolu

- **Büyüme eşikleri:**
  - Site > 2.000 sayfa veya dev'de yeniden derleme > 1 s → indeks parçalama ve sayfa düzeyinde kalıcı önbellek ince ayarı.
  - Birden fazla site aynı temayı kullanmaya başlarsa → temalar git deposu veya Typst paketi gibi sürümlü dağıtılır (`theme = "git+https://…#v1"`).
- **Yeni özellik ekleme (kod içinde, eklenti sistemi yok — KR-11):** Yeni özellik `typeset`'in kendisine eklenir ve yeni sürümle gelir. Kod, bunu kolaylaştıracak biçimde düzenlenir:
  - `ElementHandler` tablosu: yeni Typst elemanı = `convert/` altında yeni modül.
  - `Pass` ve `Generator` trait'leri: yeni IR dönüşümü veya yeni çıktı dosyası = yeni modül.
  - `@typeset/web` paketi: yeni Typst tarafı yardımcılar (sürümlü).
  - Her özellik `site.toml`'da bir ayarla açılır/kapanır.
  - Şablon iskeletini Typst'te yazma (KR-7'nin yeniden değerlendirilmesi).
- **Bakım ve güncelleme:** Typst güncellemesi KR-3 sürecine göre. Diğer bağımlılıklar Dependabot ile aylık. MSRV, Typst'in MSRV'sini izler. Kullanımdan kaldırma: bir küçük sürüm uyarı, sonraki büyük sürümde kaldırma.

## 15. Riskler ve açık sorular

**Riskler**

| ID | Risk | Olasılık / etki | Önlem |
|---|---|---|---|
| R-1 | Typst iç API'leri (`Routines`, `realize`, introspector) yeni sürümde değişir | Yüksek / Orta | KR-3: sabitleme, `typeset-typst` izolasyonu, snapshot testleri |
| R-2 | Typst ileride native kuralları zorunlu kılar veya `Output` trait'ini kapatır | Düşük / Yüksek | O sürüme geçilmez; Typst ekibiyle iletişim; son çare `typst-html`'in kararlı hale gelen kısmına geçiş (KR-1 yeniden değerlendirilir) |
| R-3 | `html.*` kullanan Universe paketleri çalışmaz | Orta / Düşük | Net hata mesajı; `@typeset/web` karşılıkları |
| R-4 | Görsel stil kaybı yazarı şaşırtır | Orta / Düşük | Belgeleme, `typeset check` bilgisi, `class`/`as-svg` |
| R-5 | `lightningcss` hâlâ `1.0.0-alpha` sürüm numarasında | Orta / Düşük | Tam sürüm sabitleme; yalnızca `typeset-assets`'te; gerekirse CSS işleme kapatılabilir (dosya olduğu gibi kopyalanır) |
| R-6 | Büyük derlemelerde bellek tükenmesi (makinede bir kez görüldü) | Orta / Orta | `comemo::evict`, `rayon` iş parçacığı sınırı (`--jobs`), Docker'da `-j` sınırı |
| R-7 | Önbellek hatası eski içerik yayınlar | Düşük / Yüksek | Sürüm damgalı anahtarlar, "önbellekli = temiz" CI testi, `typeset build --no-cache` |
| R-8 | Proje sahibi kodu okuyamadığı için gizli kalite sorunları | Orta / Orta | Katı CI kapıları, snapshot testleri, bu belge ve PLAN.md güncel tutulur |

**Açık sorular**

- ~~[S-1]~~ Yanıtlandı → KS-8.
- ~~[S-2]~~ Yanıtlandı → KS-7, FG-16.
- ~~[S-3]~~ Yanıtlandı → KS-6, V-6, V-7.
- ~~[S-4]~~ Yanıtlandı → KS-9. Açık soru kalmadı.
- ~~[S-5]~~ Yanıtlandı → KS-7, FG-18.

## 16. Uygulama aşamaları

Her faz kendi içinde küçük adımlara bölünür (ayrıntı: `PLAN.md`). Her adımda `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings` temiz geçer ve commit atılır.

1. **Faz 1 — Çekirdek dilim:** Workspace (6 crate), `typeset-html` IR + serileştirici, `TypesetWorld`, derleme döngüsü, temel elemanlar (başlık, paragraf, vurgu, liste, bağlantı, kod), tanılama. `typeset build` tek bir `.typ` dosyasını HTML'e çevirir. — Bitti kriteri: snapshot testleri yeşil, prototipteki 5 doğrulama test olarak var.
2. **Faz 2 — Tam eleman kapsamı:** Tablo, figür, görsel, alıntı, dipnot, içindekiler, çapraz referans, kaynakça, SVG yedeği, kod renklendirme, frontmatter, `@typeset/web` işaretleri. — Bitti kriteri: §10.5'teki her satırın snapshot testi var; HTML doğrulayıcısı hatasız.
3. **Faz 3 — Site motoru:** `site.toml`, keşif ve yönlendirme, iki geçişli paralel derleme, site indeksi + `@typeset/web` veri API'si, koleksiyonlar, taksonomiler, sayfalama, taslaklar, şablonlar ve tema, `static/`, bağlantı denetimi, atomik yazım. — Bitti kriteri: `tests/sites/blog` tam derleniyor, iki derleme bayt bayt aynı.
4. **Faz 4 — Geliştirici deneyimi:** `typeset new`, `typeset new-page`, `typeset dev` (canlı yenileme, hata ekranı), artımlı derleme ve disk önbelleği, `--timings`, `typeset check`, `typeset doctor`. — Bitti kriteri: kaydet → yenile p95 < 300 ms; "önbellekli = temiz" testi yeşil.
5. **Faz 5 — Yayına hazır:** Varlık hattı (CSS, görsel, fingerprint), feed'ler, sitemap, robots, SEO/OG/JSON-LD, 404, yönlendirmeler, `typeset vendor`, `examples/showcase` (her özelliği gösteren genel örnek site) + `default` tema, Dockerfile + Caddyfile, CI, README ve Türkçe kullanım kılavuzu (`docs/`). — Bitti kriteri: örnek site Docker imajıyla Coolify'da çalışıyor, Lighthouse ≥ 95.
6. **Faz 6 — Gelişmiş özellikler:** Çok dillilik, arama (Pagefind), OG görsel üretimi, MathML, PDF sürümleri, hazır ikili sürümler (`cargo-dist`) ve `typeset` Docker imajı (herkese açık, KS-6). Arama ve PDF bu fazda kesin teslim edilir (KS-7). — Bitti kriteri: her özellik için entegrasyon testi ve kullanım belgesi.

7. **Faz 7 — Typst kapsamı (öncelikli):** Standart kütüphanenin sistematik kapsam taraması; `hide`, liste numaraları, yazı biçimleri (KR-5 değişikliği), hizalama, matematik içindeki metin öğeleri, Typst'in `html` modülü, PDF görseller. — Bitti kriteri: kapsam testindeki her öğe HTML'e ya da bilinçli bir SVG yedeğine gidiyor; her eşlemenin snapshot testi var.
8. **Faz 8 — Kararlılık:** Çökme yalıtımı, rastgele girdi testleri, Typst test takımı taraması, hız ölçümleri.
9. **Faz 9 — TypeScript:** `assets/`'teki `.ts` dosyalarının Node.js'siz derlenmesi, birleştirilmesi ve küçültülmesi (bilinçli olarak yalnızca TypeScript; `.js` derlenmez); tree-shaking, code splitting, TSX, `tsconfig.json`, npm paketleri, TypeScript'in kendi denetleyicisiyle tür denetimi, `typeset dev`'de kaynak haritaları, sayfaya özel betikler ve Typst'ten betiğe veri. Araç kararı: KR-13. — Bitti kriteri: deneme sitesinde TypeScript ile yazılmış betikler gerçek tarayıcıda çalışıyor; CSP değişmeden geçiyor; her özelliğin testi ve belgesi var.
10. **Faz 10 — Gerçek site ve hız:** Gerçek bir site ayrı depoda; yalnızca değişen sayfaların derlenmesi, yalnızca CSS'in yenilenmesi, arama dizininin her derlemede baştan kurulmaması.
11. **Faz 11 — Kararlılık (yeniden):** Faz 8'in denetimleri Faz 9 ve 10'un parçalarına: çökme yalıtımı (CSS, görseller, TypeScript, npm, arama, şablonlar), yeni girdiler için rastgele testler, "`typeset dev` = temiz derleme", art arda hızlı kaydetmeler.

**Typeset: framework'e geçiş (Faz 12–18).** Sahibinin kararı (09.12.2026): araç **Typeset** adıyla, Typst ile web sitesi üreten kapsamlı bir framework olur. Sabit sınırlar: yalnızca Linux; içerik ve şablon dili Typst, betik dili TypeScript; SSR, API route, veritabanı ve in-process eklenti yok. Adımlar ve çıkış kriterleri `PLAN.md`'de, görev tanımları `docs/tasks/`'ta.

12. **Faz 12 — Ad ve CLI:** crate'ler, ikili, `@typeset/web`, Docker imajı yeni adla; gruplu komut yapısı, `preview` ve `info`; eski adlar bir sürüm alias. Sürüm 0.5.0.
13. **Faz 13 — Genişletme noktaları:** public yüzey envanteri, `[hooks]` dış-komut derleme kancaları (TypeScript kancaları dahil), şablon genişletme kuralları.
14. **Faz 14 — Tema ekosistemi:** `theme.toml`, tema ayarları, kalıtım, `typeset theme …` komutları, `typeset.lock`, ikinci hazır tema (`docs`).
15. **Faz 15 — Bileşen modeli:** `island()` yer tutucuları, küçük runtime, yükleme stratejileri, props tür denetimi (SSR/hydration yok).
16. **Faz 16 — İçerik katmanı:** `data/` dosyaları, koleksiyon şemaları, veriden sayfa üretimi, gelişmiş sorgular.
17. **Faz 17 — Kararlılık ve 1.0:** yeni parçalara çökme yalıtımı ve rastgele testler, public yüzeyin dondurulması, uyumluluk politikası, 1.0.0.
18. **Faz 18 — (İsteğe bağlı) İngilizce belgeler ve belge sitesi.**
19. **Faz 19 — Yönetim paneli:** `typeset admin`; önce yerel panel, sonra sunucu kipi (KR-16).

## Revizyon geçmişi

| Sürüm | Tarih | Değişiklik |
|---|---|---|
| 0.1 | 01.12.2026 | Aşama 0 araştırması: Typst 0.15.1 incelemesi, prototip doğrulaması, ilk mimari |
| 0.2 | 01.12.2026 | Kapsamlı blueprint: DOM IR, 6 crate, iki geçişli artımlı derleme, `@tfw/web` API, varlık hattı, SEO/feed/arama/i18n, güvenlik, test ve dağıtım stratejisi, 6 fazlı plan. KR-11: eklenti sistemi yok, tek parça program |
| 0.3 | 01.12.2026 | Sahibinin yanıtları: depo private (KS-6), arama ve PDF kesin özellik (KS-7), çok dillilik romlab'dan bağımsız (KS-8); S-1, S-2, S-3, S-5 kapandı |
| 0.4 | 01.12.2026 | KS-9: bu depoda gerçek site üretilmez; romlab örneği yerine genel `examples/showcase` + `default` tema; S-4 kapandı |
| 0.5 | 01.12.2026 | KR-1 notu: `typst-html`, `typst-realize` üzerinden dolaylı derleme bağımlılığı (kullanılmaz); paket indirme için `ureq` + rustls |
| 0.6 | 01.12.2026 | KR-1: satır içi elemanların paragrafı bölmesi sorunu ve `tfw-inline`/`tfw-block` işaretli sarmalama çözümü |
| 0.7 | 01.12.2026 | Başlık eşlemesi: Typst 1. düzey → `<h2>` (sayfa başlığı `<h1>`) |
| 0.8 | 01.12.2026 | Görsel varlık sözleşmesi (`Page.assets`, `src` biçimleri), alıntı ve sarmalayıcı eşlemeleri |
| 0.9 | 01.12.2026 | Sayfa içi çapa (`id`) kuralları (§10.6), dipnot ve içindekiler eşlemesi |
| 0.10 | 02.12.2026 | Faz 4 araçları (`doctor`, `clean`, `--timings`, `--format json`, erişilebilirlik, `--external`); varlık hattı (5.1a) ve görsel varyantları; KR-12 (AVIF, WebP yok) |
| 0.11 | 02.12.2026 | Beslemeler (5.2): Atom, RSS 2.0, JSON Feed; `site.toml`'da `author` ve `[feeds]`; şablonlarda `feeds` |
| 0.12 | 02.12.2026 | Site haritası, `robots.txt`, kanonik URL (5.3): frontmatter `canonical`, `noindex` uygulanır, `[build] sitemap`/`robots` |
| 0.13 | 03.12.2026 | Yazı başına yazar (5.4a): frontmatter `author`, sayfa verisinde `authors`, beslemelerde öğe yazarları; 5.3'ün iki kararı onaylandı (alt yolda `robots.txt` yok, sayfalama sayfaları site haritasında) |
| 0.14 | 03.12.2026 | Open Graph ve Twitter kartları (5.4b): `[seo]` (`image`, `twitter`), frontmatter `image`'ın üç biçimi, şablonlarda `page.seo` |
| 0.15 | 03.12.2026 | JSON-LD (5.4c): ana sayfada `WebSite`, tarihli sayfada `Article`, diğerlerinde `BreadcrumbList`; şablonlarda `page.json_ld` |
| 0.16 | 03.12.2026 | 404 sayfası ve `aliases` (5.5): `content/404.typ` → `/404.html`, gömülü `404.html`, `[build] not_found`; takma ad yönlendirme sayfaları ve `_redirects.caddy`; `tfw dev` 404 sayfasını gösterir |
| 0.17 | 03.12.2026 | `tfw vendor` (5.6): kullanılan paketlerin (iç içe olanlar dahil) `vendor/packages/`'a güvenli kopyası, kullanılmayanların raporu |
| 0.18 | 03.12.2026 | Örnek site ve `default` tema (5.7); gömülü `tfw/head.html` parçası |
| 0.19 | 03.12.2026 | `Dockerfile` (çok aşamalı) ve `deploy/Caddyfile` (5.8): sıkıştırma, önbellek başlıkları, CSP ve güvenlik başlıkları, `_redirects.caddy` içe aktarımı, dil klasörüne göre 404; `production`/`development` profilleri tanımsızken de seçilebilir |
| 0.20 | 03.12.2026 | CI (5.9): Linux kapıları, macOS/Windows derleme ve testi, `cargo-deny` (`deny.toml`), Docker imajı denemesi; yollar hata mesajlarında her sistemde `/` ile; `.gitattributes` |
| 0.21 | 03.12.2026 | Kullanım kılavuzu (5.10): `README.md` ve `docs/` altında altı Türkçe belge; çıkış kodları §7.6'da gerçek davranışa göre düzeltildi (kırık dış bağlantı uyarıdır) |
| 0.22 | 03.12.2026 | Yayın (5.11): Coolify'da `sitedeneme.romlab.dev`, Lighthouse 97–100; `TFW_BASE_URL` derleme argümanı; CSP'de Cloudflare Web Analytics; SHA-256 depo için `actions/checkout@v7` ve Coolify notu; çıktı klasörü denetimi sembolik bağlantılarda da çalışır |
| 0.23 | 03.12.2026 | Çeviriler (6.1a): `translation_key` ya da aynı kaynak yolu ile eşleşme, `page.translations`, `page.alternates`, `<head>`'de ve site haritasında `hreflang` |
| 0.24 | 03.12.2026 | Sayfanın dili Typst'e `text.lang` ve `text.region` varsayılanı olarak verilir (6.1b) |
| 0.25 | 03.12.2026 | Dil bazında ayarlar (6.1c): `[lang.<kod>]` ile `title` ve menüler; `site` her dilde kendi değerleriyle |
| 0.26 | 03.12.2026 | Arayüz sözcükleri (6.1d): `i18n/<dil>.toml` (site, tema, gömülü), `t()`, `date` filtresinde ay adları ve `padding:none`, şablonlarda `home`; gömülü 404 her dilde |
| 0.27 | 03.12.2026 | Çok dillilik tamam (6.1e): örnek sitede `[lang.en]`, dile göre tarihler, bağlı liste sayfaları; kullanım belgeleri |
| 0.28 | 03.12.2026 | Site içi arama (6.2): Pagefind kütüphane olarak, `/pagefind/` altında dil başına indeks, `tfw/search.html` (Component UI), `data-pagefind-body`; CSP'de `'wasm-unsafe-eval'`, arama dosyaları için önbellek kuralı; `deny.toml`'da BlueOak-1.0.0 |
| 0.29 | 03.12.2026 | Depo SHA-256'dan SHA-1'e çevrildi (Coolify yalnızca 40 haneli commit kimliği tanıyor); yayın notları güncellendi |
| 0.30 | 03.12.2026 | Open Graph görselleri (6.3): `og.typ` (site, tema, gömülü), `@tfw/web` verisiyle sayfa düzeninde dizilip `typst-render` ile 1200 × 630 PNG; `/og/` altında özetli adlar, `.tfw/cache/og/` önbelleği; derleme döngüsü çıktı tipine göre genel |
| 0.31 | 03.12.2026 | MathML (6.4): denklemler Typst'in matematik IR'ından MathML Core'a; çevrilemeyen denklem SVG'ye düşer; `[build] math`; New Computer Modern Math WOFF2 ve stil dosyası yalnızca matematik içeren sayfalarda (`page.math`); KR-6 kabul edildi |
| 0.32 | 04.12.2026 | PDF sürümleri (6.5): `typst-pdf`; sayfa tfw'nin yazdığı ana dosyaya `#include` edilir, `templates/pdf.typ` (`template(body)`) ya da `@tfw/web`'in `pdf-template`'i; `page-link`'ler tam adres; frontmatter `pdf`; `page.pdf`; `/yazilar/ilk/ilk.pdf`; Open Graph ve PDF önbelleği ortak kayıt biçimi |
| 0.33 | 04.12.2026 | Hazır sürümler (6.6): `cargo-dist` 0.34 ile beş hedef, kurulum betikleri, GitHub Release; `ghcr.io/efe-clk/tfw` imajı (x86_64 + ARM64, herkese açık) sürüm programlarından; lisans bildirimleri (`licenses/`, `cargo-about`); `CHANGELOG.md`; KS-6, V-6, V-7 depo herkese açık olduğu için güncellendi |
| 0.34 | 04.12.2026 | `v0.1.0` yayınlandı (yayın işinin Docker adımı `contents: read` izni de almalı). Örnek site tfw'nin rehberi olarak yeniden yazıldı (6.7): ağırlık ve tarih sıralı iki koleksiyon, `slug`, `_ortak.typ`, sayfanın kendi şablonu (`home.html`), sitenin i18n sözcükleri, `footer` menüsü, `staging` profili, SVG'ye düşen denklem |
| 0.35 | 04.12.2026 | Geçiş 3: geçiş 1'de hata verip geçiş 2'de derlenen sayfa artık koleksiyonlarda ve öteki sayfaların site verisinde yer alıyor (eskiden sessizce düşüyordu) |
| 0.36 | 04.12.2026 | Plan tamamlandı (Blueprint onayı işaretlendi). Lisans: `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`); tema ve `@tfw/web` dahil |
| 0.37 | 04.12.2026 | Faz 7–9 eklendi (sıra sahibinden: önce Typst kapsamı). KR-5 değişti: yazı biçimleri (renk, boyut, yazı tipi dahil) taşınacak |
| 0.38 | 04.12.2026 | 7.1: standart kütüphanenin her öğesi için karar tablosu (`convert/coverage.rs`, Typst yükseltmesinde yeni öğeyi yakalar) ve `coverage.typ` anlık görüntüsü; bulunan eksikler 7.2 ve 7.5'e eklendi |
| 0.39 | 04.12.2026 | 7.2: `hide` ve `pdf.attach` paragrafı bölmüyor, `pdf.artifact` ekran okuyucudan gizli HTML, boşluktan ibaret paragraf atılıyor. `#title()`'ın `<h1>`'i bilinçli; temanın başlığıyla çakışması tema konusu |
| 0.40 | 04.12.2026 | 7.3: liste numara biçimleri (`type` ya da Typst'in hesapladığı işaret metni) ve özel liste işaretleri; iç içe listelere derinlik ve üst numaralar aktarılıyor |
| 0.41 | 04.12.2026 | 7.4: yazı biçimleri taşınıyor (KR-5 değişikliği): `<b>`, `<i>`, `<span style lang>`; yerleşik show-set stilleri (başlık boyutu vb.) çıkarılıyor. Tek renk açık ve koyu şemada birden AA karşıtlığı veremez; belgelendi |
| 0.42 | 04.12.2026 | 7.5a: hizalama: paragraf, başlık ve hücrelerde `text-align` (dikey hizalama ve Typst'in yerleşik hizaları taşınmaz) |
| 0.43 | 04.12.2026 | 7.5b: `block`/`box`/`pad` görünüşü `style` ile, `stack` flexbox, `place` akışta; ikisi de artık SVG değil |
| 0.44 | 05.12.2026 | 7.5c: blok SVG'lerin çerçevesi şekillerin kenarlığını içine alacak kadar büyür; satır içi SVG'ler Typst gibi taşar |
| 0.45 | 05.12.2026 | 7.6: matematikte metin öğeleri, bağlantılar, kutular, şekiller ve eğik kesir MathML'de; denklem `paged` hedefiyle çözülür, yazı biçimi MathML öğelerine CSS; denklemi çevreleyen yazı rengi `<math style>` |
| 0.46 | 05.12.2026 | 7.6a: `default` teması: `div.math` dikeyde kaydırmaz (`overflow-y: hidden`, küçük iç boşluk); uzun denklemler yatayda kaydırılmaya devam eder |
| 0.47 | 05.12.2026 | 7.7: Typst'in `html` modülü (`html.elem`, `html.frame`, `html.div` …); KR-1 daraltıldı: öğe tanımları `typst-html`'den, HTML'i yine tfw yazar; `<script>`/`<style>` metni kaçışlanmaz ama öğeyi kapatamaz; `<html>`/`<head>`/`<body>` şablonların; PDF'te ve denklemde öğenin içeriği gösterilir |
| 0.48 | 05.12.2026 | 7.8: PDF görseller `<img>` olarak SVG'ye, ham piksel görseller PNG'ye çevrilip `/_tfw/generated/` altında yayınlanır (`typst_svg::WebImage`); önceki "tarayıcıda gösterilemez" uyarısı kalktı |
| 0.49 | 05.12.2026 | Faz 8 adımları yazıldı. 8.1: `tfw_typst::catch_panic` (`guard.rs`): sayfa derleme, PDF ve Open Graph görseli Typst'te ya da çeviricide çökerse (panik) o işin hatası olur (yeri ve "bildirin" ipucuyla); yakalanan panik ekrana basılmaz. `tfw dev`'in yeniden derlemesi de korunur |
| 0.50 | 05.12.2026 | 8.2: rastgele girdi testleri (`proptest`): `tfw-typst/tests/random.rs` rastgele ve bozulmuş sayfalar (çökme yok, HTML tarayıcıda aynı ağaç, her seferinde aynı çıktı); `tfw-site/tests/random.rs` bozulmuş/rastgele `site.toml` ve frontmatter (çökme yok, çıktı klasörü dışına yazma yok). Bulunanlar: `tfw_html::repair_nesting` geçişi (yazı içindeki blok öğeler yazıyı keser, iç içe bağlantı ve denklem metnindeki bloklar yalnız içerikleriyle kalır); çeviricide 72 derinlik sınırı, aşılınca sayfanın dönüşümü durur; motorun `Route`'u kökün altında (`Route::extend(..).unnested()`), böylece Typst'in show kuralı sınırı çalışır; başlıktaki `outline` hata; tekrarlanan `id` numaraları doğrusal; `\r` `\n` olarak yazılır; sayfa iş parçacıklarına 8 MiB yığın |
| 0.51 | 05.12.2026 | 8.3: Typst'in test takımı taraması (`scripts/typst-suite.sh`, `tests/typst_suite.rs`) ve haftalık `stability.yml` (takım + 5000 rastgele deneme); ilk taramada çökme yok. §Test'e rastgele girdi ve takım maddeleri eklendi |
| 0.52 | 05.12.2026 | 8.4: 1.000 sayfalık hız ölçümü (`tfw-cli/tests/speed.rs`, haftalık `stability.yml` işi, sınırlar ve iş özeti); planlanan `criterion` benchmark'ı yerine bu test. İlk ölçüm ve bulgu §Test'te: FOG-2 1.000 sayfada karşılanmıyor, darboğaz her derlemede baştan kurulan arama dizini. Testin ayarları `TFW_` ile başlamaz (tfw bunları `site.toml` ayarı sayar) |
| 0.53 | 05.12.2026 | macOS ve Windows bırakıldı (sahibinin kararı: tfw kendi kullanımı için, Linux'ta): CI'daki `platforms` işi, sürüm hedefleri ve PowerShell kurulum betiği kaldırıldı; PLAN 8.5 çıkarıldı. Koddaki Windows uyumluluk ayrıntıları (yollarda `/`) zararsız olduğu için kaldı |
| 0.54 | 06.12.2026 | Faz 9 TypeScript oldu (sahibinin isteği: tam özellikli TypeScript); "gerçek site ve hız" Faz 10'a kaydı. CMS / yönetim paneli fikri sahibinin kararıyla bırakıldı |
| 0.55 | 06.12.2026 | 9.1: KR-13 (betikler: TypeScript 7'nin kendi `tsc`'si derler ve denetler, `rolldown` birleştirir ve küçültür; `tsc` npm'den sabit sürüm ve sha512 ile indirilir) |
| 0.56 | 06.12.2026 | 9.2: TypeScript'in temel derlemesi (§7.4): `tsc` denetler ve derler, `rolldown` her giriş dosyasını birleştirip küçültür; `asset('js/main.ts')` → `assets/js/main.<özet>.js`. `rust-version` 1.95 (`oxc_resolver` 11.24.3); CI indirilen TypeScript'i önbellekte tutar; `arbitrary_precision`'sız `rolldown_common` yaması (`third_party/`, KR-13) |
| 0.57 | 06.12.2026 | 9.3: Gelişmiş paketleme (§7.4): girişler tek `rolldown` çalıştırmasında; ortak ve `import()` kodu `assets/chunks/`'ta; `script()` şablon işlevi `modulepreload` bağlantılarını yazar; `new URL("./is.ts", import.meta.url)` ile worker'lar (iç `Workers` eklentisi); JSON içe aktarma ve `new URL` ile WebAssembly |
| 0.58 | 06.12.2026 | 9.4: Betik ayarları (§7.4): sitenin `tsconfig.json`'u (`--listFilesOnly` ile denetim, `--showConfig` ile okuma; `paths` hem `tsc`'ye hem `rolldown`'a), TSX, `import.meta.env` (`[scripts] env` + `TFW_ENV`, `DEV`, `BASE_URL`), `[scripts] minify` |
| 0.59 | 06.12.2026 | 9.5: npm paketleri (§7.4, KR-13): `node_modules/`'tan paketler, `process.env.NODE_ENV`, `scripts-licenses.txt`; Node.js'siz kurucu (`tfw install`/`add`/`remove`) npm'in `package-lock.json`'unu okur ve yazar, derleme `node_modules/`'u kilitten kurar. Geliştirme profilinde bağımlılıklar hata ayıklama bilgisiz derlenir (`target/debug` 399 GB'a çıkmıştı) |
| 0.60 | 06.12.2026 | 9.6: Tür denetimi (§7.4): `[scripts] typecheck` (`"auto"`, `"always"`, `"off"`) (`auto`: `tfw dev`'de tür hataları uyarı), `tfw new` başlangıç `tsconfig.json`'u, düzenleyiciler için `.tfw/scripts/env.d.ts`, Docker imajında `tsc` |
| 0.61 | 06.12.2026 | 9.7: `tfw dev` ve betikler (§7.4): girdileri değişmeyen betikler yeniden derlenmez, geliştirmede kaynak haritaları; kilit dosyasının her derlemede yeniden yazılmasından doğan sonsuz yeniden derleme düzeltildi |
| 0.62 | 06.12.2026 | 9.8: Sayfaya özel betikler (§7.4): `@tfw/web`'de `script()` ve `data()`, frontmatter'da `scripts`, betiklerde `import { data } from "tfw"` |
| 0.63 | 06.12.2026 | 9.9: Betiklerde SRI (`[scripts] integrity`), yoldan bağımsız aynı çıktı, derlenen betikler `.tfw/cache/scripts/`'te (§7.4) |
| 0.64 | 06.12.2026 | 9.10: `docs/scripts.md`, showcase betikleri, tekrarlanan betik/parça etiketlerinin atılması, gerçek tarayıcıda CSP ile test (§7.4) |
| 0.65 | 06.12.2026 | 10.1: Taksonomi başlığı (`[taxonomies] <ad> = { title = … }`, tek metin ya da dil başına); liste sayfası, gezinti yolu, dil bağlantıları ve şablonlardaki `taxonomy.title` bunu kullanır |
| 0.66 | 06.12.2026 | 10.2: Arama dizini önbelleği (`.tfw/cache/search.bin`) ve `tfw dev`'de arkada kurulan dizin (`SearchIndex::Later`, §Arama) |
| 0.67 | 06.12.2026 | 10.3: `tfw dev`'de şablon sonuçlarının yeniden kullanımı (`Reuse`, §9.2), dizini okuyan sayfaların da önbelleğe alınması (§8.2), sayfa başına işlerin paralelleşmesi |
| 0.68 | 06.12.2026 | 10.4: Yalnızca CSS değişince `css` olayı ve sayfayı yenilemeden stil değişimi (§7.5); verisiz SSE olaylarının tarayıcıda yok sayılması hatası düzeltildi |
| 0.69 | 06.12.2026 | 10.5: Faz 10 sonrası hız ölçümü (§Test): `tfw dev` p95 1.000 sayfada 0,22 s (GitHub 0,36 s), FOG-2 karşılandı; `LIMITS` düşürüldü |
| 0.70 | 07.12.2026 | Faz 11 (kararlılık, yeniden) yazıldı. 11.1: çökme koruması `tfw_html::guard`'a taşındı (`tfw_typst::catch_panic` onu kullanır); CSS, görseller, npm, betikler, şablonlar ve arama dizini de korunuyor; `TEST_TFW_CRASH` ile denenir (§Test) |
| 0.71 | 07.12.2026 | 11.2: varlıklar için rastgele girdi testleri (§Test); birleştiricinin hataları artık Rust yapısı olarak değil, metin olarak gösteriliyor; CSS birleştirme hata verirse tek iş parçacığında yeniden çalışır, böylece eksik `@import`'lardan hep kaynaktaki ilki bildirilir |
| 0.72 | 07.12.2026 | 11.3: "`tfw dev` = temiz derleme" testi (§Test) |
| 0.73 | 07.12.2026 | 11.4: art arda kaydetme testleri (§Test); Faz 11 bitti |
| 0.74 | 11.12.2026 | Belge tutarlılığı: durum onaylı, depo adı `efe-clk/typeset`, KR-11'e 09.12.2026 güncellemesi (kancalar, in-process eklenti yok), §16'ya Faz 12–18 |
| 0.75 | 11.12.2026 | 12.3: crate'ler `typeset-*`; 12.4: gruplu CLI (`create`, `new page`/`new collection`, `util render`/`util highlight-css`; §10.1) |
| 0.76 | 11.12.2026 | 12.5: `tfw preview` (dist/'i Caddyfile'daki gibi sunar) ve `tfw info` (§10.1) |
| 0.77 | 11.12.2026 | 12.6–12.8: ikili `typeset` (eski adlar 0.6'ya kadar uyarıyla), `@typeset/web`, `TYPESET_*`, `.typeset/`, `~/.cache/typeset/`, imaj `ghcr.io/efe-clk/typeset`, kurulum `~/.typeset/bin`; başta ad değişikliği notu |
| 0.78 | 11.12.2026 | Faz 13 başlangıcı: KR-11'e sınır (kanca = ayrı süreç, kabuksuz, IR'ye erişim yok; TS kancaları sistemdeki Node.js/Bun/Deno ile) |
| 0.79 | 11.12.2026 | 13.4: KR-14, TypeScript kancaları (`rolldown` + `tsc`, sistemdeki Node.js/Bun/Deno, `typeset/hooks` modülü); Docker imajı `node:26-trixie-slim` tabanlı |
| 0.80 | 11.12.2026 | Eski adlar (`tfw` ikilisi, `@tfw/web`, `TFW_*`, `tfw/head.html`, `.tfw/`) kaldırıldı; iç adlar (`/assets/typeset/`, `data-typeset-script`, `typeset-data-<ad>`, betiklerin `"typeset"` modülü, `/__typeset/events`) yeni adla; belgede kalan eski adlar değişti |
| 0.81 | 11.12.2026 | Sahibin kararı: yerel yönetim paneli (`typeset admin`) Faz 19 olarak plana girdi; kapsam dışı listesi buna göre daraltıldı (06.12.2026'da bırakılan CMS fikrinin yerine) |
| 0.82 | 12.12.2026 | Faz 14 bitti: `theme.toml` ve tema ayarları, kalıtım, `typeset theme` komutları ve `typeset.lock`, `typeset dev`'de temalar, hazır `default` ve `docs` temaları |
| 0.83 | 12.12.2026 | 15.1–15.4: etkileşimli parçalar (`island()`), çalışma zamanı ve yükleme stratejileri; çerçeve yardımcıları (`typeset/islands/*`) ve KR-15 (Vue, Svelte, Solid derleyicileri ayrı süreçte) |
| 0.84 | 12.12.2026 | 15.5–15.9: `props` tür denetimi, `channel`, `typeset dev`'de parça yenileme, betik raporu ve bütçesi, kullanım kılavuzu (`docs/islands.md`) ve showcase örnekleri; Faz 15 tamamlandı |
| 0.85 | 12.12.2026 | 16.1: veri dosyaları (`data/`): `data-file()`, şablonlarda `data`, betiklerde `typeset/data/<ad>`; Faz 16'nın üç kararı öneriler yönünde alındı |
| 0.86 | 12.12.2026 | 16.2: içerik şemaları (`_collection.toml` `[schema]`, `data/<ad>.schema.toml`): `ref`, `page`, `markup`; hata yeri frontmatter alanının kendisi; `typeset new page` zorunlu alanları yazar; `CollectionPage` türleri |
| 0.87 | 12.12.2026 | 16.3: veriden sayfa (`_from_data.toml`, `_item.typ`, `item()`); 5.000 öğelik hız ölçümü |
| 0.88 | 12.12.2026 | 16.4: sorgular (`pages(…)`, `group-by`), ilişkili sayfalar, okuma süresi |
| 0.89 | 12.12.2026 | 16.5: menüler (`menus.rs`): frontmatter'dan `menu`, `weight`, `children`, `active`/`current`, Typst'te `menu()` |
| 0.90 | 12.12.2026 | 16.6: geçiş 1'de hata veren sayfanın frontmatter'ı ayrıca okunur; `datetime` türü saatsiz tarihi de kabul eder; showcase'de veri, şema, sorgu ve arşiv |
| 0.91 | 12.12.2026 | 19.1: yönetim paneli (KR-16, §7.8, `typeset-admin`); kapsam dışı ve V-2 güncellendi; dev sunucusu `DevServer` oldu, izleme ilk derlemeden önce başlıyor, `node_modules/` izlenmiyor, Ctrl+C açık sekmeyi beklemiyor |

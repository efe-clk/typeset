# Faz 19 — Yönetim paneli: `typeset admin`

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 16; şema motoru, tema ayarları ve veri dosyaları paneldeki formların temelidir. 1.0'dan (Faz 17) sonra bir küçük sürüm (1.x) özelliği olarak gelir.

## Karar ve sınır

Sahibin kararı (11.12.2026): gelişmiş, kapsamlı, ayrıntılı ve işlevsel bir web arayüzlü yönetim paneli yapılacak. Bu karar, 06.12.2026'da bırakılan CMS fikrinin yerine geçer.

Panel Typeset'in temel ilkelerini bozmaz:

- **Çıktı yine statik site.** Panel yalnızca sitenin dosyalarını düzenler: `content/`, `data/`, `site.toml`, `static/`, tema ayarları. Yayındaki sitede panel yoktur.
- **Veritabanı yok.** Gerçek kaynak dosyalar ve git'tir. Panelin kendi tercihleri (açık sekmeler, son dosyalar) `.typeset/admin/`'de durur.
- **Ayrı süreç ya da eklenti yok.** Panel `typeset` programının içindedir (yeni crate `typeset-admin`). Arayüzün dosyaları programa gömülür.
- **Varsayılan olarak yerel.** Panel `127.0.0.1`'de açılır, yalnızca o makineden ulaşılır. Sunucuda çalışması (karar 1) ayrı ve bilerek açılan bir kiptir (19.12).
- **Tasarım:** sahibin isteğiyle arayüz `/awwwards-web-designer` skill'iyle tasarlanır ve yapılır (19.2). Görsel kalite yüksek olur; ama bu bir iş aracıdır: hız, okunurluk ve klavyeyle kullanım süsten önce gelir.

## Sahibin kararları (12.12.2026)

1. **Panel nerede çalışır?** Sahibin bilgisayarında **ve sunucuda** (telefondan, başka bilgisayardan). Önce yerel panel biter (19.1–19.11), sunucu kipi üstüne eklenir (19.12): giriş, oturum, HTTPS. Yerel panelin her parçası sunucu kipine uyacak biçimde yazılır; tek kullanıcı vardır, hesap ve rol yoktur.
2. **Düzenleyici:** Typst kaynağı için kod düzenleyici, yanında canlı önizleme. Frontmatter, veri ve ayarlar için şemadan üretilen formlar; görsel, bağlantı, tablo ve şekil eklemek için yardımcılar. Word benzeri (WYSIWYG) düzenleyici yok.
3. **Panelin dili:** Türkçe ve İngilizce. İlk açılışta tarayıcının dili, sonra panelden seçilen.

## Hedef kullanım

```sh
typeset admin            # paneli tarayıcıda açar: http://127.0.0.1:1112/?key=…
                         # site, typeset dev gibi http://127.0.0.1:1111/ adresindedir
typeset admin --port 4000 --site-port 4001 --no-open
```

`typeset admin`, `typeset dev`'in yaptığı her şeyi yapar (canlı yenileme, hata ekranı) ve üstüne paneli açar. Tek süreç, tek izleyici, tek derleme. Taslaklar ve ileri tarihli yazılar önizlemede görünür.

Panelin adresi sitenin adresinden **ayrıdır** (başka kapı numarası). Aynı adreste olsalardı sitenin kendi betikleri ve npm paketleri paneli kullanabilir, `[hooks]` üzerinden bilgisayarda program çalıştırabilirdi.

## Adımlar

### 19.1 Mimari ve temel

- [x] ARCHITECTURE: KR-16 ve §7.8; "Kapsam dışı" ile V-2 güncellendi. CLAUDE.md'deki katman listesine `typeset-admin` eklendi.
- [x] Crate `typeset-admin`:
  - HTTP API (axum, `typeset-server`'ın yanında), JSON, sürümlü (`/api/v1/…`, panelin kendi adresinde).
  - `typeset-site`'ın açık API'sini kullanır; Typst türü dışarı sızmaz (mevcut kural).
  - Panel ilk derlemeyi beklemeden açılır; izleyici de ilk derlemeden önce başlar (derleme sürerken yapılan değişiklik kaçmaz).
- [x] Arayüzün teknik temeli:
  - `ui/`: TypeScript + Preact, Typeset'in kendi rolldown hattıyla derlenir. Derlenmiş dosyalar (`bundle/`) `include_bytes!` ile programa gömülür.
  - Karar: derlenmiş paket **depodadır**, `tests/bundle.rs` güncel olduğunu denetler ve `UPDATE_BUNDLE=1` ile yeniler. `build.rs`'in derlemesi reddedildi: Typeset'i derlemek ağ (TypeScript, npm) isterdi ve rolldown iki kez derlenirdi.
  - Programın boyutuna etkisi (hedef: +2 MB'tan az): temel +0,68 MB (102,87 → 103,56 MB); asıl ölçüm arayüz bitince (19.11).
- [x] Güvenlik:
  - Yalnızca `127.0.0.1`'e bağlanır; sitenin adresinden ayrı bir adrestedir.
  - Her açılışta rastgele bir anahtar üretilir (bağlantıda; sonra oturum çerezinde, `HttpOnly`, `SameSite=Strict`).
  - Her istekte `Host` denetlenir (DNS rebinding). API'de `Sec-Fetch-Site` (sitenin betikleri aynı makinenin başka kapısıdır, çerez gider). Durum değiştiren istekte ayrıca `Origin` ve oturumun belirteci.
  - Bütün dosya yolları site köküne hapsedilir: `..`, sembolik bağ ve mutlak yol reddedilir; kaçışı çekirdek de engeller (`openat2`, `RESOLVE_BENEATH`).
  - `.git/`, `.typeset/`, `node_modules/`, `dist/` ve kökteki gizli dosyalar ne okunur ne yazılır.
  - Panelin kendi CSP'si katıdır (`default-src 'none'`).
- [x] Eşzamanlı değişiklik (sunucu tarafı):
  - Her dosya okunurken içerik özeti alınır. Kaydederken disk değişmişse (dışarıdaki düzenleyici ya da git) yazılmaz; panel diskteki sürümü alır. Çakışma ekranı (fark, birleştir, birini seç) düzenleyiciyle gelir (19.5).
  - Kaydetme tek adımdır (geçici dosya, yeniden adlandırma); derleme yarım dosya görmez, dosyanın izinleri korunur.
  - İzleyici, paneli dışarıdan gelen değişikliklerden anında haberdar eder (SSE).
- [x] Testler: `crates/typeset-admin/tests/api.rs` (her uç nokta, yol hapsi, anahtar/`Origin`/`Host`, çakışma, olaylar); `crates/typeset-cli/tests/admin.rs` gerçek Chromium'da (`tests/common/cdp.rs`: tarayıcıyı süren küçük yardımcı).

### 19.2 Tasarım (`/awwwards-web-designer`)

- [x] Uygulamadan önce skill ile panelin tasarım dili çıkarılır ([plan](../decisions/19-admin-design.md)):
  - Yazı tipleri, renk sistemi (koyu ve açık), boşluk ölçeği, hareket ilkeleri, simgeler.
  - Ana ekranların taslakları: pano, içerik ağacı, düzenleyici + önizleme, medya, ayarlar, yayımlama.
- [x] Tasarım belirteçleri (tokens) tek bir dosyada tutulur (`ui/assets/css/_tokens.css`); bileşen kütüphanesi bunlardan yapılır (`_parts.tsx`, `_shell.tsx`, `_parts.css`).
- [x] Hareket anlam taşır (geçiş, durum değişimi) ve `prefers-reduced-motion`'a uyar.
- [x] Erişilebilirlik: WCAG 2.2 AA, tam klavye kullanımı, odak görünürlüğü, ekran okuyucu etiketleri.
- [x] Sahibe tasarım önizlemesi gösterilir; onay alınmadan 19.3'e geçilmez (onaylandı).

### 19.3 Pano

- [x] Sitenin durumu:
  - Son derleme: süre, sayfa sayısı, hata ve uyarılar (tıklanınca ilgili düzeltme satırı açılır).
  - Taslaklar ve ileri tarihli yazılar.
  - Git durumu: değişen dosyalar, gönderilmemiş commit'ler, son yayımlar.
- [x] Sağlık:
  - Kırık bağlantılar, erişilebilirlik sorunları (`a11y.rs`).
  - Eksik özet ya da paylaşım görseli olan sayfalar (alt metin ve özet yerinde yazılıp geri alınır).
  - Eksik çeviriler, büyük görseller, JS bütçesini aşan sayfalar (15.8).
  - Son kancaların sonucu.
- [x] Hızlı işlemler: yeni yazı, siteyi denetle, siteyi aç (derleme/yayımla ekranı 19.9'da).

### 19.4 İçerik yönetimi

- [ ] İçerik ağacı:
  - Koleksiyonlar, klasörler ve diller; arama ve süzgeçler (taslak, etiket, dil, tarih).
  - Liste ve tablo görünümü; sütunlar şemadan.
- [ ] Sayfa işlemleri:
  - Oluştur (şablon ve koleksiyon şemasından iskeletle), çoğalt, yeniden adlandır, taşı, sil (çöp kutusuna, geri alınabilir).
  - **Taşıma ve yeniden adlandırma eski adresi `aliases`'a kendiliğinden ekler**, siteye içeriden verilen bağlantıları günceller (onayla).
  - Toplu işlem: etiket ekle/kaldır, taslak yap/yayımla, taşı.
- [ ] Taslak ve zamanlama: yayın tarihi seçici; "şu tarihte yayımlanacak" listesi.
- [ ] Çeviriler:
  - Sayfa × dil matrisi: eksik olanlar görünür.
  - "Çevirisini başlat": `translation_key` ile bağlı yeni dosya.

### 19.5 Düzenleyici

- [ ] Kod düzenleyici: CodeMirror 6 (npm, panel paketine girer).
  - Typst sözdizimi renklendirmesi (Typeset'in mevcut renklendirme dilbilgisinden ya da bir Lezer dilbilgisinden).
  - Otomatik girinti, ayraç eşleme, katlama, çoklu imleç, ara/değiştir.
- [ ] Tanılar satır içinde: Typst ve Typeset hataları kaydetmeden, yazarken (dev derleyicisiyle, gecikmeli). Hata listesi ve "sonraki hata".
- [ ] Canlı önizleme:
  - Yan panelde, kaydetmeden (taslak içerik bellekte derlenir, diske yazılmaz).
  - Kaydırma senkronu (kaynak satırı ↔ HTML öğesi).
  - Cihaz genişliği seçici; koyu/açık; PDF önizlemesi.
- [ ] Tamamlama ve yardımcılar:
  - `@typeset/web` işlevleri, `page-link` için sayfa seçici.
  - Görsel ekle (medyadan), tablo oluşturucu, kod bloğu, matematik (canlı formül önizlemesi).
  - Typst etiketleri ve çapraz başvurular için tamamlama.
- [ ] Frontmatter formu:
  - Koleksiyon şemasından (Faz 16): tarih seçici, etiket seçici (var olan terimlerden), `enum`, `ref` seçici, görsel seçici.
  - Form ↔ kaynak iki yönlü: form değişince yalnızca `#metadata` bloğu yeniden yazılır, gerisine dokunulmaz.
- [ ] Kaydetme:
  - Otomatik kayıt (ayarlanabilir) ve elle kayıt (Ctrl+S).
  - Oturum içi geri alma geçmişi.
  - Kaydedilmemiş değişiklik uyarısı.
- [ ] Odak modu, kelime sayısı, okuma süresi.

### 19.6 Medya kitaplığı

- [ ] Yükleme: sürükle-bırak, çoklu dosya. Hedef: sayfanın klasörü ya da `static/`.
- [ ] Hangi sayfaların hangi görseli kullandığı (geriye dönük kullanım).
- [ ] Kullanılmayan dosyalar listesi.
- [ ] Görsel varyantlarının önizlemesi (`[images]` genişlikleri, AVIF/WebP); boyut uyarıları.
- [ ] Alt metin denetimi: alt metni olmayan görseller listelenir ve panelden eklenir.
- [ ] Kırpma ve odak noktası yok; özgün dosya değiştirilmez.

### 19.7 Veri, taksonomi ve menüler

- [ ] Veri dosyaları (Faz 16):
  - Şemadan form ya da tablo düzenleyici; CSV için tablo.
  - Doğrulama yazarken yapılır.
  - Biçim korunur: TOML'da yorumlar ve sıra (`toml_edit`).
- [ ] Taksonomiler: terimler, sayfa sayıları; terimi yeniden adlandır, birleştir, sil (bütün sayfalarda, önizlemeli).
- [ ] Menüler: sürükle-bırak sıralama, alt menüler, dil başına menüler; `site.toml`'a yorumlar korunarak yazılır.

### 19.8 Ayarlar, tema ve paketler

- [ ] `site.toml` formu, bölümlere ayrılmış (genel, diller, derleme, görseller, betikler, kancalar, profiller):
  - Yazarken doğrulama; her alan için `docs/configuration.md`'den kısa açıklama.
  - "Ham TOML" sekmesi: aynı dosyayı kod olarak düzenleme.
- [ ] Tema (Faz 14):
  - Kurulu tema, sürüm, kaynak.
  - Tema ayarları formu (şemadan) ve canlı önizleme.
  - Tema yükleme ve güncelleme: farkın görsel gösterimi, ezilen dosyaların uyarısı.
  - `eject`.
- [ ] npm paketleri: liste, ekle, kaldır, güncellenebilir paketler (`typeset add/remove` ile aynı yol).
- [ ] Kancalar: tanımlı kancalar, son çalışma sonuçları ve süreleri; elle "şimdi çalıştır".

### 19.9 Derleme, denetim ve yayımlama

- [ ] Derleme:
  - "Derle" düğmesi; ilerleme, sonuç raporu (sayfa sayısı, süre, boyutlar, en ağır sayfalar).
  - "Önizle" (`typeset preview` gibi, yeni sekmede).
- [ ] Denetim: `typeset check` ve `typeset doctor` sonuçları; her bulgu tıklanınca dosya ve satır açılır.
- [ ] Git (sistemdeki `git`):
  - Değişen dosyalar ve satır satır fark.
  - Dosya seçerek commit (iletiyi panel önerir, sahibi düzenler).
  - Gönder, çek; dal adı.
  - Sayfa geçmişi (o dosyanın commit'leri) ve eski sürüme geri dönme.
- [ ] Yayımla akışı:
  1. Denetim yapılır; hata varsa durur.
  2. Commit atılır.
  3. Gönderilir.
  4. İsteğe bağlı olarak dağıtım tetiklenir: `site.toml` `[admin] deploy_hook = "<adres>"` (ör. Coolify'ın dağıtım webhook'u). Adres panelde gizli tutulur, git'e yazılmaz (`.typeset/admin/secrets.toml` ya da ortam değişkeni).
- [ ] Tehlikeli işlemler (silme, eski sürüme dönme) onay ister ve geri alınabilir olur. Zorla gönderme (force push) hiç yapılmaz.

### 19.10 Gezinme ve verimlilik

- [ ] Komut paleti (Ctrl+K): her sayfaya, ayara ve işleme ulaşma; bulanık arama.
- [ ] Klavye kısayolları ve kısayol listesi (`?`).
- [ ] Son açılanlar, sekmeler, bölünmüş görünüm.
- [ ] Bildirimler: derleme bitti, dışarıdan değişiklik, yayımlama sonucu.
- [ ] Panel dili: Türkçe ve İngilizce (karar 3); panelin kendi i18n dosyaları.
- [ ] Büyük sitede hız: 5.000 sayfalık sitede panel 1 saniyeden kısa sürede açılır; listeler sanal kaydırmalı; API sayfalı.

### 19.11 Belgeler ve yerel panelin kapanışı

- [ ] `docs/admin.md` (yeni): açmak, ekranlar, düzenleyici, medya, yayımlama, güvenlik (neden yerel, anahtar), kısayollar.
- [ ] `docs/commands.md`: `typeset admin`.
- [ ] `docs/reference/surface.md`: `typeset admin` ve `[admin]` ayarları. Panel API'si **iç** kabul edilir; kararlı değildir.
- [ ] README'ye kısa tanıtım ve ekran görüntüsü.
- [ ] `typeset admin` `--help`'te görünür olur (o zamana kadar gizlidir; `tests/surface.rs` anlık görüntüsü).

### 19.12 Sunucu kipi

Aynı panel, sitenin deposunun bir kopyasının durduğu sunucuda; tarayıcıdan her yerden ulaşılır. Ayrıntılar bu adımın başında ARCHITECTURE'a yazılır; taslak:

- [ ] Giriş:
  - Tek sahip. Parola yalnızca özet olarak tutulur (argon2id); komutla belirlenir, düz metin hiçbir yere yazılmaz.
  - İkinci adım: tek kullanımlık kod (TOTP) ya da geçiş anahtarı (WebAuthn).
  - Art arda yanlış denemede artan bekleme.
- [ ] Oturum: süresi ve boşta kalma sınırı olan, sunucu yeniden başlayınca da süren oturumlar; açık oturumların listesi, uzaktan kapatma, bütün oturumlardan çıkış.
- [ ] HTTPS: vekil sunucunun (Traefik, Caddy, Cloudflare Tunnel) arkasında çalışır. Adresi (`https://panel.ornek.com`) açıkça verilir; HTTPS değilse açılmaz. Çerez `Secure` ve `__Host-` önekli.
- [ ] Önizlemenin ayrı adresi vardır ve o da oturum ister (taslaklar görünür).
- [ ] Sunucuda `[hooks]` ve `package.json` panelden değiştirilemez (sunucuda açıkça izin verilmedikçe): çalınan bir oturum program çalıştıramasın.
- [ ] Git: sunucudaki kopya çekilir ve gönderilir (dağıtım anahtarı sunucudaki gizli ayardan); gönderilmemiş değişiklik uyarısı.
- [ ] Docker: `ghcr.io/efe-clk/typeset` imajıyla, kalıcı bir klasörle; Coolify'da kurulum adım adım belgelenir.
- [ ] Telefon: bütün ana akışlar 390 px genişlikte kullanılabilir.
- [ ] Olay kaydı: girişler, yazılan dosyalar, yayımlar.
- [ ] Güvenlik gözden geçirmesi (OWASP ASVS; kimlik doğrulama, oturum, erişim bölümleri).

## Testler

- [ ] API testleri (`crates/typeset-admin/tests/`):
  - Her uç nokta.
  - Yol hapsi: `../`, sembolik bağ, `.git/`.
  - Anahtar ve `Origin` denetimi.
  - Çakışma algılama.
  - Frontmatter yazımının kaynağın geri kalanını değiştirmemesi (anlık görüntü).
  - TOML yorumlarının korunması.
  - Taşımada `aliases` ve bağlantı güncellemesi.
- [ ] Arayüz birim testleri: bileşenler ve form üretimi (şemadan).
- [ ] Chromium uçtan uca testleri (mevcut Chromium düzeniyle):
  - Yeni yazı → düzenle → önizleme güncellenir → kaydet → derle.
  - Medya yükle ve sayfaya ekle.
  - Ayarı değiştir → site yenilenir.
  - Commit akışı (yerel geçici git deposunda, ağsız).
  - Panelde erişilebilirlik denetimi (axe-core kuralları ya da mevcut `a11y.rs`).
  - Klavyeyle bütün ana akışlar.
- [ ] Hız testi: 5.000 sayfalık sitede açılış ve arama süresi.
- [ ] Güvenlik denetimi: OWASP ASVS'nin yerel uygulama için geçerli maddeleri gözden geçirilir; sonuç `docs/admin.md`'nin güvenlik bölümüne yazılır.

## Çıkış kriteri

- Sahibi hiç terminal açmadan şunları yapabiliyor:
  - Yeni yazı oluşturmak, Typst'i canlı önizlemeyle düzenlemek, görsel eklemek.
  - Frontmatter'ı formla doldurmak, veriyi ve menüleri düzenlemek, tema ayarlarını değiştirmek.
  - Siteyi denetleyip yayımlamak.
- Panel yerelde ve sunucuda güvenli ve hızlı; erişilebilirlik denetiminden temiz geçiyor.
- Sunucu kipinde aynı işler telefondan da yapılabiliyor; giriş yapmadan hiçbir bilgi görünmüyor.
- Paneli hiç açmayan sitenin derlemesi ve çıktısı bayt bayt aynı.

## Kapsam dışı

- Birden çok kullanıcı: hesaplar ve roller.
- Veritabanı.
- Word benzeri WYSIWYG Typst düzenleyici (karar 2).
- Gerçek zamanlı ortak düzenleme.
- Görsel düzenleme (kırpma, filtre).

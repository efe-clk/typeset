# Faz 19 — Yönetim paneli: `typeset admin`

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 16; şema motoru, tema ayarları ve veri dosyaları paneldeki formların temelidir. 1.0'dan (Faz 17) sonra bir küçük sürüm (1.x) özelliği olarak gelir.

## Karar ve sınır

Sahibin kararı (11.12.2026): gelişmiş, kapsamlı, ayrıntılı ve işlevsel bir web arayüzlü yönetim paneli yapılacak. Bu karar, 06.12.2026'da bırakılan CMS fikrinin yerine geçer.

Panel Typeset'in temel ilkelerini bozmaz:

- **Çıktı yine statik site.** Panel yalnızca sitenin dosyalarını düzenler: `content/`, `data/`, `site.toml`, `static/`, tema ayarları. Yayındaki sitede panel yoktur.
- **Veritabanı yok.** Gerçek kaynak dosyalar ve git'tir. Panelin kendi tercihleri (açık sekmeler, son dosyalar) `.typeset/admin/`'de durur.
- **Ayrı süreç ya da eklenti yok.** Panel `typeset` programının içindedir (yeni crate `typeset-admin`). Arayüzün dosyaları programa gömülür.
- **Varsayılan olarak yerel.** Panel `127.0.0.1`'de açılır, yalnızca o makineden ulaşılır (karar 1).
- **Tasarım:** sahibin isteğiyle arayüz `/awwwards-web-designer` skill'iyle tasarlanır ve yapılır (19.2). Görsel kalite yüksek olur; ama bu bir iş aracıdır: hız, okunurluk ve klavyeyle kullanım süsten önce gelir.

## Sahibin kararı gereken noktalar

Fazın başında sorulur. Her birinde önerilen seçenek ilk sıradadır.

1. **Panel nerede çalışır?**
   - **Önerilen:** yalnızca sahibin bilgisayarında (`typeset admin`). Panel dosyaları düzenler; "Yayımla" git'e gönderir; Coolify yeni sürümü kurar.
   - Alternatif: sunucuda da çalışsın (tarayıcıdan her yerden). Bunun için giriş, oturum ve HTTPS gerekir; tek kullanıcılı da olsa bir güvenlik yüzeyi açar. Ayrı bir alt faz olarak sonra eklenebilir.
2. **Düzenleyici türü:**
   - **Önerilen:** Typst kaynağı için güçlü bir kod düzenleyici, yanında canlı önizleme. Frontmatter, veri ve ayarlar için şemadan üretilen formlar. Görsel, bağlantı, tablo ve şekil eklemek için yardımcılar.
   - Alternatif: Word benzeri WYSIWYG düzenleyici. Typst'in her özelliğini görsel olarak düzenlemek çok büyük bir iştir ve kaynağı bozma riski taşır.
3. **Panelin dili:**
   - Önerilen: Türkçe ve İngilizce, sahibin seçimiyle.

## Hedef kullanım

```sh
typeset admin            # dev sunucusu + panel; tarayıcıda http://127.0.0.1:1111/__typeset/admin/?token=…
typeset admin --port 4000 --no-open
```

`typeset admin`, `typeset dev`'in yaptığı her şeyi yapar (canlı yenileme, hata ekranı) ve üstüne paneli açar. Tek süreç, tek izleyici, tek derleme.

## Adımlar

### 19.1 Mimari ve temel

- [ ] ARCHITECTURE'da yeni bir KR (yönetim paneli). "Kapsam dışı" listesi ve V-2 güncellenir. CLAUDE.md'deki katman listesine `typeset-admin` eklenir.
- [ ] Crate `typeset-admin`:
  - HTTP API (axum, `typeset-server`'ın yanında), JSON, sürümlü (`/__typeset/admin/api/v1/…`).
  - `typeset-site`'ın açık API'sini kullanır; Typst türü dışarı sızmaz (mevcut kural).
- [ ] Arayüzün teknik temeli:
  - TypeScript + Preact, Typeset'in kendi rolldown hattıyla derlenir. Derlenmiş dosyalar `include_bytes!` ile programa gömülür.
  - Derleme yöntemi denenip ARCHITECTURE'a yazılır. Seçenekler:
    - `build.rs`, `typeset-assets`'i build-dependency olarak kullanır.
    - Ya da derlenmiş paket depoya konur ve CI güncel olup olmadığını denetler.
  - Programın boyutuna etkisi ölçülür (hedef: +2 MB'tan az).
- [ ] Güvenlik:
  - Yalnızca `127.0.0.1`'e bağlanır.
  - Her açılışta rastgele bir anahtar üretilir (adreste, sonra çerezde `HttpOnly`, `SameSite=Strict`).
  - Durum değiştiren her istekte `Origin` ve anahtar denetlenir (CSRF).
  - Bütün dosya yolları site köküne hapsedilir: `..`, sembolik bağ ve mutlak yol reddedilir.
  - `.git/`, `.typeset/` ve `node_modules/` yazılamaz.
  - Panelin kendi CSP'si katıdır.
- [ ] Eşzamanlı değişiklik:
  - Her dosya okunurken içerik özeti alınır. Kaydederken disk değişmişse (dışarıdaki düzenleyici ya da git) çakışma ekranı açılır: fark gösterilir, birleştirilir ya da biri seçilir.
  - İzleyici, paneli dışarıdan gelen değişikliklerden anında haberdar eder.

### 19.2 Tasarım (`/awwwards-web-designer`)

- [ ] Uygulamadan önce skill ile panelin tasarım dili çıkarılır:
  - Yazı tipleri, renk sistemi (koyu ve açık), boşluk ölçeği, hareket ilkeleri, simgeler.
  - Ana ekranların taslakları: pano, içerik ağacı, düzenleyici + önizleme, medya, ayarlar, yayımlama.
- [ ] Tasarım belirteçleri (tokens) tek bir dosyada tutulur; bileşen kütüphanesi bunlardan yapılır:
  - düğme, giriş, seçim, sekme, tablo, ağaç, iletişim kutusu, bildirim, komut paleti, boş durum, iskelet yükleyici.
- [ ] Hareket anlam taşır (geçiş, durum değişimi) ve `prefers-reduced-motion`'a uyar.
- [ ] Erişilebilirlik: WCAG 2.2 AA, tam klavye kullanımı, odak görünürlüğü, ekran okuyucu etiketleri.
- [ ] Sahibe tasarım önizlemesi gösterilir; onay alınmadan 19.3'e geçilmez.

### 19.3 Pano

- [ ] Sitenin durumu:
  - Son derleme: süre, sayfa sayısı, hata ve uyarılar (tıklanınca ilgili dosya ve satır açılır).
  - Taslaklar ve ileri tarihli yazılar.
  - Git durumu: değişen dosyalar, gönderilmemiş commit'ler.
- [ ] Sağlık:
  - Kırık bağlantılar, erişilebilirlik sorunları (`a11y.rs`).
  - Eksik özet ya da paylaşım görseli olan sayfalar.
  - Eksik çeviriler, büyük görseller, JS bütçesini aşan sayfalar (15.8).
  - Son kancaların sonucu.
- [ ] Hızlı işlemler: yeni yazı, yeni sayfa, derle, önizle, yayımla.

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

### 19.11 Belgeler

- [ ] `docs/admin.md` (yeni): açmak, ekranlar, düzenleyici, medya, yayımlama, güvenlik (neden yerel, anahtar), kısayollar.
- [ ] `docs/commands.md`: `typeset admin`.
- [ ] `docs/reference/surface.md`: `typeset admin` ve `[admin]` ayarları. Panel API'si **iç** kabul edilir; kararlı değildir.
- [ ] README'ye kısa tanıtım ve ekran görüntüsü.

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
- Panel yerel, güvenli ve hızlı; erişilebilirlik denetiminden temiz geçiyor.
- Paneli hiç açmayan sitenin derlemesi ve çıktısı bayt bayt aynı.

## Kapsam dışı (karar 1 değişmedikçe)

- Sunucuda çalışan çok kullanıcılı panel; kullanıcı hesapları ve roller.
- Veritabanı.
- Word benzeri WYSIWYG Typst düzenleyici (karar 2).
- Gerçek zamanlı ortak düzenleme.
- Görsel düzenleme (kırpma, filtre).

# Değişiklikler

Typeset'in (0.4'e kadar adı `tfw`) her sürümünde neyin değiştiği. Sürümler [SemVer](https://semver.org/lang/tr/) ile numaralanır; 1.0'a kadar küçük sürümler (0.2, 0.3…) kırıcı olabilir, öyleyse geçiş notu buradadır.

## 0.6.1 - 2026-12-11

### Düzeltilen

- 0.6.0'ın Docker imajı yayımlanmamıştı (imajı denetleyen test, örnek sitenin derleme kancasıyla uyumsuzdu). Program aynı; `ghcr.io/efe-clk/typeset:0.6` artık 0.6.1 ile çıkıyor.

## 0.6.0 - 2026-12-11

### Kırıcı değişiklikler

- 0.5'te uyarıyla çalışmaya devam eden eski adların hepsi kaldırıldı: `tfw` programı, `@tfw/web` paketi, `TFW_ENV` / `TFW_BASE_URL` / `TFW_<AYAR>` değişkenleri, `tfw/head.html` ve `tfw/search.html` şablon adları, `.tfw/` klasörünün `.typeset/`'e kendiliğinden taşınması. Bunlar artık hata verir ya da yok sayılır.
- Sitenin çıktısındaki iç adlar da değişti: betik modülü `"tfw"` → `"typeset"` (`import … from "typeset"`), program dosyaları `/assets/tfw/` → `/assets/typeset/`, HTML öznitelikleri `tfw-data-…` → `typeset-data-…`. Kendi CSS'iniz ya da betiğiniz bu adları kullanıyorsa güncelleyin.
- Docker imajında artık `tfw` programı yok.

### Geçiş

0.5'in geçiş adımlarını (aşağıda) yapmadıysanız şimdi yapın; 0.6'da eski adlar çalışmaz. Ek olarak:

1. Betiklerde `from "tfw"` yerine `from "typeset"` yazın.
2. Sitede `/assets/tfw/` ya da `tfw-data-` geçen kendi kodunuz varsa yeni adlara çevirin.
3. Docker: `ghcr.io/efe-clk/typeset:0.6`.

### Özellikler

- Derleme kancaları (`[hooks]`): derlemeden önce ve sonra ayrı süreç olarak çalışan komutlar; TypeScript kancaları Node.js, Bun ya da Deno ile çalışır. Ayrıntı: [docs/extending.md](docs/extending.md).
- Şablonlar temanın (`@theme/<ad>`) ya da yerleşik (`@typeset/<ad>`) sürümünü adıyla genişletebilir.

## 0.5.0 - 2026-12-11

### Kırıcı değişiklikler

- Programın adı **`typeset`** oldu (proje: Typeset). Eski adların hepsi 0.6'ya kadar çalışıyor, her biri yeni adı söyleyen bir uyarıyla; 0.6'da kalkıyorlar.
- Docker imajı artık `ghcr.io/efe-clk/typeset`. Eski `ghcr.io/efe-clk/tfw` imajı yeni sürüm almıyor.
- Komutlar gruplandı: `new <klasör>` → `create <klasör>`, `new-page` → `new page`, `new-page --collection` → `new collection`, `render` → `util render`, `highlight-css` → `util highlight-css`.

### Geçiş

Bir sitede yapılacaklar (hepsi isteğe bağlı: yapılmazsa site yine derlenir, yalnızca uyarı çıkar):

1. **Program:** Yükleyiciyi yeniden çalıştırın (README'deki `curl … | sh`); program `~/.typeset/bin`'e kurulur. Eski `~/.tfw/bin` ve `~/.cache/tfw` klasörleri silinebilir (TypeScript ve npm paketleri bir kez yeniden indirilir). Betiklerde ve CI'da `tfw` yerine `typeset` yazın.
2. **Docker:** Sitenin `Dockerfile`'ında `ghcr.io/efe-clk/tfw:0.4` yerine `ghcr.io/efe-clk/typeset:0.5`; `RUN tfw build` yerine `RUN typeset build`; `/usr/share/tfw/Caddyfile` yerine `/usr/share/typeset/Caddyfile`.
3. **Typst:** `#import "@tfw/web:0.1.0"` yerine `#import "@typeset/web:0.1.0"`. Uyarı eski içe aktarmanın satırını gösterir.
4. **Ortam değişkenleri:** `TFW_ENV`, `TFW_BASE_URL`, `TFW_<AYAR>` yerine `TYPESET_ENV`, `TYPESET_BASE_URL`, `TYPESET_<AYAR>` (ör. Coolify'daki derleme değişkeni). İkisi birden verilirse `TYPESET_` kazanır. Betiklerde `import.meta.env.TFW_ENV` yerine `import.meta.env.TYPESET_ENV`.
5. **Şablonlar:** `{% include "tfw/head.html" %}` ve `"tfw/search.html"` yerine `"typeset/head.html"` ve `"typeset/search.html"`.
6. **Önbellek:** `.tfw/` klasörü ilk komutta kendiliğinden `.typeset/` olur. `.gitignore`'a `/.typeset/` ekleyin; `tsconfig.json`'daki `.tfw/scripts/env.d.ts`'i `.typeset/scripts/env.d.ts` yapın.

Ayrıntılı liste: [docs/commands.md](docs/commands.md#eski-adlar-06ya-kadar).

### Özellikler

- `typeset preview`: derlenmiş `dist/` klasörünü yayındaki gibi gösterir: eski adresler 301 ile yönlenir, olmayan sayfalar kendi dilinin 404 sayfasını gösterir.
- `typeset info`: program, Typst, TypeScript ve rolldown sürümlerini, hedef sistemi ve önbellek klasörlerini yazar (`--format json` ile JSON). Hata bildirirken eklemek için.
- `typeset dev --open` tarayıcıyı yalnızca `xdg-open` ile açıyor (program yalnızca Linux içindir).

## 0.4.0 - 2026-12-07

### Geçiş

- Docker imajı: sitenin `Dockerfile`'ında `ghcr.io/efe-clk/tfw:0.3` yerine `ghcr.io/efe-clk/tfw:0.4` yazın. Başka değişiklik gerekmiyor.

### Özellikler

- Arama dizini artık her derlemede baştan kurulmuyor: aranabilir sayfalar değişmediyse `.tfw/cache/`'ten geliyor. `tfw dev`'de sayfa dizini beklemeden yenileniyor; yeni dizin hemen ardından arkada kurulup yerine konuyor. Büyük sitelerde kaydetme→yenileme çok daha hızlı.
- `tfw dev` çok daha hızlı: değişmeyen sayfaların şablonu yeniden çalışmıyor, `pages()` gibi başka sayfaları okuyan sayfalar da artık önbellekten geliyor (okudukları veri değişmediyse) ve sayfa başına işler paralel yapılıyor. 1000 yazılık bir sitede kaydetme→yenileme 0,5 saniyeden 0,22 saniyeye indi.
- `tfw dev`'de yalnızca bir CSS dosyası değiştiyse sayfa yenilenmiyor: yeni stil yerine konuyor, sayfa kaldığı yerde (kaydırma, açık menüler, formdaki yazı) duruyor.
- Taksonomilere başlık: `site.toml`'da `tags = { title = "Etiketler" }` ya da dil başına `title = { tr = "Etiketler", en = "Tags" }`. `/tags/` sayfasının başlığı, gezinti yolu ve dil bağlantıları bunu gösterir (önceden hep `tags` yazıyordu); şablonlarda `taxonomy.title`.

### Düzeltmeler

- CSS, görsel, TypeScript, npm, şablon ya da arama dizini işlenirken tfw'de bir hata (çökme) olursa artık bütün derleme durmuyor: o dosyanın ya da sayfanın hatası olarak, "lütfen bildirin" notuyla gösteriliyor. Sayfaların derlenmesinde bu 0.2'den beri böyleydi.
- Tür denetimi kapalıyken (`typecheck = "off"`) birleştiricinin bulduğu hatalar (örneğin aynı adın iki kez tanımlanması) anlaşılmaz bir iç yapı olarak gösteriliyordu; artık düz metin.
- Bir stil dosyasında birden çok eksik `@import` varken hangisinin bildirileceği her derlemede değişebiliyordu (dosyalar paralel okunuyor). Artık her zaman kaynaktaki ilki bildiriliyor.
- `tfw dev`: kaydedince tarayıcı kendiliğinden yenilenmiyordu (sunucu yenileme olayını tarayıcıların yok saydığı biçimde, verisiz gönderiyordu). Artık yenileniyor.

## 0.3.1 - 2026-12-06

### Düzeltmeler

- Yazılamayan bir site klasörü (örneğin Docker'da salt okunur bağlanmış) TypeScript betiklerinin derlenmesini durduruyordu. tfw artık bu durumda çalışma klasörünü kullanıcının önbelleğine açıyor; `node_modules/`'taki paketler de bulunuyor. 0.3.0'ın Docker imajı bu yüzden yayınlanamamıştı: `tfw:0.3` imajı bu sürümle geliyor.

## 0.3.0 - 2026-12-06

### Kırıcı değişiklikler

- `assets/` içindeki `.ts` ve `.tsx` dosyaları artık olduğu gibi kopyalanmıyor; TypeScript olarak derlenip `.js` olarak yayınlanıyor (aşağıda). Tür hataları `tfw build`'i durduruyor.
- TypeScript betiği olan bir site ilk derlemede TypeScript'i indiriyor (yaklaşık 28 MB). `--offline` derleme, TypeScript daha önce indirilmemişse duruyor. Docker imajında TypeScript hazır.

**Geçiş:** Docker ile derlenen sitelerde `Dockerfile`'daki `ghcr.io/efe-clk/tfw:0.2` satırını `ghcr.io/efe-clk/tfw:0.3` yapın. `.ts` dosyası olmayan sitelerde başka bir şey gerekmiyor.

### Özellikler

- **TypeScript betikleri** ([docs/scripts.md](docs/scripts.md)), Node.js gerekmeden:
  - `assets/`'teki `.ts` ve `.tsx` dosyalarını TypeScript'in kendi derleyicisi (`tsc` 7) denetliyor ve çeviriyor. tfw içe aktarılanları birleştiriyor, kullanılmayan kodu atıyor ve küçültüyor. Dosya adı içerik özetini taşıyor.
  - Şablonda `{{ script('js/main.ts') }}` betiği ve önceden yüklenecek ortak parçalarını yazıyor.
  - Desteklenenler: ortak parçalar, `import()` ile sonradan yükleme, Web Worker'lar, JSON ve WebAssembly içe aktarma, TSX (Preact, React, Solid…).
  - Ayarlar sitenin `tsconfig.json`'undan okunuyor (`paths`, `extends` dahil). `site.toml`'daki `[scripts] env` değerleri `import.meta.env`'e geçiyor.
- **Sayfaya özel betikler ve veri:**
  - `@tfw/web`'in `script("js/grafik.ts")` işlevi bir betiği yalnızca o sayfaya ekliyor; frontmatter'daki `scripts` alanı da aynı işi görüyor.
  - `data("ad", değer)` Typst'teki veriyi sayfaya yazıyor; betik bu veriyi `import { data } from "tfw"` ile, türüyle okuyor.
- **npm paketleri, Node.js'siz:**
  - `tfw add`, `tfw remove` ve `tfw install` komutları npm'in kendi `package-lock.json`'unu yazıyor.
  - Paketler özetleri denetlenerek kuruluyor; kurulum betikleri hiç çalışmıyor.
  - Betiklere giren paketlerin lisansları `/assets/scripts-licenses.txt`'de toplanıyor.
- **Tür denetimi:**
  - `tfw check` ve `tfw build` tür hatasında dosya ve satırla duruyor; `tfw dev` aynı hatayı uyarı olarak gösteriyor. Bu davranış `[scripts] typecheck` ile değiştirilebiliyor.
  - `tfw new` yeni sitelere başlangıç `tsconfig.json`'u yazıyor.
- **`tfw dev`:**
  - Yalnızca değişen betikler yeniden derleniyor.
  - Kaynak haritaları sayesinde tarayıcı hataları `.ts` dosyasının satırında gösteriyor.
  - Derleme hatası tarayıcıdaki hata ekranında görünüyor.
- **Güvenlik ve tekrarlanabilirlik:**
  - Betikler hazır `Content-Security-Policy` ile çalışıyor.
  - İsteğe bağlı `[scripts] integrity` (SRI) ayarı eklendi.
  - Aynı kaynaklar her yerde bayt bayt aynı dosyaları veriyor.
  - Derlenen betikler `.tfw/cache/scripts/`'te saklanıyor.
- Örnek site (`examples/showcase`) kod kopyalama düğmesi ve Typst verisinden çizilen bir grafikle betikleri gösteriyor.

## 0.2.0 - 2026-12-05

### Kırıcı değişiklikler

- Hazır programlar ve kurulum betiği artık yalnızca Linux (x86_64, ARM64) için; macOS ve Windows programları ile PowerShell kurulum betiği kaldırıldı.
- Sayfanın başındaki bir `#set text(...)` artık bütün metne uygulanıyor (aşağıda, Özellikler).

**Geçiş:** Docker ile derlenen sitelerde `Dockerfile`'daki `ghcr.io/efe-clk/tfw:0.1` satırını `ghcr.io/efe-clk/tfw:0.2` yapın.

### Özellikler

- PDF dosyaları görsel olarak kullanılabiliyor: `image("diyagram.pdf")` SVG'ye çevrilip gösteriliyor. Ham piksel verisiyle verilen görseller de PNG olarak gösteriliyor. Önceden ikisi de uyarıyla atlanıyordu.
- Typst'in `html` modülü çalışıyor: `html.elem`, `html.div` gibi öğeler, `html.frame`. Önceden "unknown variable: html" hatası veriyordu.
- Denklem içindeki kalın, eğik, renkli, altı çizili ya da vurgulu yazı, bağlantılar, kutular, şekiller ve eğik kesirler artık bütün denklemi resme (SVG) çevirmiyor; denklem MathML kalıyor. Denklemi çevreleyen yazının rengi denkleme de geçiyor.
- `block`, `box` ve `pad`'in zemin rengi, kenarlığı, köşe yuvarlaklığı, iç boşluğu ve boyutu taşınıyor. `stack` ve `place` içindeki metin artık resme (SVG) dönüşmüyor; seçilebilir ve aranabilir.
- Yatay hizalama taşınıyor: `#align(center)`, `#set align(...)`, iki yana yaslı paragraflar ve tablo/ızgara hücrelerinin hizası.
- Typst'te verilen yazı biçimleri web sayfasına taşınıyor: kalın ve eğik yazı, renk, boyut, yazı tipi ve başka dildeki metin (`lang`). Başlıkların boyutu gibi Typst'in kendi varsayılanları yine temaya kalır. Dikkat: sayfanın başındaki bir `#set text(...)` artık bütün metne uygulanır.
- Numaralı listelerin biçimi (`numbering: "a)"`, `"I."`, `"1.a."` ile `full`, işlevle numaralandırma) ve madde işaretleri (`marker: [→]`) artık web sayfasında da Typst'teki gibi.

### Düzeltmeler

- Kalın, eğik ya da renkli yazının içindeki liste, tablo, kod bloğu gibi bloklar geçersiz HTML üretiyordu (tarayıcı sayfayı farklı kuruyordu); artık blok yazıyı kesip araya giriyor. Başlıkta bağlantı varken içindekiler tablosu iç içe bağlantı üretiyordu.
- Kendini içeren içerik (başlığın içinde `#outline()`, ya da başlıkları başlığın içinde listeleyen bir `query`) tfw'yi çökertiyor ya da sonsuza dek bekletiyordu; artık açık bir hata veriyor.
- Aynı adlı çok sayıda başlığı olan sayfalar yavaş derleniyordu.
- Metindeki satır başı karakteri (`\r`) tarayıcıda farklı okunuyordu.
- Typst'te ya da tfw'de bir hata yüzünden bir sayfanın derlenmesi çökerse bütün derleme durmuyor; çökme o sayfanın hatası olarak, yeriyle birlikte gösteriliyor. `tfw dev` böyle bir çökmeden sonra da değişiklikleri derlemeye devam ediyor (önceden sessizce durabiliyordu).
- `default` teması: yüksek blok denklemlerin (integral, matris) yanında gereksiz bir dikey kaydırma çubuğu çıkıyordu.
- Kenarlıklı şekillerin (`rect`, `circle`, `polygon`…) çizgisi resmin kenarında yarı yarıya kırpılıyordu.
- `#hide[...]` ve `#pdf.attach(...)` bulundukları paragrafı ikiye bölüyordu.
- `#pdf.artifact[...]` uyarıyla resme (SVG) dönüşüyordu; artık normal metin, ekran okuyuculardan gizli.
- Yalnızca boşluk içeren satırlar (`#h(1em)` gibi) boş bir paragraf bırakıyordu.

## 0.1.1 - 2026-12-04

- `tfw` artık MIT veya Apache-2.0 lisanslı; lisans metinleri sürüm arşivlerinde de var.

### Düzeltmeler

- Site verisini okurken derlemenin ilk aşamasında hata veren bir sayfa (ör. listedeki yazıların tarihini biçimleyen) koleksiyon listelerinden ve öteki sayfaların gördüğü site verisinden sessizce düşüyordu; artık yer alıyor.

## 0.1.0 - 2026-12-04

İlk sürüm.

### Kurulum

- Linux (x86_64, ARM64), macOS (Intel, Apple Silicon) ve Windows için hazır programlar; tek komutla kurulum betikleri.
- Docker imajı `ghcr.io/efe-clk/tfw` (x86_64 ve ARM64): siteler kendi Docker derlemelerinde `tfw`'yi derlemeden kullanır.

### Özellikler

- Typst dosyalarından anlamlı HTML: başlıklar, listeler, tablolar, şekiller, dipnotlar, alıntılar, kaynakça, içindekiler; HTML karşılığı olmayan öğeler erişilebilir SVG.
- Matematik MathML olarak (Typst'in matematik fontuyla), MathML'e çevrilemeyen denklemler SVG.
- Klasörlerden gelen site düzeni, koleksiyonlar, sayfalama, etiketler, kategoriler ve kendi taksonomileriniz; taslaklar ve ileri tarihli yazılar.
- `@tfw/web` paketi: sayfadan site verisine erişim, sayfalar arası bağlantılar, HTML işaretleri.
- Şablonlar (minijinja) ve `default` teması; arayüz sözcükleri `i18n/` ile.
- Çok dilli siteler: `hreflang`, çeviri bağlantıları, dil bazında beslemeler ve menüler.
- Atom, RSS ve JSON beslemeleri; site haritası, `robots.txt`, Open Graph, Twitter kartları, JSON-LD; 404 sayfaları ve eski adreslerden yönlendirmeler.
- Görsellerin küçük sürümleri ve AVIF'i; CSS işleme ve içerik özetli dosya adları; HTML küçültme.
- Site içi arama (Pagefind).
- Bir Typst şablonundan çizilen paylaşım görselleri ve her sayfanın PDF sürümü.
- `tfw dev`: canlı önizleme ve hata ekranı; disk önbelleği; kırık bağlantı ve erişilebilirlik denetimi; `tfw check`, `tfw doctor`, `tfw vendor`.
- Tekrarlanabilir derleme: aynı girdi aynı `dist/`'i verir.
- Docker ve Caddy ile yayın (Coolify).

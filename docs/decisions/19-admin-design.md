# Faz 19.2: Yönetim panelinin tasarımı (SITE PLAN v1)

Tarih: 12.12.2026. Durum: **öneri, sahibin onayını bekliyor.** Onaydan önce arayüz kodu yazılmaz.

Panel `/awwwards-web-designer` skill'iyle tasarlandı. Tıklanabilir taslak onay içindir, depoya girmez; onaydan sonra belirteçler ve bileşenler `crates/typeset-admin/ui/` altında yeniden yazılır.

## Fikir: düzeltmenin kırmızı-mavi kalemi

Basımevinde düzeltmen, iki ucu farklı renkte tek bir kalem kullanır. Panel de bir prova masasıdır: yazı yazılır, provası görülür, düzeltilir ve "BASILA" denir.

- **Mavi: daha yayımlanmadı.** Taslak, değişen satır, eklenen söz, seçim ve odak.
- **Kırmızı: düzeltilecek.** Hata, silinen söz, silme düğmesi.
- **Mürekkep: yayında, tamam.** Renk yoksa her şey yolundadır.

İki renk hiçbir yerde süs olarak kullanılmaz. Farklar kırmızı/yeşil değil, üstü kırmızı çizili ve altı mavi çizilidir; renk körü biri de çizgiden anlar. Bağlantılar bu yüzden mavi değildir: mürekkep renginde ve altı çizilidir.

Benzetme yalnızca görüntüdedir. Adlar düz Türkçedir: İçerik, Medya, Ayarlar.

## Marka beyni

Hepsi öneridir.

| | |
|---|---|
| Ad | Typeset. Panelin sol üstünde Typeset'in değil **sitenin** adı yazar. |
| Ne yapar | Typst ile yazılan bir siteyi terminal açmadan yazma, denetleme ve yayımlama yeridir. |
| Kime | Sitesini kendisi yazan tek bir kişiye. Program yazması beklenmez. |
| Ne için açılır | "Yazıyı bitirip yayımlayayım." "Bozuk olan ne, nasıl düzelir?" "Yanlış yaptım, geri alayım." |
| Duygu | Sakin, titiz, basılı. |
| Yasak | Kurumsal, sıradan, şirin, "güvenli". |
| Ton | Kısa ve kesin. Hata kimseyi suçlamaz; ne olduğunu ve ne yapılacağını söyler. |

## Örnekler ve uzak durulanlar

| Örnek | Alınan |
|---|---|
| [Düzeltmen işaretleri](https://www.chicagomanualofstyle.org/help-tools/proofreading-marks.html) | Silme, ekleme ve kenar çizgisinin yüzyıllık dili |
| [iA Writer](https://ia.net/writer) | Yazının önünde hiçbir şey durmaz; odak kipi |
| [Typst](https://typst.app) | Kaynak ve sonuç yan yana, imleç ikisinde de görünür |
| [Kirby](https://getkirby.com) | Dosyalardan çalışan panel; formlar şemadan üretilir |
| [Linear](https://linear.app) | Her şeye Ctrl K ile ulaşma ve anında tepki (görüntüsü değil) |

| Uzak durulan | Neden |
|---|---|
| [WordPress](https://wordpress.org) paneli | Menü içinde menü; asıl iş ayarların arasında kaybolur |
| Sayı kartlarıyla açılan panolar | Sayıyı gösterir, ne yapılacağını söylemez |
| Mor gradyan, koyu cam, dört beyaz kart | Her yerde aynı |

## Bilgi mimarisi

| Adres | Ekran | İçindekiler | Adım |
|---|---|---|---|
| `/` | Pano | Durum cümlesi, sitenin bütün sayfaları, düzeltme isteyenler, masadakiler, son yayımlar | 19.3 |
| `/content` | İçerik | Ağaç ve tablo; sekmeler: Liste, Çeviriler, Takvim; çöp kutusu | 19.4 |
| `/edit/<yol>` | Yazı ve prova | Künye (frontmatter), Typst kaynağı, canlı prova, geçmiş | 19.5 |
| `/media` | Medya | Kontakt baskısı, görselin bilgisi, alt metin, kullanan sayfalar | 19.6 |
| `/data` | Veri | Veri dosyaları; form ya da tablo | 19.7 |
| `/terms` | Etiketler | Terimler; yeniden adlandırma, birleştirme | 19.7 |
| `/menus` | Menüler | Sıralanabilir ağaç, dil başına | 19.7 |
| `/theme` | Görünüm | Tema ayarları, `site.toml`'da değişecek satırlar, küçük önizleme | 19.8 |
| `/settings` | Ayarlar | `site.toml` formu, ham TOML, paketler, kancalar | 19.8 |
| `/publish` | Yayımla | Değişenler ve farkları, dört adım, önceki yayımlar | 19.9 |

Her ekranda: üstte **Bul ya da yap** (Ctrl K) ve **Yayımla**, solda sekiz ad (simgesiz), altta künye şeridi (son derleme, hata sayısı, git, dil, açık/koyu). Telefonda şerit ve sol sütun kalkar; Pano, İçerik, Medya ve Ayarlar alta iner, ötekiler Ayarlar'ın içinden açılır.

### Durum cümlesi

Pano sayı kartı göstermez, bir cümle kurar. Cümleler parça parça yapıştırılmaz; her durumun iki dilde de tam cümlesi vardır.

| Durum | Türkçe | English |
|---|---|---|
| Temiz | Her şey yayında. | Everything is published. |
| Değişiklik var | Dört değişiklik yayımlanmayı bekliyor. | Four changes are waiting to be published. |
| Hata var | İki sayfa düzeltme istiyor. | Two pages need correcting. |
| İkisi de | Dört değişiklik yayımlanmayı bekliyor, iki sayfa düzeltme istiyor. | Four changes are waiting to be published, two pages need correcting. |
| İlk derleme | Site diziliyor. | The site is being set. |
| Derlenmiyor | Site derlenmiyor: `site.toml` okunamadı. | The site does not build: `site.toml` cannot be read. |

## Bileşenler

| Küme | Bileşenler |
|---|---|
| Kalem | alt çizgi (tek, çift), üstünü çizme, tik, çarpı, ekleme işareti, kenar çizgisi, halka, damga |
| Denetimler | düğme (ana, ikinci, sessiz, tehlikeli, satır içi), giriş, metin alanı, seçim, anahtar, işaret kutusu, seçenek kartı, renk |
| Gezinme | sol sütun, sekme, ağaç, komut paleti, süzgeç kutusu ve süzgeç etiketi |
| Veri | tablo (sanal kaydırmalı), çeviri çizelgesi, takvim listesi, sayfa kâğıtları, fark |
| Bildirim | iletişim kutusu, bildirim, kenar notu, boş durum, iskelet yükleyici, künye şeridi |
| Büyük parçalar | künye formu, kaynak düzenleyici, prova (cetvelli, telefon/tablet/geniş), kontakt baskısı, yayımlama adımları |

Kurallar: bir ekranda tek ana düğme olur. Simge tek başına kullanılmaz, yanında ad durur. Her hata satırında ne olduğu, dosya ve satır, bir de düzeltme işi vardır. Silinen her şey geri alınabilir ya da önce sorar.

## Form alanları

Künye, veri ve tema formları Faz 16'nın şemasından üretilir; alan adı ve açıklaması panelin dilinde yazılır.

| Şema türü | Denetim |
|---|---|
| `string` | Tek satır; `max` varsa sayaç, `pattern` varsa yazarken denetim |
| `markup` | Typst renklendirmeli giriş, altında küçük prova |
| `int`, `float` | Sayı girişi, `min` ve `max` ile |
| `bool` | Anahtar |
| `enum` | Dört değere kadar seçenek kartı, fazlası açılır liste |
| `color` | Renk kutusu ve kodu; zor okunan renkte uyarı |
| `url` | Giriş ve "Aç" |
| `date`, `datetime` | Tarayıcının kendi takvimi |
| `image` | Medyadan seçme, küçük önizleme, alt metin |
| `page`, `ref` | Arayarak seçme |
| `list` | Sıralanabilir satırlar (sürükleyerek ya da Alt + ok) |
| `object` | Alan kümesi |

`required` alanın adında, `default` soluk yazıyla, `deprecated` kenar notuyla gösterilir.

## Tasarım belirteçleri

| Belirteç | Açık | Koyu | Kullanım |
|---|---|---|---|
| `--table` | `#dae1e4` | `#0a0f12` | Kâğıdın durduğu masa |
| `--table-2` | `#cdd6da` | `#151b1f` | Masadaki oyuk (arama kutusu) |
| `--paper` | `#fafbfc` | `#151a1e` | Çalışma kâğıdı |
| `--field` | `#f0f3f4` | `#1d2428` | Giriş alanı, ikinci yüzey |
| `--line`, `--hair` | `#c4ccd0`, `#dde3e6` | `#39434a`, `#262e33` | Çizgi, ince çizgi |
| `--ink` | `#12181c` | `#e4e9eb` | Metin |
| `--ink-2`, `--ink-3` | `#454f55`, `#606b71` | `#aab3b7`, `#8a9499` | İkinci ve üçüncü metin (üçüncüsü masanın üstünde kullanılmaz) |
| `--blue`, `--blue-mark` | `#165993`, `#2575bd` | `#75c0f4` | Yayımlanmadı: metin, kalem izi |
| `--red`, `--red-mark` | `#b62b14`, `#dd3612` | `#fa7860` | Düzeltilecek: metin, kalem izi |
| `--blue-wash`, `--red-wash` | `#e3edf5`, `#fae7e2` | `#17293a`, `#35201c` | Alan zemini |
| `--film` | `#0c1114` | `#07090b` | Medyanın zemini |

- **Yazı tipleri:** Literata (arayüz, başlık, italik açıklamalar; 7–72 punto arasında çizimi kendiliğinden değişir) ve Monaspace Xenon'un küçültülmüş hali, "Typeset Mono" adıyla (kod, yol, sayı). İkisi de OFL; lisansın saklı ad kuralı yüzünden ikincisinin adı değişir. Türkçe harflerin hepsi denendi.
- **Ölçek (punto/satır):** durum cümlesi 38–68, başlık 33/40, ara başlık 21/28, metin 14,5/21 (telefonda 16/24), kod 13,5/23, küçük 12/18. Daha küçüğü yoktur.
- **Ölçü:** 4 px'in katları; köşe 4 px; sol sütun 204 px; dokunma hedefi en az 24 px, telefonda düğmeler 44 px.
- **Genişlikler:** 1320, 1100, 960 ve 860 px. Daraldıkça tablodan önce en az aranan sütun kalkar.

## Hareket

| An | Hareket | Süre | Ne söyler |
|---|---|---|---|
| Pano açılır | Cümledeki kalem çizgileri soldan sağa çizilir | 260 ms | Nereye bakılacağını |
| Bölüm ya da sekme değişir | Etkin adın altı çizilir | 260 ms | Nerede olunduğunu |
| Kutu işaretlenir | Tik çizilir | 160 ms | Seçildiğini |
| Site derlenir | Alt şeridin üstünde mavi çizgi ilerler | derleme kadar | Sitenin dizildiğini |
| Yayımlanır | Adımlar tek tek tiklenir, damga iner | 200 ms | İşin bittiğini |
| Ctrl K | Kutu 6 px yükselerek belirir | 110 ms | |
| Üstüne gelme, bildirim | 3–8 px | 120 ms | |

`prefers-reduced-motion` açıksa hiçbir şey yol almaz; durumlar yine değişir.

## Başarım planı

| | Sınır |
|---|---|
| İlk ekranın JavaScript'i (gzip) | 45 KB |
| Düzenleyicinin ayrı parçası (gzip), yalnızca bir yazı açılınca | 120 KB |
| Toplam JavaScript (gzip) | 170 KB |
| LCP, INP, CLS | 2,0 sn, 200 ms, 0,05 |
| 5.000 sayfalık sitede açılış | 1 sn |

- Yazı tipleri (292 KB) programın içinden gelir, ağa çıkılmaz. Kalem izleri (13 KB) ilk karede hazırdır; damganın dokusu (49 KB) yalnızca Yayımla'da yüklenir.
- Uzun listeler sanal kaydırmalıdır. Sayfa kâğıtları koleksiyon başına en yeni 400 sayfayla sınırlıdır, gerisi "ve 1.240 sayfa daha" diye İçerik'e götürür.
- Bütçeler `tests/bundle.rs` içinde denetlenir; aşılırsa derleme kırılır.

## Riskler

| Risk | Önlem |
|---|---|
| Serifli arayüz yazısı düşük çözünürlüklü ekranda yorabilir | Literata küçük puntoda açılıp kalınlaşır; en küçük boy 12; bir kat çözünürlükte de bakılır |
| Mavi "bağlantı" sanılabilir | Bağlantılar mürekkep renginde ve altı çizili; mavi yalnızca durum |
| Benzetme ağır basabilir | Adlarda ve hata metinlerinde benzetme yok |
| CodeMirror büyük | Ayrı parça, yalnızca düzenleyicide yüklenir |
| Panelin CSP'si satır içi stili engeller | Değişken değerler sınıfla ya da betikle verilir; CodeMirror'a sayfanın nonce'u geçirilir |
| Telefonda Typst yazmak zor | Yazı, Prova ve Künye ayrı sekme; ekleme düğmeleri klavyenin üstünde |

## Kararlar, ödünler, vakit olsaydı

**Skill'in varsayılanlarından ayrılanlar.** Skill tanıtım siteleri içindir, panel her gün açılan bir araçtır:

- Yükleme ekranı, yumuşak kaydırma, eğilen kartlar, kayan şerit, özel imleç yok: hepsi bekletir.
- En büyük yazı 120–180 değil 68 punto, çünkü içinde bilgi var.
- Next.js, Tailwind, GSAP ve Sanity yerine TypeScript, Preact ve tek CSS dosyası; Typeset'in kendi hattıyla derlenir (KR-16).
- Paylaşım görseli, site haritası ve schema.org yok: panel herkese açık bir sayfa değil.

**Ödünler.**

- Sol sütunda simge yok: sekiz ad simgeden hızlı okunur, ama sütun daraltılamaz.
- Renkler durumlara ayrıldığı için panelin vurgu rengi değiştirilemez.
- Sayfa kâğıtları güzel bir özettir, arama aracı değildir; arama Ctrl K ve İçerik'tedir.

**İki kat vakit olsaydı.** İki sürümün provasını üst üste koyup kaydırarak karşılaştırma; provaya doğrudan kalemle not düşme; kâğıtları tarihe göre dizen ikinci bir görünüm.

## Kabul listesi

| Ölçüt | Taslakta |
|---|---|
| Kontrast | Metinlerde en düşük 4,58 (açık) ve 4,79 (koyu), sınır 4,5; kalem izlerinde en düşük 3,44, sınır 3 |
| 390 px'de yatay kaydırma | Sekiz ekranda da yok |
| Klavye | Altı ekranda her denetime Tab ile ulaşılıyor; odak her yerde görünüyor; kâğıtlarda ve Ctrl K'de ok tuşları |
| Az hareket ayarı | Denendi |
| Lighthouse, LCP, INP, CLS | Gerçek panelde ölçülür (19.11) |

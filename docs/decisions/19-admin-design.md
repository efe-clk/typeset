# Faz 19.2: Yönetim panelinin tasarımı (SITE PLAN v2)

Tarih: 12.12.2026, ikinci taslak 13.12.2026. Durum: sahip tasarımı beğendi, daha çok ayrıntı ve etkileşim istedi; **ikinci taslak onayını bekliyor.** Onaydan önce arayüz kodu yazılmaz.

Panel `/awwwards-web-designer` skill'iyle tasarlandı. Tıklanabilir taslak onay içindir, depoya girmez; onaydan sonra belirteçler ve bileşenler `crates/typeset-admin/ui/` altında yeniden yazılır.

İkinci taslakta on ekranın hepsi çizildi (ilkinde Veri, Etiketler, Menüler ve Ayarlar yoktu) ve bütün düğmeler çalışıyor: yazılan kaydedilir, silinen geri gelir, yayımlanan örnek sitede görünür. Çizilmeyenler npm paketleri, kancalar, derleme raporu, tema güncellemesinin farkı ve sunucu kipinin giriş ekranıdır; bunlar aynı bileşenlerle kendi adımlarında (19.8, 19.9, 19.12) yapılır.

## Fikir: düzeltmenin kırmızı-mavi kalemi

Basımevinde düzeltmen, iki ucu farklı renkte tek bir kalem kullanır. Panelde de öyledir: yazı yazılır, önizlemesi görülür, düzeltilir ve yayımlanır; sonunda sayfaya "YAYIMLANDI" damgası iner.

- **Mavi: daha yayımlanmadı.** Taslak, değişen satır, eklenen söz, seçim ve odak.
- **Kırmızı: düzeltilecek.** Hata, silinen söz, silme düğmesi.
- **Mürekkep: yayında, tamam.** Renk yoksa her şey yolundadır.

İki renk hiçbir yerde süs olarak kullanılmaz. Farklar kırmızı/yeşil değil, üstü kırmızı çizili ve altı mavi çizilidir; renk körü biri de çizgiden anlar. Bağlantılar bu yüzden mavi değildir: mürekkep renginde ve altı çizilidir.

Benzetme yalnızca görüntüdedir. Sözler düz Türkçedir: İçerik, Medya, Ayarlar. Matbaa sözü kullanılmaz: sahip damgadaki "Basıla"yı anlamsız bulunca aynı türden sözlerin hepsi değişti ("Basıla" yerine "Yayımlandı", "Prova" yerine "Önizleme", "Künye" yerine "Bilgiler", "Masada" yerine "Taslaklar ve zamanlananlar", "dizildi" yerine "derlendi").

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
| `/` | Pano | Durum cümlesi, sitenin bütün sayfaları (koleksiyona, tarihe ya da uzunluğa göre), düzeltme isteyenler, bakmaya değer olanlar, taslaklar ve zamanlananlar, son yayımlar | 19.3 |
| `/content` | İçerik | Koleksiyon ağacı, süzgeçli tablo; sekmeler: Liste, Çeviriler, Takvim; çöp kutusu | 19.4 |
| `/edit/<yol>` | Yazı ve önizleme | Bilgiler (frontmatter), Typst kaynağı, canlı önizleme, sürümler. Çeviride solda aslı durur, aslında değişen yerler mavi çizilidir | 19.5 |
| `/media` | Medya | Kontakt baskısı, görselin bilgisi, alt metin, kullanan sayfalar, büyük görünüm | 19.6 |
| `/data` | Veri | Veri dosyaları: tablo, dosyanın kendisi ve sitedeki görünüşü | 19.7 |
| `/terms` | Etiketler | Kaç yazıda geçtikleri, yanında görülenler; yeniden adlandırma, birleştirme, silme | 19.7 |
| `/menus` | Menüler | Dil başına sıralanabilir iki katlı ağaç; sitenin üstü nasıl görünecek | 19.7 |
| `/theme` | Görünüm | Tema ayarları, `site.toml`'da değişecek satırlar, içinde gezilebilen önizleme | 19.8 |
| `/settings` | Ayarlar | `site.toml` formu, ham TOML, paketler, kancalar | 19.8 |
| `/publish` | Yayımla | Değişenler ve farkları, dört adım, önceki yayımlar | 19.9 |

Her ekranda: üstte **Bul ya da yap** (Ctrl K) ve **Yayımla**, solda sekiz ad (simgesiz), altta durum şeridi (son derleme, hata sayısı, git, dil, açık/koyu).

**Telefonda** şerit ve sol sütun kalkar; Pano, İçerik, Medya ve Ayarlar alta iner, ötekiler Ayarlar'ın içinden açılır. Geniş ekranın düzeni küçültülmez, yeniden kurulur: tablolar kart olur, takvim günlerin listesine döner, yanda duran bilgi (görselin, etiketin ayrıntısı) listenin altına ya da yerine geçer. Birden çok yazı "Seç" düğmesiyle seçilir, "Bitti" ile bırakılır. Kaydedilmemiş bir şey varken kaydetme düğmesi alt çubuğun üstünde durur.

### Durum cümlesi

Pano sayı kartı göstermez, bir cümle kurar. Cümleler parça parça yapıştırılmaz; her durumun iki dilde de tam cümlesi vardır.

| Durum | Türkçe | English |
|---|---|---|
| Temiz | Her şey yayında. | Everything is published. |
| Değişiklik var | Dört değişiklik yayımlanmayı bekliyor. | Four changes are waiting to be published. |
| Hata var | İki sayfa düzeltme istiyor. | Two pages need correcting. |
| İkisi de | Dört değişiklik yayımlanmayı bekliyor, iki sayfa düzeltme istiyor. | Four changes are waiting to be published, two pages need correcting. |
| İlk derleme | Site derleniyor. | The site is being built. |
| Derlenmiyor | Site derlenmiyor: `site.toml` okunamadı. | The site does not build: `site.toml` cannot be read. |

## Etkileşim

Kurallar her ekranda aynıdır:

- **Yapılan geri alınır.** Silme, taşıma, birleştirme, toplu etiketleme: alttaki bildirimde "Geri al" çıkar, Ctrl Z aynısını yapar. Silme, çöpten kalıcı silme ve eski sürüme dönme ayrıca önce sorar. Yayımlamanın sorusu Yayımla ekranının kendisidir: ne gideceği görülür ve seçilir; yayımdan sonra eski sürüme dönülebilir.
- **Yazılan kaybolmaz.** Kaydedilmemiş metin başka ekrana geçince durur, listede adının yanında "kaydedilmedi" yazar.
- **Sonuç önce görünür.** Adres değişirken bağlantısı düzeltilecek yazılar, etiket birleşirken değişecek yazılar, ayar değişirken `site.toml`'un satırı, yayımlarken her dosyanın farkı.
- **Sürüklenen her şeyin tuşu vardır.** Menü, tablo satırı ve takvimdeki yazı Alt ve ok tuşlarıyla da taşınır; önizlemenin cetveli ok tuşlarıyla genişler.
- **Üstüne gelince çıkan bilgi süstür, yol değildir.** Aynı bilgiye tıklayarak da ulaşılır; dokunmatik ekranda hiçbir iş üstüne gelmeye bağlı değildir.
- **İmleç yerini kaybetmez.** Düzeltme satırı açılınca alanına, kaydedilince sonraki alana geçer. Pencere ya da liste Esc ile kapanınca açıldığı düğmeye, bir satır silinince yanındaki satırın aynı düğmesine gider.

| Ekran | Neler yapılır |
|---|---|
| Pano | Kâğıtlar yeniden dizilirken yerlerine yürür. Bir kâğıdın üstünde durunca sayfanın küçük bir görünüşü açılır. Düzeltilecekler yerinde düzeltilir: bağlantının doğrusu seçilir, alt metin ya da özet yazılır, satırın üstü çizilir. "Siteyi denetle" kâğıtları tek tek tarar. Yılın yazıları ay ay çentiklenir, aya basınca o ayın yazıları listelenir. |
| İçerik | Süzgeçler yazarken önerilir. J ve K ile gezilir, Boşluk yazıya göz attırır, X seçer, Shift aralık seçer. Seçilenler topluca etiketlenir, taşınır, taslağa alınır. Takvimde yazı başka güne sürüklenir. |
| Yazı ve önizleme | Yazarken önizleme ve hatalar yenilenir; hata satırın altında, düzeltmesiyle birlikte yazar (Ctrl .). Önizlemedeki bir paragrafa basınca metindeki satırına gidilir. Görsel, bağlantı, tablo, formül ve kutu seçerek eklenir. Odak kipinde yalnızca metin kalır. Sürümler zaman şeridinde gezilir, farkları kalemle çizilir. |
| Çeviri | Aslında sonradan değişen yerler mavi çizgiyle ve kenar notuyla gösterilir; "Çeviri bitti" denince güncel sayılır. |
| Medya | Dosya bırakılınca yüklenir ve banyodaki fotoğraf gibi belirir. Ok tuşlarıyla gezilir, Boşluk büyütür. Alt metin yazılırken görsel karşıda durur. |
| Veri | Hücrede yazılır; Enter alttaki satıra geçer, sonuncuda yeni satır açar. Yanlış değer hücresinde söylenir. Yandaki "Sitede" görünüşü kaydetmeden değişir. |
| Etiketler | Ad değişmeden ya da iki etiket birleşmeden önce kaç yazının değişeceği yazar; eski adres yenisine gider. |
| Menüler | Satır sürüklenir, sağa kayınca alt menü olur. Önizlemedeki bir ada basınca satırına gidilir. Olmayan adres yazarken söylenir. |
| Görünüm | Ayar değişince önizleme o anda değişir. Önizlemenin içinde yazıya girilir, menüden geri dönülür; telefon genişliği ayrı bir düğmedir. Zor okunan vurgu rengine koyulaştırma önerilir. |
| Ayarlar | Form ile ham TOML aynı dosyadır: birine yazılan ötekinde görünür. Yanlış yazılan satır numarası ve nedeniyle söylenir. |
| Yayımla | Yayımlanacaklar tek tek seçilir, farkları açılır. Not, seçilenlerden önerilir. Dört adım sırayla tiklenir, sonunda damga iner. |

### Tuşlar

| Tuş | İş |
|---|---|
| Ctrl K | Bul ya da yap: sayfa, ayar, işlem ve metnin içi |
| N, `/`, `?` | Yeni yazı, arama, tuşların listesi |
| G ve bir harf | Ekranlar arasında geçiş (G I içerik, G Y yayımla) |
| Ctrl Z | Son işlemi geri al (yazarken metni geri alır) |
| Ctrl S, Ctrl ., F8 | Kaydet, satırdaki hatayı düzelt, sonraki hata |
| `@`, `#` | Kaynak ve işlev tamamlama |

Harfler yazı alanında çalışmaz ve tuş listesinden hepsi kapatılabilir (WCAG 2.1.4).

## Bileşenler

| Küme | Bileşenler |
|---|---|
| Kalem | alt çizgi (tek, çift), üstünü çizme, tik, çarpı, ekleme işareti, kenar çizgisi, halka, damga |
| Denetimler | düğme (ana, ikinci, sessiz, tehlikeli, satır içi), giriş, metin alanı, seçim, anahtar, işaret kutusu, seçenek kartı, renk; seçiciler: etiket, sayfa, görsel, tablo boyu, formül |
| Gezinme | sol sütun, sekme, ağaç, komut paleti, süzgeç kutusu ve süzgeç etiketi |
| Veri | tablo (sanal kaydırmalı; telefonda kart), çeviri çizelgesi, takvim, sayfa kâğıtları, göz atma kâğıdı, çentik çizelgesi (yılın yazıları, ay ay), fark |
| Bildirim | iletişim kutusu, geri alınabilen bildirim, kaydetme çubuğu, kenar notu, boş durum, iskelet yükleyici, durum şeridi |
| Büyük parçalar | bilgi formu, kaynak düzenleyici, önizleme (cetvelli, telefon/tablet/geniş), sürüm şeridi, site penceresi, kontakt baskısı, yayımlama adımları |

Kurallar: bir ekranda tek ana düğme olur. Simge tek başına kullanılmaz, yanında ad durur. Her hata satırında ne olduğu, dosya ve satır, bir de düzeltme işi vardır. Silinen her şey geri alınabilir ya da önce sorar.

## Form alanları

Yazı bilgisi, veri ve tema formları Faz 16'nın şemasından üretilir; alan adı ve açıklaması panelin dilinde yazılır.

| Şema türü | Denetim |
|---|---|
| `string` | Tek satır; `max` varsa sayaç, `pattern` varsa yazarken denetim |
| `markup` | Typst renklendirmeli giriş, altında küçük önizleme |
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
| Bir şey düzeltilir | Satırın üstü çizilir, sonra yerini sıradakine bırakır | 220 ms | Düzeldiğini |
| Liste yeniden dizilir | Satırlar ve kâğıtlar eski yerlerinden yenisine yürür | 240 ms | Neyin nereye gittiğini |
| Yazı açılır | Listedeki ya da panodaki kâğıt büyüyüp çalışma masası olur | 240 ms | Hangi yazının açıldığını |
| Site denetlenir | Kâğıtların üstünden sırayla bir çizgi geçer | 340 ms, sırayla | Neye bakıldığını |
| Görsel yüklenir | Banyodaki fotoğraf gibi yavaşça belirir | 1500 ms | Hangisinin yeni olduğunu |
| Site derlenir | Alt şeridin üstünde mavi çizgi ilerler | derleme kadar | Sitenin derlendiğini |
| Yayımlanır | Adımlar tek tek tiklenir, damga iner | 200 ms | İşin bittiğini |
| Ctrl K | Kutu 6 px yükselerek belirir | 110 ms | |
| Üstüne gelme, bildirim | 3–8 px | 120 ms | |

`prefers-reduced-motion` açıksa hiçbir şey yol almaz; durumlar yine değişir.

## Başarım planı

| | Sınır | Taslakta |
|---|---|---|
| İlk ekranın JavaScript'i (gzip) | 45 KB | 36 KB |
| Öteki ekranların her biri, açılınca (gzip) | 15 KB | en çok 12 KB |
| Düzenleyicinin parçası, yalnızca bir yazı açılınca (gzip) | 130 KB | 122 KB |
| Hepsinin toplamı (gzip) | 210 KB | 196 KB |
| CSS (gzip) | 25 KB | 20 KB |
| LCP, INP, CLS | 2,0 sn, 200 ms, 0,05 | 19.11'de ölçülür |
| 5.000 sayfalık sitede açılış | 1 sn | 19.11'de ölçülür |

Skill'in 170 KB'lık toplam sınırı tanıtım siteleri içindir. Burada toplamın yarısından çoğu kod düzenleyicidir ve yalnızca bir yazı açılınca iner. Dosya adlarında parmak izi vardır: tarayıcı her parçayı bir kez indirir ve saklar.

- Yazı tipleri (292 KB) programın içinden gelir, ağa çıkılmaz. Kalem izleri (13 KB) ilk karede hazırdır; damganın dokusu (49 KB) yalnızca Yayımla'da yüklenir.
- Uzun listeler sanal kaydırmalıdır. Sayfa kâğıtları koleksiyon başına en yeni 400 sayfayla sınırlıdır, gerisi "ve 1.240 sayfa daha" diye İçerik'e götürür.
- Bütçeler `tests/bundle.rs` içinde denetlenir; aşılırsa derleme kırılır.

## Riskler

| Risk | Önlem |
|---|---|
| Serifli arayüz yazısı düşük çözünürlüklü ekranda yorabilir | Literata küçük puntoda açılıp kalınlaşır; en küçük boy 12; bir kat çözünürlükte de bakılır |
| Mavi "bağlantı" sanılabilir | Bağlantılar mürekkep renginde ve altı çizili; mavi yalnızca durum |
| Benzetme ağır basabilir | Adlarda, hata metinlerinde ve damgada matbaa sözü yok |
| CodeMirror büyük | Ayrı parça, yalnızca düzenleyicide yüklenir |
| Panelin CSP'si satır içi stili engeller | Değişken değerler sınıfla ya da betikle verilir; CodeMirror'a sayfanın nonce'u geçirilir |
| Telefonda Typst yazmak zor | Yazı, Önizleme ve Bilgiler ayrı sekme; ekleme düğmeleri klavyenin üstünde |
| Hareket işi yavaşlatabilir | Yüklenen görselin belirmesi dışında hepsi 340 ms'nin altında; az hareket ayarında hiçbiri oynamaz |
| Açılan liste, hareket eden bir parçanın içinde ekran dışına kayabilir | Listeler ve öneriler tarayıcının üst katmanında açılır (`popover`); yerleri ölçülür |
| Sürükleme yanlışlıkla olabilir | Her taşıma geri alınır; tuşla da yapılabilir |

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

**İki kat vakit olsaydı.** İki sürümün önizlemesini üst üste koyup kaydırarak karşılaştırma; önizlemeye doğrudan kalemle not düşme.

## Kabul listesi

| Ölçüt | Taslakta |
|---|---|
| Kontrast | Bütün ekranlar ve pencereler, iki temada: metinlerde en düşük 4,75 (açık) ve 5,08 (koyu), sınır 4,5; kalem izlerinde en düşük 3,44, sınır 3 |
| Taşma, yatay kaydırma, kesilen yazı | 360 px'den 1440 px'e sekiz genişlikte, bütün ekranlarda yok |
| Her düğme bir iş yapar | Düğmelere, bağlantılara ve alanlara tek tek basıldı (Türkçede 897, İngilizcede 957 basış): hata yok, üstü örtülen yok |
| Açılan listeler ve bildirimler | Dört genişlikte 1.242 liste açıldı: hepsi düğmesinin yanında ve ekranın içinde. Bildirim yedi genişlikte hiçbir çubuğun üstüne binmiyor |
| Klavye | Bütün ekranlarda her denetime Tab ile ulaşılıyor, hiçbirinde takılınmıyor, odak her yerde görünüyor. 391 pencere ve liste Enter ile açılıp Esc ile kapatıldı, imleç her seferinde açan düğmeye döndü |
| Az hareket ayarı | Denendi |
| Lighthouse, LCP, INP, CLS | Gerçek panelde ölçülür (19.11) |

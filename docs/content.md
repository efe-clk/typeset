# İçerik yazmak

Her sayfa bir Typst dosyasıdır. Typst'te bildiğiniz her şey çalışır; `typeset` sonucu PDF yerine anlamlı HTML'e çevirir. Sitenin genel görünüşü (yazı tipi, boşluklar, başlık boyutları) temanın CSS'inden gelir; Typst'in kendi varsayılanları ve sayfa düzeni ayarları (`#set page(...)`) web sayfasına taşınmaz, sayfanın [PDF sürümünde](templates.md#pdf-sürümleri-pdftyp) ise geçerlidir. Metne kendiniz verdiğiniz biçimler (kalınlık, renk, boyut, hizalama) ise web sayfasında da görünür; ayrıntısı [aşağıdaki tabloda](#typst-öğeleri-htmlde).

## Bir sayfanın yapısı

```typst
#metadata((
  title: "İlk yazı",
  date: datetime(year: 2026, month: 12, day: 1),
  summary: "Arama sonuçlarında ve listelerde görünen kısa açıklama.",
  tags: ("duyuru", "typst"),
))<frontmatter>

Sayfanın metni buradan başlar.

= Bir bölüm

Bölüm başlıkları `=` ile yazılır.
```

- **Frontmatter** (`#metadata((...))<frontmatter>`): sayfanın başlığı, tarihi ve diğer bilgileri. Sayfada en fazla bir tane olur; hiç yazılmayabilir.
- **Sayfanın dili** Typst'e kendiliğinden verilir (sitenin varsayılan dili ya da sayfanın kendi dili; bkz. [Çok dilli siteler](#çok-dilli-siteler)); tırnak işaretleri ve tireleme o dilin kurallarına uyar. `#set text(lang: ...)` yazmanız gerekmez.
- **Başlık düzeyleri:** Sayfanın başlığı (`title`) şablonda en üstte gösterilir. Typst'te `=` ile yazdığınız başlıklar onun altındaki bölümlerdir.

## Sayfalar ve adresler

| Dosya | Adres |
|---|---|
| `content/index.typ` | `/` |
| `content/hakkinda.typ` | `/hakkinda/` |
| `content/yazilar/index.typ` | `/yazilar/` |
| `content/yazilar/ilk-yazi.typ` | `/yazilar/ilk-yazi/` |
| `content/Ünlü Yazılar/İlk.typ` | `/unlu-yazilar/ilk/` |

- Dosya ve klasör adları adrese çevrilirken Türkçe harfler ASCII'ye döner (`ü` → `u`), boşluklar `-` olur.
- `index.typ` bulunduğu klasörün sayfasıdır.
- Adı `_` ile başlayan dosyalar ve klasörler (`_lib.typ`, `_parcalar/`) sayfa değildir. Ortak Typst kodunu buraya koyup `#import "_lib.typ": not` ile kullanabilirsiniz.
- `.typ` dışındaki dosyalar (görseller, PDF'ler) bir sayfa kullandığında yayınlanır.
- İki sayfa aynı adrese düşerse (ör. `yazilar.typ` ve `yazilar/index.typ`) derleme hata verir ve ikisini de gösterir.
- Bir sayfanın adresini dosya adından bağımsız yapmak için frontmatter'da `slug` kullanın (aşağıda).

## Frontmatter alanları

| Alan | Tür | Ne işe yarar |
|---|---|---|
| `title` | metin | Sayfanın başlığı: `<title>`, liste sayfaları, beslemeler, paylaşım kartları |
| `date` | `datetime` | Yayın tarihi. Koleksiyonlar buna göre sıralanır; ileri bir tarihse sayfa o güne kadar yayınlanmaz |
| `updated` | `datetime` | Son güncelleme tarihi (beslemeler, site haritası) |
| `summary` | metin | Kısa açıklama: arama motorları, paylaşım kartları, listeler, beslemeler |
| `author` | metin ya da metin dizisi | Yazar(lar). Yoksa `site.toml`'daki `author` |
| `tags`, `categories` | metin ya da metin dizisi | Etiketler ve kategoriler; `site.toml`'da tanımladığınız diğer taksonomiler de (ör. `series`) |
| `draft` | `true`/`false` | Taslak: yayında görünmez, `typeset dev`'de görünür |
| `weight` | tam sayı | Koleksiyonu `sort_by = "weight"` ile sıralarken sıra (küçük önce) |
| `series_order` | tam sayı | Yazının [serisindeki](#seriler) sırası (küçük önce) |
| `menu` | metin, tablo ya da liste | Sayfanın gireceği [menüler](#sayfayı-menüye-eklemek): `"main"` ya da `(name: "main", weight: 10)` |
| `slug` | metin | Adresin son parçası: `slug: "merhaba"` → `/yazilar/merhaba/`. `index.typ`'de kullanılamaz |
| `template` | metin | Bu sayfanın şablonu (ör. `"genis.html"`); yoksa `page.html` |
| `image` | metin | Paylaşım kartı görseli: sayfaya göre dosya (`kapak.jpg`), site yolu (`/images/kart.png`) ya da tam adres |
| `canonical` | metin | Asıl adres; yazı önce başka yerde yayınlandıysa onun adresi |
| `noindex` | `true`/`false` | Arama motorları dizine eklemesin; site haritasından da çıkar |
| `pdf` | `true`/`false` | Bu sayfanın PDF sürümü olsun mu; yazılmazsa `[build] pdf` geçerlidir ([Şablonlar](templates.md#pdf-sürümleri-pdftyp)) |
| `aliases` | metin ya da metin dizisi | Eski adresler: oradan buraya yönlendirilir (ör. `"/eski/yazi/"`) |
| `lang` | metin | Sayfanın dili (çok dilli sitede; aşağıda) |
| `translation_key` | metin | Aynı yazının farklı dillerdeki sürümlerini birbirine bağlar |
| `scripts` | metin ya da metin dizisi | Yalnızca bu sayfada çalışacak TypeScript betikleri (`"js/grafik.ts"`); sayfanın sonuna eklenir. Ayrıntı: [Betikler ve veri](#betikler-ve-veri-script-ve-data) |

- Tarihler Typst'in `datetime`'ıdır: `datetime(year: 2026, month: 12, day: 1)`. Saat de yazılabilir (`hour: 9, minute: 30, second: 0`); saat dilimi yoktur, UTC sayılır.
- Tek bir değer de dizi yerine geçer: `tags: "typst"` ile `tags: ("typst",)` aynıdır.
- Türü yanlış olan alan derleme hatası verir; hata alanın satırını gösterir.
- Listede olmayan alanlar serbesttir (ör. `toc: true`, `kapak_rengi: "mavi"`); şablonlar ve `@typeset/web` onları okuyabilir. `default` teması `toc: true` olan sayfada içindekiler kutusu gösterir. Koleksiyondaki yazıların alanlarını denetlemek için: [Şemalar](#şemalar-alanları-denetlemek).

## Koleksiyonlar (blog, haberler, notlar)

Bir klasöre `_collection.toml` koymak onu koleksiyon yapar. İçindeki sayfalar (alt klasörlerdekiler dahil) sıralanır ve bir liste sayfası oluşur.

```toml
# content/yazilar/_collection.toml
title = "Yazılar"     # liste sayfasının başlığı
sort_by = "date"      # date (varsayılan), weight ya da title
order = "desc"        # tarihte varsayılan desc (yeni önce), diğerlerinde asc
paginate = 10         # her liste sayfasında kaç yazı; yoksa hepsi tek sayfada
feed = true           # Atom, RSS ve JSON beslemesi üret
template = "collection.html"
```

- Liste sayfası `/yazilar/`'dadır; sayfalama varsa sonrakiler `/yazilar/page/2/`, `/yazilar/page/3/`…
- Klasörde `index.typ` varsa liste sayfası odur: kendi metninizi yazabilir, listeyi şablon ya da `@typeset/web` ile gösterebilirsiniz. Yoksa liste sayfası kendiliğinden üretilir.
- Beslemeler liste sayfasının yanındadır: `/yazilar/atom.xml`, `/yazilar/rss.xml`, `/yazilar/feed.json`.
- Tarihi ya da başlığı olmayan sayfalar sıranın sonuna düşer.
- Başlıklar koleksiyonun dilindeki alfabe sırasındadır: Türkçede `ç` `c`'den, `ş` `s`'den hemen sonra gelir. Büyük/küçük harf fark etmez.

## Şemalar: alanları denetlemek

Bir koleksiyonun yazılarında hangi alanların bulunacağını şemada tanımlarsanız yazım hataları, unutulan alanlar ve kırık başvurular yayına çıkmadan, yazıldıkları satırda görünür. Şema isteğe bağlıdır; olmayan koleksiyonda bugünkü gibi her alan serbesttir.

### Koleksiyon şeması

```toml
# content/yazilar/_collection.toml
title = "Yazılar"

[schema]
strict = true
title = { type = "string", required = true, max = 70 }
date = { type = "date", required = true }
seviye = { type = "enum", values = ["temel", "ileri"], default = "temel" }
kapak = "image"
editor = { type = "ref", to = "data:ekip.uyeler", key = "kod" }
benzer = { type = "list", items = { type = "ref", to = "collection:yazilar" } }
```

```text
error: frontmatter field `seviye`: expected one of `temel`, `ileri`, found `"ilrei"`; did you mean `ileri`?
 --> content/yazilar/ilk-yazi.typ:4:3
```

- Her satır bir alandır: adı ve türü (`kapak = "image"`) ya da kurallarıyla bir tablo. Türler ve kurallar [aşağıda](#türler-ve-kurallar).
- Şema klasörün `index.typ`'si (liste sayfası) dışındaki bütün sayfalarda geçerlidir. İç içe koleksiyonda sayfanın kendi koleksiyonunun şeması geçerlidir. Çok dilli sitede dil klasöründeki `_collection.toml`'un şeması yalnızca o dil içindir.
- `strict = true` şemada olmayan alanı hata sayar. [Typeset'in kendi okuduğu alanlar](#frontmatter-alanları) (`summary`, `draft`…) ve taksonomiler şemada yazmasa da serbesttir. `strict` yoksa fazladan alanlara karışılmaz.
- Typeset'in kendi okuduğu alanlar da şemaya yazılabilir: zorunlu yapılır, uzunluğu ya da değerleri sınırlanır. Türleri değiştirilemez: `title` sayı olamaz.
- Yazılmamış bir alan varsayılanını alır; varsayılanı yoksa `none`'dır. Şablonlar ve sayfalar değeri hazır görür: `page.frontmatter.seviye`.
- `typeset check` bütün sayfaların bütün sorunlarını bir kerede listeler.
- [`typeset new page yazilar/yeni`](commands.md#typeset-new-page-yol) zorunlu alanları sayfaya yazar.

### Veri dosyası şeması

[Veri dosyasının](#veri-dosyaları-data-file) şeması yanındadır: `data/ekip.toml` için `data/ekip.schema.toml`.

```toml
# data/ekip.schema.toml
[uyeler]
type = "list"
required = true

[uyeler.items]
type = "object"

[uyeler.items.fields]
kod = { type = "string", required = true }
ad = { type = "string", required = true }
gorev = { type = "string", default = "Yazar" }
katildi = "date"
tanitim = "markup"
```

- Dosyanın kendisi bir listeyse (CSV, `[` ile başlayan JSON) şema her öğeyi anlatır; değilse dosyanın en üstteki alanlarını.
- **CSV:** şemada `int`, `float` ya da `bool` olan sütun metin olmaktan çıkar, sayı ya da `true`/`false` olur: `#satir.fiyat * 2`. Boş hücre yazılmamış sayılır.
- **JSON ve YAML tarihleri:** şemada `date` ya da `datetime` olan metin, Typst'te `datetime`'dır.
- Varsayılanlar dosyada yazmasa da sayfada, şablonda ve betikte vardır.
- Hata veri dosyasının satırını gösterir: `data/ekip.toml:7:1: `uyeler.1.ad`: is required`.
- Tema da şema verebilir (`themes/<ad>/data/ekip.schema.toml`): sitenin `data/ekip.…` dosyası onunla denetlenir. Sitenin kendi şeması varsa o geçerlidir. Sitede verisi olmayan bir şema hatadır.

### Türler ve kurallar

| `type` | Değer |
|---|---|
| `string` | Metin. `min`/`max` uzunluğu, `pattern` izinli biçimi sınırlar |
| `int`, `float` | Tam sayı, sayı. `min`/`max` |
| `bool` | `true` ya da `false` |
| `date`, `datetime` | `date` yalnızca tarih, `datetime` istenirse saatiyle. Yazıların tarihine saat de yazıyorsanız `datetime` seçin. Frontmatter'da `datetime(…)`, veri dosyasında `2026-12-01` ya da `2026-12-01T09:30:00` |
| `enum` | `values` listesindeki metinlerden biri |
| `color` | `#rgb`, `#rrggbb` ya da `#rrggbbaa` |
| `url` | `https://…` adresi |
| `image` | Var olan bir görsel: `assets/`'teki dosya (`"img/kapak.jpg"`), sayfanın yanındaki dosya, `/` ile başlayan yol ya da tam adres |
| `page` | Sitede var olan bir sayfa: adresi (`"/hakkinda/"`) ya da dosyası (`"/content/hakkinda.typ"`) |
| `ref` | `to`'nun gösterdiği yerde var olan bir şey (aşağıda) |
| `markup` | Typst biçimlendirmesi içeren metin; yazımı denetlenir |
| `list` | Liste; öğelerinin türü `items`'ta. `min`/`max` öğe sayısı. Tek bir değer, o değerin listesi sayılır |
| `object` | İç içe alanlar; `fields`'ta |

Her alanda `required`, `default`, `deprecated` ve `renamed_from` kullanılabilir; anlamları [tema ayarlarındakiyle](themes.md#temanın-ayarları) aynıdır.

**Başvurular (`ref`):**

- `to = "collection:yazilar"`: o koleksiyondan bir sayfa; klasör içindeki yolu (`"ilk-yazi"`, `"2026/ozet"`), adresinin son parçası ya da dosyası (`"/content/yazilar/ilk-yazi.typ"`).
- `to = "data:ekip.uyeler"`: veri dosyasındaki bir listenin öğesi; `slug` alanıyla bulunur, başka bir alan için `key = "kod"`. Dosyanın kendisi listeyse yalnızca adı yazılır: `to = "data:fiyatlar"`.
- Olmayan bir şeye başvuru hatadır. Sayfa taslaksa ya da tarihi ilerideyse hata bunu söyler.
- Değer metin olarak kalır; karşılığını sayfada ya da şablonda siz bulursunuz:

  ```jinja
  {% for uye in data.ekip.uyeler if uye.kod == page.frontmatter.editor %}
    {{ uye.ad }}
  {% endfor %}
  ```

- `author` alanı da `ref` olabilir, ama Typeset'in yazdığı yazar adı (beslemeler, paylaşım kartları) alandaki metnin kendisidir: kodlarla çalışıyorsanız `editor` gibi ayrı bir alan kullanın.

**Biçimli metin (`markup`):** sayfada `eval` ile içeriğe dönüşür; şablonda ve betikte düz metindir:

```typst
#import "@typeset/web:0.1.0": data-file

#for uye in data-file("ekip").uyeler [
  *#uye.ad:* #eval(uye.tanitim, mode: "markup")
]
```

## Veriden sayfa: `_from_data.toml`

Bir [veri dosyasındaki](#veri-dosyaları-data-file) her kayıt için kendiliğinden bir sayfa oluşturulabilir: ekipteki her kişiye bir profil, her ürüne bir tanıtım. Bunun için içerik klasörüne iki dosya konur.

```toml
# data/ekip.toml
[[uyeler]]
kod = "ayse"
ad = "Ayşe Yılmaz"
gorev = "Editör"
katildi = 2024-03-01
tanitim = "Yazar ve *editör*."
```

```toml
# content/ekip/_from_data.toml
data = "ekip"        # data/ekip.toml
items = "uyeler"     # dosyanın içindeki liste
slug = "kod"         # adresin son parçası: /ekip/ayse/

[fields]             # sayfanın alanı = kaydın alanı
title = "ad"
date = "katildi"
summary = "{ad}, {gorev}"
```

```typst
// content/ekip/_item.typ
#import "@typeset/web:0.1.0": item

*Görevi:* #item().gorev

#eval(item().tanitim, mode: "markup")
```

`_item.typ` her kaydın sayfasıdır; `item()` o kaydı verir (tarihler `datetime`'dır).

| Anahtar | Ne işe yarar |
|---|---|
| `data` | Veri dosyasının adı (zorunlu) |
| `items` | Dosyanın içindeki listenin yolu (`"kurum.uyeler"`). Dosyanın kendisi listeyse (CSV) yazılmaz |
| `slug` | Adresin son parçasını veren alan; varsayılan `slug`. Değer adrese uygun hale getirilir: "Ayşe Yılmaz" → `ayse-yilmaz` |
| `[fields]` | Sayfanın [frontmatter alanları](#frontmatter-alanları) ve geldikleri alanlar |
| `[filter]` | Yalnızca bu değerleri taşıyan kayıtlar: `gorev = "Editör"`, `sehir = ["Muş", "Van"]` (biri yeter) |
| `draft` | `true` olduğunda sayfayı taslak yapan alan |
| `lang` | Sayfanın dilini veren alan (aşağıda) |
| `template` | Sayfanın Typst dosyası; varsayılan `_item.typ`. Klasöre göre (`"../_kisi.typ"`) ya da `/` ile site köküne göre |

- `slug` ve `[fields]`'teki değer bir alan adıdır; içteki alan `"adres.sehir"` diye yazılır. Süslü ayraçlarla birden çok alan birleştirilir: `slug = "{yil}-{kod}"`.
- Bu sayfaların öteki sayfalardan farkı yoktur: etiketleri, beslemeleri, aramayı, site haritasını, paylaşım görselini ve PDF'i alırlar. Klasörde `_collection.toml` varsa koleksiyona girerler; koleksiyonun [şeması](#şemalar-alanları-denetlemek) onlar için de geçerlidir.
- `_item.typ`'nin kendi `#metadata(…)<frontmatter>`'ı olabilir (ör. hepsine aynı `template`); `[fields]`'ten gelen değer onun yerine geçer.
- Aynı klasörde elle yazılmış sayfalar da bulunabilir. Bağlantılarda sayfanın dosyası varmış gibi yazılır: `#page-link("/content/ekip/ayse.typ")`.
- Kayıtlar liste yerine adlı tablolarsa (`[ayse]`, `[ali]`) tablonun adı `slug` olur.
- Bir kayıt değişince yalnızca onun sayfası yeniden derlenir.
- Eksik `slug`, yanlış türde bir değer ya da aynı adrese düşen iki kayıt, veri dosyasındaki satırıyla hatadır. Boş bir liste ya da hiçbir kayıtta olmayan bir alan adı uyarıdır.

**Çok dilli sitede** iki yol vardır:

- **Dil başına dosya:** `data/ekip.tr.toml` ve `data/ekip.en.toml` için `data = "ekip.{lang}"`. Aynı `slug`'ı taşıyan sayfalar birbirinin çevirisi olur.
- **Kayıtta dil:** her kayıtta `dil = "en"` gibi bir alan ve `lang = "dil"`. Alanı olmayan kayıt varsayılan dildedir. Adresleri farklı çevirileri bağlamak için `[fields]`'e `translation_key = "kod"` yazın.

İkisi de yazılmazsa sayfalar klasörün dilindedir (`content/en/…` İngilizce, ötekiler varsayılan dil).

## Etiketler, kategoriler ve diğer taksonomiler

Frontmatter'daki `tags` ve `categories` kendi sayfalarını oluşturur:

- `/tags/`: bütün etiketler ve kaçar yazı olduğu.
- `/tags/typst/`: `typst` etiketli yazılar, yeniden eskiye.
- `Typst` ile `typst` aynı etikettir; görünen ad, etiketi ilk kullanan sayfadaki yazımdır.

`site.toml`'daki `[taxonomies]` bölümüyle kendi taksonominizi (ör. dizi yazılar için `series`) ekleyebilir, beslemelerini ve sayfalamasını açabilirsiniz ([Yapılandırma](configuration.md#taxonomies)).

## Birbiriyle ilişkili sayfalar

`typeset` her sayfanın hangi sayfalarla ilişkili olduğunu kendisi hesaplar. `default` ve `docs` temaları bunları gösterir; kendi şablonunuzda `page.related` gibi, Typst'te `page().related` gibi okunur.

| Alan | Ne içerir |
|---|---|
| `related` | Ortak terimi en çok olan sayfalar |
| `series` | Sayfanın serisi: `name`, `url` (serinin sayfası), `position` (kaçıncı, 1'den), `total`, `pages`, `previous`, `next`; serisi yoksa boş |
| `previous`, `next` | Koleksiyonun sırasında bir önceki ve bir sonraki sayfa; yoksa boş. Yeniden eskiye sıralı bir blogda `next` daha eski yazıdır |
| `backlinks` | Bu sayfaya bağlantı veren sayfalar, adres sırasıyla |
| `word_count`, `reading_time` | Sözcük sayısı ve okuma süresi (dakika, yukarı yuvarlanır) |

### İlgili sayfalar

Ortak etiketi, kategorisi ya da başka bir taksonomide ortak terimi en çok olan sayfalar, en fazla üç tane, aynı dilde. Eşitlikte yeni olan önce gelir. Hangi taksonomilerin sayılacağı ve kaç sayfa olacağı `[build] related` ile ayarlanır ([Yapılandırma](configuration.md#build)).

### Seriler

Birbirini izleyen yazılar için `site.toml`'da `series` taksonomisini açın:

```toml
[taxonomies]
tags = {}
categories = {}
series = {}
```

Sonra her yazının frontmatter'ına serinin adını yazın:

```typst
#metadata((
  title: "Sahiplik",
  series: "Rust öğrenmek",
  series_order: 2,
))<frontmatter>
```

`series_order` yazılmayan yazılar onlardan sonra, eskiden yeniye dizilir; hiçbirinde yazmazsanız seri tarih sırasındadır. Bir yazı birden çok seri yazarsa `page.series` ilkidir. Serinin bütün yazıları `/series/rust-ogrenmek/` sayfasında da listelenir.

### Geri bağlantılar

`page-link` ile ya da `/hakkinda/` gibi bir adresle verilen bağlantılar sayılır. Site verisini kendisi okuyan sayfaların (`pages()` ile yazılmış bir arşiv gibi) bağlantıları sayılmaz: onları siz tek tek yazmadınız, liste üretti.

### Okuma süresi

Sayfanın metnindeki sözcüklerden hesaplanır; çizimler, denklemler ve betikler sayılmaz, Çince ve Japoncada her karakter bir sözcüktür. Hız `[build] reading_speed` ile değişir. Typst tarafında, site verisini kendisi okuyan bir sayfanın süresi (ve kendi içindeki `page().reading_time`, `page().word_count`) `none`'dur: metni o sırada henüz kesinleşmemiştir. Şablonlarda, `pdf.typ` ve `og.typ`'de her sayfanınki doludur.

## Sayfayı menüye eklemek

```typst
#metadata((
  title: "Hakkımızda",
  menu: "main",
)) <frontmatter>
```

Sayfa, dilinin `main` menüsüne başlığıyla girer. Menüdeki yeri ve yazısı için:

```typst
menu: (name: "main", weight: 10, title: "Biz", parent: "/kurum/"),
```

| Alan | Ne işe yarar |
|---|---|
| `name` | Menünün adı (zorunlu) |
| `weight` | Sırası: küçük olan önce; yazılmazsa `0`. Eksi olabilir |
| `title` | Menüdeki yazı; yazılmazsa sayfanın başlığı |
| `parent` | Altına gireceği menü öğesinin adresi: `site.toml`'daki bir öğe ya da menüdeki başka bir sayfa |

- Aynı ağırlıkta önce [`site.toml`'daki öğeler](configuration.md#menu) kendi sırasıyla, sonra sayfalar başlığa göre dizilir.
- Birden çok menü için liste yazın: `menu: ("main", (name: "footer", weight: 5))`.
- Menüde olmayan bir `parent`, satırıyla gösterilen bir hatadır; menüdeki adresler listelenir.
- Sayfa `site.toml`'da elle de yazılmışsa iki kez eklenmez: elle yazılan kalır, bir uyarı görürsünüz.
- Yayımlanmayan sayfalar (taslaklar, ileri tarihliler) menüye girmez.

Menüyü bir sayfanın içinde göstermek için: [`menu("main")`](#menüler-menu).

## Taslaklar ve ileri tarihli yazılar

- `draft: true` olan sayfa yayınlanmaz.
- Tarihi gelecekte olan sayfa o tarihe kadar yayınlanmaz. Yalnızca gün yazılmışsa o gün boyunca yayındadır. Sitenin o gün yeniden derlenmesi gerekir; tarih geldi diye kendiliğinden yayınlanmaz.
- `typeset dev` ikisini de gösterir (`typeset create`'in yazdığı `[env.development]` ayarı sayesinde). `typeset build --drafts --future` da gösterir.
- Yayındaki bir sayfanın taslağa verdiği bağlantı derleme hatasıdır; böylece yayında kırık bağlantı kalmaz.

## Bağlantılar

```typst
#link("https://typst.app")[Typst]           // başka site
#link("/hakkinda/")[hakkında sayfası]        // sitenin içi: / ile başlar
#link(<giris>)[girişe dön]                   // aynı sayfadaki bir etiket
```

- `/` ile başlayan bağlantılar siteye göredir. Site bir alt yolda yayınlanıyorsa (`https://ornek.com/blog/`) bu yol kendiliğinden eklenir.
- Sitenin içine verilen her bağlantı derlemede denetlenir; olmayan bir sayfaya ya da dosyaya bağlantı derleme hatasıdır (`broken link`). Başka sitelere verilen bağlantıları `typeset check --external` dener.
- Başka bir sayfaya **dosyasıyla** bağlanmak en sağlamıdır: adresi değişse de bağlantı çalışır (aşağıda `page-link`).

Başlıkların kendi `id`'leri vardır: `= Giriş Bölümü` → `#giris-bolumu`. Başlığa etiket verirseniz (`= Giriş <giris>`) `id` etiketin adı olur.

## Görseller

```typst
#figure(
  image("manzara.jpg", alt: "Gün batımında dağlar"),
  caption: [Kapadokya'da sabah.],
)
```

- Görsel dosyası sayfanın yanında durabilir (`content/yazilar/manzara.jpg`); sayfanın klasörüne göre yayınlanır (`/yazilar/manzara.jpg`).
- **Her görsele `alt` yazın:** görme engelli okuyucular ve arama motorları için. Yazılmazsa uyarı verilir. Süs görselinde `alt: ""` yazın.
- JPEG ve PNG'lerin küçük sürümleri (`[images] widths`) ve AVIF biçimi kendiliğinden üretilir. Tarayıcı ekrana uygun olanı seçer; orijinal dosya da yayınlanır.
- Görsellerin konum bilgisi (GPS) ve kamera bilgileri küçük sürümlerden silinir. Orijinal dosya olduğu gibi yayınlanır; gizlilik için yüklemeden önce temizleyin.
- `width: 50%` gibi Typst boyutları web'e taşınmaz; görsel sayfanın genişliğine uyar.
- **PDF görseller:** `image("diyagram.pdf")` PDF'in ilk sayfasını (ya da `page: 2` ile seçilen sayfayı) SVG'ye çevirip `<img>` olarak yayınlar; PDF dosyasının kendisi yayınlanmaz. Sayfanın PDF sürümünde PDF olduğu gibi gömülür. Ham piksel verisi (`format: (encoding: "rgb8", ...)`) PNG olarak yayınlanır.

## Typst öğeleri HTML'de

| Typst | Web sayfasında |
|---|---|
| `= Başlık` | bölüm başlığı (`<h2>`; sayfa başlığı `<h1>`'dir) |
| `*kalın*`, `_eğik_` | `<strong>`, `<em>` |
| `#text(...)`: kalınlık, eğiklik, renk, boyut, yazı tipi, dil | kalın `<b>`, eğik `<i>`; renk, boyut (`em` olarak, temanın boyutuna göre), yazı tipi ve diğer kalınlıklar `style` ile; başka dil `lang` ile. Typst'in kendi varsayılanları (başlıkların boyutu gibi) taşınmaz, onları tema belirler. Sayfanın başındaki bir `#set text(...)` bütün metne uygulanır; sitenin genel yazı tipi için temanın CSS'ini kullanın. Okuyucunun bilgisayarında olmayan yazı tipi yerine tarayıcı kendi fontunu kullanır. Renk, temanın açık ve koyu şemasında aynı kalır: tek bir renk ikisinde birden iyi okunmayabilir |
| `- madde`, `+ numaralı`, `/ Terim: açıklama` | listeler; `numbering` (`a)`, `I.`, `1.a.` …) ve `marker` (`→` …) Typst'teki gibi görünür, varsayılan `1.` ve `•` işaretlerini tema belirler |
| `#table(...)` | tablo; `table.header` başlık satırı olur |
| `#figure(...)` | şekil ve açıklaması; numarası Typst'ten |
| `#footnote[...]` | dipnot; sayfanın sonunda toplanır, geri dönüş bağlantısıyla |
| `#quote(block: true, attribution: [...])[...]` | alıntı ve kaynağı |
| `#outline()` | içindekiler |
| `#bibliography("kaynaklar.bib")`, `@anahtar` | kaynakça ve atıflar (Typst'in stilleriyle) |
| `#align(center)[...]`, `#set align(...)`, `#set par(justify: true)`, tablo `align` | yatay hizalama (`text-align`); dikey hizalama taşınmaz |
| `#grid(...)`, `#columns(...)` | ızgara ve sütunlar (düzeni tema kurar; küçük ekranda tek sütun) |
| `#line(length: 100%)` | yatay ayırıcı çizgi |
| `$ ... $` (matematik) | MathML (ya da `[build] math = "svg"` ile SVG); `cancel` içeren denklem SVG olur |
| `#block(fill: ..., inset: ..., stroke: ...)`, `#box(...)`, `#pad(...)` | zemin, kenarlık, köşe, iç boşluk ve boyut `style` ile |
| `#stack(dir: ltr, ...)` | yan yana ya da alt alta öğeler (metin olarak kalır) |
| çizimler (`rect`, `circle`, `curve`, CeTZ gibi paketler) | SVG |
| `#pagebreak()` | yok sayılır (web sayfasında sayfa yok) |

Karşılığı olmayan bir öğe SVG'ye çevrilir ve uyarı verilir. Bütün liste [ARCHITECTURE.md §10.5](ARCHITECTURE.md#105-eleman--html-eşleme-tablosu)'te.

### Kod

````typst
```rust
fn main() {
    println!("Merhaba");
}
```
````

Kod dile göre renklendirilir; renkler temanın CSS'inden gelir (açık ve koyu tema). Dil yazılmazsa ya da bilinmiyorsa kod düz gösterilir. Satır içi kod: `` `typeset build` ``.

### Matematik

```typst
Pisagor: $a^2 + b^2 = c^2$.

$ integral_0^1 x^2 dif x = 1/3 $ <integral>
```

Satır içi denklemler metnin çizgisine oturur; blok denklemler ortalanır, numaraları aynı satırda sağdadır.

- **MathML (varsayılan):** denklemler tarayıcının kendi matematik dilinde yazılır: metin seçilip kopyalanabilir, yazı boyutuyla büyür, ekran okuyucular denklemi yapısıyla okur. Görünüm Typst'inkine yakındır, çünkü matematik içeren sayfalar Typst'in matematik fontunu (New Computer Modern Math, `/assets/typeset/` altında, yaklaşık 660 KB, bir kez indirilir) yükler. Matematiksiz sayfalar bu fontu yüklemez.
- **Denklemde metin:** denklem içindeki `#strong[...]`, `#emph[...]`, `#text(fill: ...)[...]`, `#underline`, `#strike`, `#highlight`, `#smallcaps` biçimleriyle; `#link(...)` bağlantı olarak; `#box[...]` görünüşüyle; şekiller satır içi çizim olarak MathML'de kalır. `frac(1, 2, style: "skewed")` 1⁄2 olarak yazılır. Matematikteki yazı boyutu ve yazı tipi değişiklikleri taşınmaz; denklem matematik fontuyla yazılır.
- **Yedek olarak SVG:** MathML'de karşılığı olmayan bir yapı (`cancel`) içeren denklemin tamamı SVG çizimi olur; sayfanın geri kalanı MathML kalır.
- **Hepsi SVG:** `site.toml`'da `[build] math = "svg"`. Her denklem bir çizimdir; font yüklenmez, ama metin seçilemez.
- **Açıklama:** `#math.equation(alt: "...")` ile verilen metin, ekran okuyucuların denklem yerine okuyacağı açıklamadır. SVG'de `alt` yoksa denklemin düz metni okunur.
- **Tema:** matematiğin fontunu değiştirmek için temanın CSS'inde `math { font-family: ... }` yazmanız yeter; `typeset`'in kuralları her tema kuralına yenilir.

## Typst paketleri

```typst
#import "@preview/cetz:0.4.2": canvas, draw
```

- Typst Universe paketleri ilk kullanımda indirilir ve bilgisayarda saklanır.
- Kendi paketleriniz için Typst'in `@local` paketleri çalışır.
- Ağ olmadan derleme (Docker, CI) için paketleri siteyle birlikte saklayın: `typeset vendor` ([Yayına almak](deploy.md#ağsız-derleme-typeset-vendor)).

## `@typeset/web`: sayfadan siteye ulaşmak

`typeset` her sayfaya `@typeset/web` adlı yerleşik bir Typst paketi sunar:

```typst
#import "@typeset/web:0.1.0": site, page, pages, group-by, collection, terms, menu, page-link, class, raw-html, as-svg, script, data, data-file, item, island
```

### Site verisi

| Ad | Ne verir |
|---|---|
| `site` | `site.toml`'dan `title`, `author`, `base_url`, `default_lang`, `languages`, `menus`, `extra`, `taxonomies`; `theme` (temanın `name`, `version` ve ayarları `options`; tema yoksa `none`) |
| `page()` | Bu sayfanın bilgileri ve [ilişkili sayfalar](#birbiriyle-ilişkili-sayfalar) |
| `pages()` | Bütün sayfalar, adres sırasıyla; [sorgularla](#sorgular-pages-ve-group-by) süzülür |
| `group-by(sayfalar, "year")` | Sayfaları gruplar |
| `menu("main")` | [Menü](#menüler-menu): `site.toml`'daki öğeler ve kendini ekleyen sayfalar |
| `collection("yazilar")` | Bir koleksiyonun sıralı sayfaları, sayfanın dilinde |
| `terms("tags")` | Bir taksonominin terimleri: `name`, `slug`, `url`, `pages` |

Her sayfa bilgisinde şunlar vardır: `path` (kaynak dosya), `url`, `lang`, `title`, `date`, `updated`, `summary`, `draft`, `noindex`, `weight`, `reading_time`, `translation_key`, `translations` (öteki dillerdeki sürümler: `lang`, `url`, `title`), `authors`, `terms` (taksonomiye göre: `terms.tags`), `term_links` (aynısı bağlantılarıyla: `name`, `slug`, `url`), `frontmatter` (serbest alanlar dahil hepsi).

Ana sayfada son üç yazı:

```typst
#import "@typeset/web:0.1.0": pages, page-link

#for yazi in pages(collection: "yazilar", limit: 3) [
  - #page-link(yazi.path)[#yazi.title] (#yazi.date.display("[day].[month].[year]"))
]
```

- Frontmatter, site verisini kullanamaz (`title: site.title` gibi).

### Sorgular: `pages` ve `group-by`

`pages()` istediğiniz sayfaları seçer:

```typst
#pages(collection: "yazilar", limit: 5)                      // koleksiyonun ilk beşi
#pages(taxonomy: "tags", term: "typst", sort: "title")       // typst etiketliler, başlık sırasıyla
#pages(where: p => "typst" in p.terms.tags and p.date != none, sort: "-date")
```

| Seçenek | Ne yapar |
|---|---|
| `collection` | Yalnızca bu koleksiyonun sayfaları, koleksiyonun sırasıyla |
| `taxonomy`, `term` | Yalnızca bu terimi taşıyanlar, yeniden eskiye (`term`: adı ya da adresteki yazımı). Yalnız `taxonomy`: herhangi bir terimi olanlar |
| `lang` | `"en"` ya da bütün diller için `none`. Yazılmazsa koleksiyon ya da taksonomi sorulduğunda sayfanın dili, yoksa bütün diller |
| `where` | Sayfayı alıp `true`/`false` veren bir işlev |
| `sort` | Bir alan ya da alanlar dizisi: `"-date"` (yeniden eskiye), `("weight", "title")`. Sayfanın kendi alanı, yoksa frontmatter'daki alan kullanılır. Metinler `lang`'ın, yazılmadıysa sayfanın dilinin alfabe sırasındadır. Alanı olmayan sayfalar sona, eşitler dosya yolu sırasına dizilir |
| `limit`, `offset` | En fazla kaç sayfa; baştan kaçı atlanacak |

Olmayan koleksiyon, taksonomi ya da hiçbir sayfada bulunmayan bir `sort` alanı hatadır.

`group-by` bir listeyi gruplar. Yıllara göre bir arşiv:

```typst
#import "@typeset/web:0.1.0": pages, group-by, page-link

#for yil in group-by(pages(collection: "yazilar", sort: "-date"), "year") [
  == #yil.name
  #for yazi in yil.pages [
    - #page-link(yazi.path)[#yazi.title]
  ]
]
```

- Neye göre: `"year"`, `"month"`, bir taksonomi (`"tags"`), bir alan (`"lang"`, frontmatter'daki `"seviye"`) ya da bir işlev (`p => p.title.first()`).
- Her grupta `name` (`2026`, `"2026-12"`, terimin adı ya da alanın değeri), `date` (yılın ya da ayın ilk günü), `url` (terimin sayfası) ve `pages` vardır.
- Gruplar ilk sayfalarının sırasındadır, taksonomininkiler ad sırasında. Değeri olmayan sayfalar sonda, adı `none` olan gruptadır. Birden çok etiketi olan sayfa her etiketin grubunda yer alır.

### Menüler: `menu`

`menu("main")` menünün öğelerini verir: `site.toml`'da yazılanlar ve [kendini ekleyen sayfalar](#sayfayı-menüye-eklemek), sırasıyla.

```typst
#import "@typeset/web:0.1.0": menu

#for oge in menu("main") [
  - #link(oge.url)[#oge.title] #if oge.active [(buradasınız)]
]
```

Her öğede `title`, `url`, `children` (altındaki öğeler), `current` (bu sayfa) ve `active` (bu sayfa ya da bu sayfa onun altında) vardır. Başka bir dilin menüsü: `menu("main", lang: "en")`. `site.menus` ise yalnızca `site.toml`'da yazılanlardır.

### Veri dosyaları: `data-file`

Bir ekip listesi, fiyatlar ya da ürünler gibi bilgiler sayfaların içine değil `data/` klasörüne yazılır; her sayfa, şablon ve betik aynı dosyayı adıyla okur:

```toml
# data/ekip.toml
[[uyeler]]
ad = "Ayşe Yılmaz"
gorev = "Editör"
katildi = 2024-03-01
```

```typst
#import "@typeset/web:0.1.0": data-file

#for uye in data-file("ekip").uyeler [
  - #uye.ad (#uye.gorev), #uye.katildi.year()'ten beri
]
```

- **Ad**, dosyanın `data/` içindeki yoludur, uzantısız: `data/ekip.toml` → `"ekip"`, `data/kurum/birimler.yaml` → `"kurum/birimler"`.
- **Biçimler:** `.toml`, `.json`, `.yaml` (`.yml`) ve `.csv`. `data/` içindeki başka dosyalara bakılmaz.
- **CSV:** ilk satır sütun adlarıdır; her satır bir sözlük olur: `#for satir in data-file("fiyatlar") [#satir.urun: #satir.fiyat]`. Bütün değerler metindir; hesap için `int(satir.adet)` ya da `float(satir.fiyat)` yazın ya da dosyaya [şema](#veri-dosyası-şeması) verin.
- **Tarihler:** TOML'daki tarihler Typst'te `datetime`'dır (`.display()` çalışır); şablonlarda ve betiklerde `2024-03-01` gibi metindir.
- **Tema:** tema da `data/` ile veri verebilir. Sitede aynı adlı dosya varsa temanınkinin yerine geçer; ikisi birleştirilmez, uzantıları farklı olabilir.
- Aynı klasörde aynı adı iki dosya (`ekip.toml` ve `ekip.json`) ya da bir dosyayla bir klasör (`ekip.toml` ve `ekip/a.toml`) taşıyamaz.
- **Şema:** `data/ekip.schema.toml` dosyanın alanlarını denetler, türlerini ve varsayılanlarını verir: [Veri dosyası şeması](#veri-dosyası-şeması).
- **Her kayda bir sayfa:** [Veriden sayfa](#veriden-sayfa-_from_datatoml).
- Bozuk bir dosya, hiçbir sayfa kullanmasa da derlemeyi durdurur: `data/ekip.toml:4:8: …`. Olmayan bir ad, sayfadaki `data-file` satırında hatadır ve var olan adları listeler.
- Bir veri dosyası değişince yalnızca onu okuyan sayfalar yeniden derlenir.

Şablonda aynı dosya [`data.ekip`](templates.md#veri-dosyaları-data), TypeScript'te [`import ekip from "typeset/data/ekip"`](scripts.md#veri-dosyaları-typesetdata) ile okunur. Veriyi her derlemede bir API'den getirmek için: [Kanca örnekleri](extending.md#örnekler).

`data-file` ile aşağıdaki `data` ayrı şeylerdir: `data-file` dosyadan okur, `data` sayfadaki bir değeri betiğe verir.

### Sayfalar arası bağlantı: `page-link`

```typst
#page-link("ilk-yazi.typ")[İlk yazı]               // aynı klasördeki sayfa
#page-link("../hakkinda.typ")[Hakkında]             // üst klasördeki
#page-link("/content/hakkinda.typ")[Hakkında]       // site köküne göre
#page-link("ilk-yazi.typ#giris")[Girişe]            // sayfadaki bir başlığa
```

Bağlantı dosyaya verilir; `typeset` sayfanın son adresini (`slug` dahil) kendisi yazar. Olmayan ya da taslak bir sayfaya bağlantı derleme hatasıdır.

### HTML'e işaret koymak

```typst
#class("uyari")[Bu bir uyarı kutusudur.]       // <div class="uyari">…</div>
#class("rozet", inline: true)[yeni]             // <span class="rozet">yeni</span>
#raw-html("<iframe src=\"https://...\"></iframe>")
#as-svg(alt: "Akış şeması")[#diyagram]          // içeriği zorla SVG yapar
```

- `class`: temanın CSS'inde biçimlendirilecek kutular ve etiketler için.
- `raw-html`: HTML'i olduğu gibi yazar, **hiç denetlenmez**; yalnızca güvendiğiniz kodla kullanın.
- `as-svg`: bir içeriği HTML'e çevirmek yerine Typst'te göründüğü gibi resim olarak gösterir.

PDF'e derlendiğinde bu işaretlerin içerik dışında bir etkisi yoktur.

### Betikler ve veri: `script` ve `data`

Bir betik yalnızca bazı sayfalarda gerekiyorsa (bir grafik, bir harita) şablona değil sayfaya eklenir; Typst'teki veri de betiğe böyle verilir:

```typst
#import "@typeset/web:0.1.0": script, data

#data("grafik", (baslik: "Satışlar", degerler: (3, 1, 4)))
#script("js/grafik.ts")
```

Betik veriyi `import { data } from "typeset"` ile okur. Ayrıntılar: [TypeScript betikleri](scripts.md#sayfada-script-ve-data).

### Etkileşimli parçalar: `island`

Sayfanın bir yerine bir bileşen koyar; gövdesi, betik gelene kadar (PDF'te ve beslemelerde her zaman) görünen içeriktir:

```typst
#import "@typeset/web:0.1.0": island

#island("islands/quiz.tsx", props: (level: 2), load: "visible")[Sınav yükleniyor…]
```

Ayrıntılar: [Etkileşimli parçalar](islands.md).

### Typst'in `html` modülü

Typst'in kendi `html` modülü de çalışır; HTML öğesini doğrudan yazmanın Typst'teki yoludur:

```typst
#html.elem("article", attrs: (class: "kart"))[Kartın *metni*.]
#html.details[#html.summary[Devamı] Gizli metin.]
Kısayol: #html.elem("kbd")[Ctrl] + #html.elem("kbd")[C]
#html.frame[#diyagram]                              // as-svg gibi
```

- Gövde normal Typst içeriğidir; başlıklar, listeler, bağlantılar içinde de çalışır.
- `raw-html` gibi denetlenmez, ama düzgün olmalıdır: `<br>` gibi boş öğeler gövde alamaz; `<script>` ve `<style>` gövdesi yalnızca metin (dize ya da `raw` kod) olabilir.
- `<html>`, `<head>` ve `<body>` şablonların işidir; `<head>` için şablona ekleyin ([templates.md](templates.md)).
- Sayfa içi `<script>` ve `<style>`, hazır yayın ayarlarındaki `Content-Security-Policy` yüzünden çalışmaz ([deploy.md](deploy.md)); betiği `assets/`'e koyup `script()` ile ekleyin, veriyi `data()` ile verin (yukarıda), stili temanın dosyalarına koyun.
- Sayfanın PDF'inde ve denklem içinde bu öğelerin yalnızca içeriği görünür (`<details>` açık hâliyle).

## Çok dilli siteler

`site.toml`:

```toml
default_lang = "tr"
languages = ["tr", "en"]
```

- Varsayılan dilin sayfaları kökte, diğer dillerinkiler kendi klasöründe durur: `content/en/about.typ` → `/en/about/`.
- Dil dosya adıyla da verilebilir: `content/hakkinda.en.typ`.
- **Çeviriler birbirine bağlanır:**
  - Dosya yolu aynı olan sayfalar kendiliğinden eşleşir: `content/kurulum.typ` ile `content/en/kurulum.typ` (ya da `content/kurulum.en.typ`).
  - Adları farklıysa (`hakkinda.typ` ile `en/about.typ`) ikisine de aynı `translation_key`'i verin: `translation_key: "about"`. Aynı dilde iki sayfa aynı anahtarı taşıyamaz.
  - Koleksiyon listeleri de böyle bağlanır: `yazilar/index.typ` ile `en/posts/index.typ`'e aynı `translation_key`'i verin. Aynı adlı koleksiyonlar, etiket listeleri ve aynı etiketin sayfaları kendiliğinden bağlıdır.
  - `<head>`'e ve site haritasına `hreflang` bağlantıları yazılır; arama motorları her ziyaretçiye kendi dilindeki sürümü gösterir. `default` teması sayfanın altında öteki dillerdeki sürümlere bağlantı verir.
- **Typst sayfanın dilini bilir:** Tırnaklar ve dile bağlı öteki kurallar sayfanın diline uyar (`de`: „…“). `#set text(lang: …)` yazmanız gerekmez.
- **Koleksiyonlar, etiketler ve beslemeler her dilde ayrıdır:** `/en/posts/atom.xml`, `/en/tags/`.
- **Dile özel site adı ve menüler** `site.toml`'daki `[lang.en]` bölümüne yazılır; bkz. [Ayarlar](configuration.md#dillere-özel-ayarlar-langdil).
- **Arayüz sözcükleri** ("Sonraki", "İçindekiler", ay adları) `i18n/<dil>.toml` dosyalarından gelir; bkz. [Şablonlar](templates.md#arayüz-sözcükleri-i18n).

## 404 sayfası ve eski adresler

- `content/404.typ` sitenin "sayfa bulunamadı" sayfasıdır (`/404.html`). Diğer dillerde `content/en/404.typ`. Yazmazsanız her dil için sade bir sayfa üretilir (`/en/404.html`).
- Bir yazının adresi değişirse eski adresi `aliases`'a yazın: `aliases: ("/eski/yazi/",)`. Eski adres yeni adrese yönlendirir; Docker ve Caddy ile yayında gerçek bir kalıcı yönlendirmedir (301).

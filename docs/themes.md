# Temalar

Tema, bir sitenin görünümünü veren hazır klasördür: şablonlar, CSS ve TypeScript, arayüz sözcükleri. Site `themes/<ad>/` altındaki temayı `site.toml`'da adıyla seçer:

```toml
theme = "default"
```

Site, temanın herhangi bir dosyasını kendi aynı yoldaki dosyasıyla ezebilir: sitenin `templates/page.html`'i temanınkinin yerine geçer ([Şablonlar](templates.md#şablonlar-nerede-aranır)).

Bu sayfada:

- **Tema kullanmak:** [hazır temalar](#hazır-temalar), [kurmak](#tema-kurmak), [ayarlamak](#temayı-ayarlamak), [güncellemek](#temayı-güncellemek), [bir dosyasını değiştirmek](#temanın-bir-dosyasını-değiştirmek).
- **Tema yazmak:** [başlamak](#tema-yazmak), [klasörü](#bir-temanın-klasörü), [`theme.toml`](#themetoml), [ayarları](#temanın-ayarları), [başka bir temayı genişletmek](#başka-bir-temayı-genişletmek), [Typst yardımcıları](#temanın-typst-yardımcıları), [npm paketleri](#temanın-npm-paketleri).
- **[Tema yayımlamak](#tema-yayımlamak).**

## Hazır temalar

Typeset iki temayla gelir. Adlarıyla, ağ gerekmeden kurulurlar:

```sh
typeset create sitem --theme docs     # yeni siteyle birlikte
typeset theme add default             # var olan siteye
```

Yeni bir Typeset sürümü temanın yeni hâlini getirirse `typeset theme upgrade docs` onu kurar.

**`default`: blog ve rehber.** Üstte menü ve arama, ortada metin; yazı listeleri, etiketler, sayfalama, yazarlar, okuma süresi; yazının üstünde serisi, altında ilgili sayfalar ve koleksiyondaki önceki ve sonraki yazı.

| Ayar | Tür | Varsayılan | Açıklama |
|---|---|---|---|
| `accent`, `accent_dark` | color | `"#0b5cad"`, `"#7cb7ff"` | Bağlantı ve düğmelerin rengi, açık ve koyu görünümde |
| `font` | `sans` \| `serif` \| `mono` | `"sans"` | Metnin yazı tipi ailesi; font indirilmez |
| `toc` | bool | `false` | Her sayfada içindekiler |
| `list` | `list` \| `cards` | `"list"` | Yazı listelerinin görünümü |

**`docs`: belge sitesi.** Solda bütün koleksiyonların menüsü (küçük ekranda düğmeyle açılır), üstte geniş arama, sağda sayfanın başlıkları, altta önceki ve sonraki sayfa; seriler, ilgili sayfalar ve okuma süresi.

| Ayar | Tür | Varsayılan | Açıklama |
|---|---|---|---|
| `accent`, `accent_dark` | color | `"#0f6b63"`, `"#5fd6c6"` | Bağlantıların ve menüde açık olan sayfanın rengi |
| `font` | `sans` \| `serif` \| `mono` | `"sans"` | Metnin yazı tipi ailesi; font indirilmez |
| `sections` | metin listesi | `[]` | Menüdeki koleksiyonlar, sırasıyla (`["rehber", "api"]`); boşsa hepsi. Çok dilli sitede her dilin adlarını yazın |
| `toc` | bool | `true` | Sayfanın yanında başlıkları |
| `repository` | url | | Projenin kaynak kodu; menüde bağlantı olur |
| `edit_url` | url | | Sitenin klasörünün düzenleme adresi (`https://github.com/ad/depo/edit/main`); her sayfaya "Bu sayfayı düzenle" bağlantısı koyar |

Menüdeki koleksiyonlar, klasörlerindeki `index.typ`'nin `weight`'ine, sonra başlığa göre dizilir; iç içe koleksiyonlar iç içe görünür. Koleksiyonda olmayan sayfalar menüde yer almaz: onları `site.toml`'daki `[menu]` ile üst menüye koyun.

Bir sayfa içindekileri kendi `toc: true` ya da `toc: false` alanıyla açıp kapatır (iki temada da). `docs` sayfalara üç kutu da verir:

```typst
#import "@typeset/theme:0.1.0": note, tip, warning
#warning(title: [Önce yedekleyin])[Bu komut dosyaları siler.]
```

## Tema kurmak

```sh
typeset theme add https://github.com/ayse/belge.git#v1.2.0
```

Kaynak şunlardan biri olabilir:

| Kaynak | Örnek |
|---|---|
| Typeset'le gelen tema | `default`, `docs` |
| Git deposu; `#` sonrası etiket, dal ya da commit | `https://…/belge.git#v1.2.0`, `git@github.com:ayse/belge.git`, `file:///home/ayse/belge` |
| Bilgisayardaki bir klasör (adı `default` ya da `docs` ise başına `./` yazın) | `../belge`, `./docs` |
| `.tar.gz` dosyası ya da adresi | `belge-1.2.0.tar.gz`, `https://…/belge-1.2.0.tar.gz` |

Git kaynakları için bilgisayarda `git` kurulu olmalıdır; yalnızca istenen sürüm indirilir, geçmişi indirilmez.

Kurulum sırasında:

1. Tema `.typeset/tmp/` altına indirilir.
2. `theme.toml`'u denetlenir. Kurulacak temanın `theme.toml`'u olmalıdır, adı ve sürümü buradan alınır.
3. Tema bu Typeset sürümüyle çalışmıyorsa (`typeset = "…"`) kurulmaz.
4. Tema `themes/<ad>/`'ye taşınır ve `typeset.lock`'a yazılır. Aynı adla kurulu bir tema varsa önce onu kaldırmak gerekir.
5. Typeset, sitenin bu temayı kullanmasını isteyip istemediğinizi sorar. Evet derseniz `site.toml`'a `theme = "<ad>"` yazar; dosyadaki yorumlar ve düzen korunur.
6. Temanın betikleri sitenin `package.json`'unda olmayan npm paketleri istiyorsa (`[npm]`) bunlar listelenir. Typeset onları `typeset add` ile eklemeyi önerir.

`--yes` bütün soruları evet diye geçer. Komut terminalden çalışmıyorsa ve `--yes` verilmemişse soru sorulmaz; Typeset hiçbir şeyi değiştirmez, yalnızca ne yapılacağını söyler.

Tema başka bir temayı genişletiyorsa (`extends`), o temanın da ayrıca kurulması gerekir; Typeset bunu hatırlatır.

**Arşivler güvenli açılır.** Klasörün dışına çıkan yollar (`../`), mutlak yollar ve bağlantılar (symlink) içeren bir arşiv kurulmaz. Bir tema en fazla 50 MB ve 10.000 dosya olabilir.

### `typeset.lock`

Kurulan her temanın nereden geldiğini, hangi sürümün kurulduğunu ve dosyalarının özetini tutar:

```toml
version = 1

[[theme]]
name = "belge"
version = "1.2.0"
source = "https://github.com/ayse/belge.git"
ref = "v1.2.0"
commit = "3f2a…"
hash = "blake3:…"
```

`themes/` ve `typeset.lock` git'e eklenir. Böylece siteyi alan herkes aynı temayla derler. Bu dosyayı `typeset theme` komutları yazar; elle düzenlemeyin.

`typeset build` ve `typeset doctor` her derlemede kilidi denetler:

- Bir temanın dosyaları kurulduğundan beri değişmişse uyarı verirler; `--strict` ile bu bir hatadır. Temanın bir dosyasını değiştirmek için dosyanın kopyasını sitenin aynı yoluna koyun ([Şablonlar](templates.md#şablonlar-nerede-aranır)).
- Kilitte olup `themes/`'te olmayan bir tema hatadır. Hata mesajı, temayı yeniden kuran `typeset theme add` komutunu da verir.

Kilitte olmayan, elle `themes/`'e konmuş temalar da çalışır; bunlar denetlenmez.

### Listelemek ve kaldırmak

```sh
typeset theme list
typeset theme remove belge
```

`list` temaları sürümleri, kaynakları, sitenin hangisini kullandığı ve elle değişmiş olanlarla gösterir. `remove` temayı siler. Tema site ya da başka bir tema tarafından kullanılıyorsa önce sorar.

Yeni bir site bir temayla da başlayabilir: `typeset create site --theme <kaynak>`.

## Temayı ayarlamak

Temanın hangi ayarları olduğunu `typeset theme info <ad>` gösterir. Ayarlar `site.toml`'da `theme` tablo olarak yazılarak verilir:

```toml
[theme]
name = "docs"

[theme.options]
accent = "#8a3ffc"
repository = "https://github.com/ayse/proje"
```

Yazılmayan ayar temanın varsayılanını alır. Yanlış adlı ya da türü yanlış bir ayar derlemeyi durdurur ve satırını gösterir. Bir profil kendi ayarını kullanabilir ([Yapılandırma](configuration.md#temanın-ayarları-themeoptions)).

## Temayı güncellemek

```sh
typeset theme upgrade belge --dry-run       # yalnızca göster
typeset theme upgrade belge                 # göster, sor, kur
typeset theme upgrade belge --to v2.0.0     # git'te başka bir sürüme geç
```

Typeset temanın yeni halini kurulduğu yerden indirir (`typeset.lock`'taki kaynak). Önce neyin değişeceğini gösterir, sonra sorar:

- **Eklenen, değişen ve silinen tema dosyaları.**
- **Sitenin kendi kopyası olan dosyalar.** Sitenin kendi kopyasını tuttuğu bir tema dosyası değişmişse, temanın eski ve yeni hali arasındaki fark gösterilir. Böylece hangi değişikliği kendi kopyanıza taşıyacağınızı görürsünüz.
- **Ayarlar.**
  - Yeni sürüm bir ayarın adını değiştirdiyse (`renamed_from`) güncelleme `site.toml`'daki adı da değiştirir; yorumlar korunur.
  - Sitenin kullandığı bir ayar yeni sürümde yoksa güncelleme yapılmaz: önce o ayarı `site.toml`'dan çıkarın.
  - Yeni sürüm zorunlu bir ayar eklediyse ya da bir ayarın türünü değiştirdiyse, güncellemeden sonra `site.toml`'a ne yazılması gerektiği söylenir.

Temanın dosyaları kurulduktan sonra elle değiştirilmişse güncelleme durur, çünkü o değişiklikler silinir. Değişiklikleri sitenin kendi kopyasına taşıyın (aşağıda), sonra `--force` ile güncelleyin.

Git'ten kurulan bir tema, kurulduğu sürüm adına (`#main` gibi bir dal ya da `#v1.2.0` gibi bir etiket) bağlı kalır. Bir dal ilerledikçe güncelleme yenisini getirir; bir etiket aynı kalır. Başka bir sürüme geçmek için `--to` kullanılır.

## Temanın bir dosyasını değiştirmek

Tema dosyalarını yerinde değiştirmeyin: güncellemede silinirler. Dosyayı siteye alın ve orada değiştirin:

```sh
typeset theme eject belge assets/css/style.css
typeset theme eject belge templates/page.html --extend
```

İlki dosyayı sitenin aynı yoluna kopyalar; site artık kendi kopyasını kullanır. Şablonlarda `--extend` daha iyidir: temanınkini kopyalamak yerine onu genişleten boş bir şablon yazar (`{% extends "@theme/page.html" %}`) ve temanın blok adlarını listeler. Yalnızca değiştirmek istediğiniz bloğu yazarsınız; tema güncellendiğinde geri kalanı güncel kalır.

## Bir temanın klasörü

```text
themes/default/
  theme.toml      temanın kimliği (aşağıda)
  templates/      şablonlar (paylaşım görseli için og.typ, PDF için pdf.typ da burada)
  assets/         CSS, TypeScript, yazı tipleri, görseller
  i18n/           arayüz sözcükleri (tr.toml, en.toml…)
  static/         olduğu gibi kopyalanan dosyalar (favicon, robots.txt…)
  data/           veri dosyaları (TOML, JSON, YAML, CSV); site aynı adlısını koyarak değiştirir
  typst/lib.typ   sayfaların içe aktarabildiği Typst yardımcıları
```

## `theme.toml`

Temanın adını, sürümünü ve hangi Typeset sürümleriyle çalıştığını söyler. İsteğe bağlıdır: `theme.toml`'u olmayan bir tema da çalışır, adı klasörünün adıdır.

```toml
schema_version = 1
name = "belge"
version = "1.2.0"
typeset = ">=0.7, <1.0"
description = "Kenar menülü belge sitesi teması"
license = "MIT"
authors = ["Ayşe Yılmaz"]
homepage = "https://github.com/ayse/belge"
languages = ["tr", "en"]

[npm]
preact = "^10.24"
```

| Anahtar | Gerekli | Ne işe yarar |
|---|---|---|
| `schema_version` | evet | Dosya biçiminin sürümü; şimdilik `1` |
| `name` | evet | Temanın adı. Harf, rakam, `-` ve `_`; klasörün adıyla aynı olmalı |
| `version` | evet | Temanın sürümü, `1.2.0` biçiminde |
| `typeset` | hayır | Temanın çalıştığı Typeset sürümleri, ör. `">=0.7, <1.0"`. Kullanılan Typeset bunun dışındaysa derleme uyarı verir, `--strict`'te hata |
| `description`, `license`, `authors`, `homepage` | hayır | Tanıtım bilgileri |
| `extends` | hayır | Bu temanın üstüne kurulduğu başka bir tema ([aşağıda](#başka-bir-temayı-genişletmek)) |
| `languages` | hayır | `i18n/`'de sözcükleri olan diller |
| `npm` | hayır | Temanın betiklerinin içe aktardığı npm paketleri ve sürüm aralıkları. Tema kurulurken sitede olmayanlar listelenir ve eklenmesi önerilir |
| `options` | hayır | Temanın ayarları (aşağıda) |

Yanlış yazılmış ya da bilinmeyen bir anahtar derlemeyi durdurur ve satırını gösterir:

```text
themes/belge/theme.toml:4:1: unknown field `color`, expected one of `schema_version`, `name`, …
```

## Temanın ayarları

Tema, siteye bırakmak istediği seçimleri `[options]` altında tanımlar. Site bunları `site.toml`'da `[theme.options]` ile ayarlar ([Yapılandırma](configuration.md#temanın-ayarları-themeoptions)).

```toml
# theme.toml
[options.accent]
type = "color"
default = "#6B3FE7"
label = { tr = "Vurgu rengi", en = "Accent colour" }
css = "--accent"

[options.sidebar]
type = "enum"
values = ["left", "right", "none"]
default = "left"

[options.columns]
type = "int"
min = 1
max = 4
default = 2

[options.socials]
type = "list"
items = "url"
default = []
```

Kuralı olmayan bir ayar yalnızca türüyle yazılabilir: `subtitle = "string"` (`[options]` altında).

**Türler**

| `type` | Değer |
|---|---|
| `string` | Metin. `min`/`max` uzunluğu, `pattern` izinli biçimi sınırlar |
| `int`, `float` | Tam sayı, sayı. `min`/`max` |
| `bool` | `true` ya da `false` |
| `color` | `#rgb`, `#rrggbb` ya da `#rrggbbaa` |
| `url` | `https://…` adresi |
| `date`, `datetime` | `2026-12-01`; `datetime`'da istenirse saatiyle: `2026-12-01T09:30:00` |
| `enum` | `values` listesindeki metinlerden biri |
| `image` | Bir görselin yolu |
| `markup` | Typst biçimlendirmesi içeren metin; sayfada `eval(…, mode: "markup")` ile kullanılır |
| `list` | Liste; öğelerinin türü `items`'ta (`items = "url"` ya da tablo). `min`/`max` öğe sayısı |
| `object` | İç içe ayarlar; alanları `fields`'ta |

**Diğer anahtarlar**

| Anahtar | Ne işe yarar |
|---|---|
| `default` | Site yazmazsa kullanılan değer; türüne uymalı |
| `required` | `true` ise site yazmak zorunda (varsayılanı olan ayar zorunlu olamaz) |
| `label`, `description` | İnsanlar için ad ve açıklama; tek metin ya da dile göre tablo |
| `deprecated` | Ayar hâlâ çalışır ama kullanan siteye bu mesajla uyarı verilir |
| `renamed_from` | Ayarın eski adı: eski adı kullanan site uyarıyla çalışmaya devam eder |
| `css` | Ayarın değeri bu CSS özel özelliği olarak da verilir (ör. `--accent`); yalnızca tek değerli ayarlarda |

İçerik şemalarındaki `page` ve `ref` türleri tema ayarlarında kullanılamaz: tema, sitenin sayfalarını bilmez.

Tema, siteden beklediği veri dosyasını da tanımlayabilir: `data/ekip.schema.toml` sitenin `data/ekip.toml`'unu denetler ([Veri dosyası şeması](content.md#veri-dosyası-şeması)).

Temayı güncellerken bir ayarın adını değiştirdiyseniz `renamed_from` yazın; siteler bozulmaz, yalnızca uyarı alır.

### Ayarları kullanmak

Site ayarı yazmasa da her ayar bir değerle gelir: sitenin yazdığı, yoksa varsayılan, o da yoksa boş (`none`/`null`).

| Nerede | Nasıl |
|---|---|
| Şablonlar | `{{ theme.options.accent }}`; ayrıca `theme.name`, `theme.version` |
| Typst sayfaları | `#import "@typeset/web:0.1.0": site` → `#site.theme.options.accent` |
| TypeScript | `import { theme } from "typeset"` → `theme.options.accent`; türler temanın şemasından gelir, yanlış kullanım tür hatası verir |
| CSS | `css = "--accent"` yazılmış ayarlar `var(--accent)` olarak kullanılır |

`css` yazılmış ayarlar Typeset'in ürettiği küçük bir stil dosyasına yazılır (`/assets/typeset/theme.<özet>.css`) ve `typeset/head.html` onu yükler. Dosya `html:root` seçicisini kullanır; temanın kendi CSS'inde `:root` içinde verdiği varsayılanlardan her zaman üstündür:

```css
/* temanın CSS'i: Typeset dosyası yoksa bu değer kullanılır */
:root { --accent: #6B3FE7; }
a { color: var(--accent); }
```

Değerler CSS'e güvenli yazılır: renkler ve sayılar olduğu gibi, `true`/`false` `1`/`0` olarak, metinler tırnak içinde.

## Başka bir temayı genişletmek

Bir tema, başka bir temayı baştan yazmadan değiştirebilir: `theme.toml`'a `extends` yazar, yalnızca farklı olan dosyaları koyar.

```toml
# themes/docs/theme.toml
schema_version = 1
name = "docs"
version = "0.1.0"
extends = "base"
```

Genişletilen tema da `themes/` altında olmalıdır. En fazla 3 tema üst üste kurulabilir (site → `docs` → `base` → bir tane daha); temalar birbirini çember hâlinde genişletemez. İkisi de derlemeyi durdurur ve `extends` satırını gösterir.

**Hangi dosya kullanılır.** Bir dosya önce sitede, sonra temada, sonra genişlettiği temada, en son Typeset'in gömülü dosyalarında aranır; ilk bulunan kullanılır. Bu sıra şablonlar, `assets/`, `i18n/` sözcükleri (anahtar anahtar), `static/`, `data/` (dosya dosya, uzantıya bakmadan), `og.typ` ve `pdf.typ` için aynıdır.

**Ayarlar.** Tema, genişlettiği temanın ayarlarını devralır; yeni ayar ekleyebilir, var olan bir ayarın varsayılanını, adını (`label`) ya da `css` özelliğini değiştirebilir. Bunun için ayarı türüyle yeniden yazar; yazmadığı anahtarlar genişlettiği temadaki gibi kalır. Bir ayarın türünü değiştiremez: bu, o ayarı kullanan şablonları bozardı ve derlemeyi durdurur.

**Şablonları genişletmek.** `@theme/<ad>` bütün tema zincirinin şablonudur: sitenin şablonu bunu genişletir. Bir tema, genişlettiği temanın şablonunu ise adıyla genişletir: `@theme:<tema>/<ad>`.

```jinja
{# themes/docs/templates/page.html #}
{% extends "@theme:base/page.html" %}
{% block main %}<nav class="sidebar">…</nav>{{ super() }}{% endblock %}
```

Çalışan küçük bir örnek: [`examples/showcase/themes/guide/`](../examples/showcase/themes/guide/), `default`'u genişletir; renkleri ve liste görünümünü değiştirir, `default`'un önceki/sonraki kutusunun yerine kendi küçük bağlantılarını koyar.

Burada `@theme/page.html` yazılamaz: o, `docs`'un kendi `page.html`'ine çıkar, yani şablon kendini genişletmeye çalışır.

## Temanın Typst yardımcıları

Tema, sayfaların kullanabileceği Typst işlevlerini `typst/lib.typ`'de verir:

```typst
// themes/docs/typst/lib.typ
#let note(body) = block(fill: luma(240), inset: 8pt, body)
```

Sayfa bunu bir paket gibi içe aktarır:

```typst
#import "@typeset/theme:0.1.0": note
#note[Bu bir not.]
```

`@typeset/theme:0.1.0`, etkin temanın `typst/lib.typ`'sidir; temada yoksa genişlettiği temalardan bu dosyası olan ilkininki. Zincirdeki belirli bir temanınkini almak için `@typeset/theme-<tema>:0.1.0` yazılır (`@typeset/theme-base:0.1.0`). `lib.typ` `typst/` klasöründeki başka dosyaları da içe aktarabilir. Bu dosyalar değişince onları kullanan sayfalar yeniden derlenir.

## Temanın npm paketleri

Temanın betikleri (`assets/` altındaki TypeScript) npm paketi kullanıyorsa paketi `theme.toml`'a yazın:

```toml
[npm]
preact = "^10.24"
```

Paketler temanın değil sitenin `package.json`'unda durur; site hepsini tek yerden kurar ve güncel tutar. Tema kurulurken `typeset theme add` sitede olmayanları eklemeyi önerir. Tema güncellenip yeni bir paket isterse onu `typeset add <paket>` ile ekleyin.

## Tema yazmak

```sh
typeset theme new belge
```

Bu komut küçük ama çalışan bir tema oluşturur: kimliği ve iki örnek ayarıyla `theme.toml`, Typeset'in kendi şablonlarını genişleten `base.html` ve `page.html`, bir CSS dosyası, Türkçe ve İngilizce sözcükler, bir README. Sitenin klasöründe çalıştırırsanız tema `themes/belge/`'ye yazılır ve `typeset dev` ile hemen denenebilir.

### `typeset dev` ile çalışmak

`typeset dev` temanın bütün dosyalarını, genişlettiği temalarınkiyle birlikte izler:

- Şablon, sözcük, betik, görsel ya da `typst/lib.typ` değişince sayfa yenilenir.
- CSS dosyası değişince ya da yalnızca CSS'e giden bir ayar (`css = "--…"`) `site.toml`'da veya `theme.toml`'da değişince sayfa yenilenmez, yeni stil yerine konur: renkleri denerken sayfa kaldığı yerde durur.
- `theme.toml`'daki bir hata sunucuyu durdurmaz: dosya ve satır sayfanın üstünde gösterilir, düzeltene kadar sitenin son çalışan hâli sunulur.

Temayı kendi deposunda geliştiriyorsanız klasörünü siteye bağlayabilirsiniz (`ln -s ~/belge themes/belge`); oradaki değişiklikler de izlenir.

### Yayımlamadan önce denetlemek

```sh
typeset theme check          # temanın klasöründe
typeset theme check belge    # sitenin klasöründe, themes/belge
```

Komut temayı geçici bir klasöre kopyalar ve şunlara bakar:

- `theme.toml` ve ayar tanımları geçerli mi.
- Şablonlar doğru yazılmış mı; kullandıkları her `theme.options.…` ayarı `theme.toml`'da var mı.
- `languages`'taki her dilde bütün sözcükler var mı. Temanın bir dilde tanımladığı, şablonların `t("…")` ile kullandığı ve Typeset'in kendi sözcükleri sayılır; Typeset'inkiler Türkçe ve İngilizce hazır gelir, başka bir dilde tema verir. Ay adlarına bakılmaz.
- Şablonlar Typeset'in iç adlarını (`__…`) kullanıyor mu.
- Örnek bir site bu temayla sorunsuz derleniyor mu. Sitede başlıklar, listeler, kod, matematik, tablo, görsel, dipnot, sayfalanan bir koleksiyon, etiketler, arama, PDF ve paylaşım görselleri vardır; temanın her dilinde derlenir.
- Örnek sitenin HTML'i geçerli mi (yanlış kapanan etiket, iki kez kullanılan `id`), erişilebilirlik sorunu ya da kırık bağlantı var mı.

Uyarılar da denetimi başarısız sayar. Zorunlu ayarlara örnek bir değer konur; `pattern`'i olan zorunlu bir ayara değer uydurulamazsa örnek site derlenmez ve bu söylenir.

Tema başka bir temayı genişletiyorsa o tema yanındaki klasörde aranır: `belge/` için `../base/`.

### Ayar tablosu

`typeset theme info belge` ayarların tablosunu yazar; temanın README'sine yapıştırabilirsiniz. Açıklamalar `theme.toml`'daki `description`'dan, o yoksa `label`'dan gelir. `--lang tr` dilini seçer, `--format json` makinenin okuyacağı biçimde verir.

## Tema yayımlamak

Tema bir git deposudur; kayıt olunacak bir yer yoktur. `theme.toml` deponun en üst klasöründe durur:

```text
belge/
  theme.toml
  README.md
  LICENSE
  templates/  assets/  i18n/  …
```

Her sürümde:

1. `typeset theme check` hatasız ve uyarısız geçmeli.
2. `theme.toml`'daki `version`'ı artırın.
3. README'deki ayar tablosunu `typeset theme info` ile yenileyin.
4. Değişikliği commit'leyin ve sürümün adıyla bir etiket koyup gönderin:

   ```sh
   git tag v1.2.0
   git push origin main v1.2.0
   ```

Siteler temayı bu etiketle kurar ve yenisine geçer:

```sh
typeset theme add https://github.com/ayse/belge.git#v1.2.0
typeset theme upgrade belge --to v1.3.0
```

Yayımlanmış bir etiketi başka bir commit'e taşımayın; düzeltme için yeni bir sürüm çıkarın.

**Sürüm numarası** (`1.2.0`) siteye ne beklemesi gerektiğini söyler:

| Değişen | Ne zaman |
|---|---|
| Son sayı (`1.2.1`) | Yalnızca hata düzeltmesi |
| Ortadaki (`1.3.0`) | Yeni ayar, yeni şablon; ayarları `renamed_from` ile yeniden adlandırmak |
| İlk (`2.0.0`) | Ayar silmek ya da türünü değiştirmek, zorunlu ayar eklemek, şablon ya da blok adı silmek: sitenin bir şey yapmasını gerektiren her şey |

Silmek istediğiniz bir ayarı önce bir sürüm boyunca `deprecated` ile işaretleyin. `typeset` aralığını (`">=0.7, <1.0"`) temayı denediğiniz Typeset sürümlerine göre yazın.

Git kullanmadan da paylaşılabilir: klasörü `.tar.gz` yapın ve dosyayı ya da adresini verin. Böyle kurulan temada `--to` ile sürüm seçilemez.

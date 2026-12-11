# Temalar

Tema, bir sitenin görünümünü veren hazır klasördür: şablonlar, CSS ve TypeScript, arayüz sözcükleri. Site `themes/<ad>/` altındaki temayı `site.toml`'da adıyla seçer:

```toml
theme = "default"
```

Site, temanın herhangi bir dosyasını kendi aynı yoldaki dosyasıyla ezebilir: sitenin `templates/page.html`'i temanınkinin yerine geçer ([Şablonlar](templates.md#şablonlar-nerede-aranır)).

Temaları kurmak, güncellemek ve ayarlamak için komutlar (`typeset theme …`) yapım aşamasında; bu sayfa her adımla büyüyecek.

## Bir temanın klasörü

```text
themes/default/
  theme.toml      temanın kimliği (aşağıda)
  templates/      şablonlar
  assets/         CSS, TypeScript, yazı tipleri, görseller
  i18n/           arayüz sözcükleri (tr.toml, en.toml…)
```

## `theme.toml`

Temanın adını, sürümünü ve hangi Typeset sürümleriyle çalıştığını söyler. İsteğe bağlıdır: `theme.toml`'u olmayan bir tema da çalışır, adı klasörünün adıdır.

```toml
schema_version = 1
name = "belge"
version = "1.2.0"
typeset = ">=0.6, <1.0"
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
| `typeset` | hayır | Temanın çalıştığı Typeset sürümleri, ör. `">=0.6, <1.0"`. Kullanılan Typeset bunun dışındaysa derleme uyarı verir, `--strict`'te hata |
| `description`, `license`, `authors`, `homepage` | hayır | Tanıtım bilgileri |
| `extends` | hayır | Bu temanın üstüne kurulduğu başka bir tema (okunur; etkisi yapım aşamasında) |
| `languages` | hayır | `i18n/`'de sözcükleri olan diller |
| `npm` | hayır | Temanın betiklerinin içe aktardığı npm paketleri ve sürüm aralıkları (okunur; kurulumda kullanılması yapım aşamasında) |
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
| `date`, `datetime` | `2026-12-01`, `2026-12-01T09:30:00` |
| `enum` | `values` listesindeki metinlerden biri |
| `image` | Bir görselin yolu |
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

Temayı güncellerken bir ayarın adını değiştirdiyseniz `renamed_from` yazın; siteler bozulmaz, yalnızca uyarı alır.

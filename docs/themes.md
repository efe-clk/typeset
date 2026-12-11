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
| `options` | hayır | Temanın ayarları (okunur; `site.toml`'dan ayarlanması yapım aşamasında) |

Yanlış yazılmış ya da bilinmeyen bir anahtar derlemeyi durdurur ve satırını gösterir:

```text
themes/belge/theme.toml:4:1: unknown field `color`, expected one of `schema_version`, `name`, …
```

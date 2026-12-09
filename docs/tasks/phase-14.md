# Faz 14 — Tema ekosistemi: paket biçimi, kurulum, güncelleme

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 13.

## Bağlam

Bugün tek `default` tema var ve `themes/` klasörü elle kopyalanıyor. Site dosyaları temayı ezebiliyor (Faz 3.5). Bu faz temayı sürümlü, kurulabilir ve güncellenebilir bir paket yapar. Ayrı tema kayıt defteri **yok**: git deposu, yerel yol ya da `.tar.gz`.

## Adımlar

### 14.1 Tema paket biçimi

```toml
# theme.toml
name = "default"
version = "1.0.0"
typeset = ">=0.5, <1.0"
description = "..."
license = "MIT"

[options]
accent = { type = "color", default = "#6B3FE7" }
show_toc = { type = "bool", default = true }
```

- [ ] Tema içeriği: `templates/`, `assets/` (CSS + TypeScript), `i18n/`, isteğe bağlı `static/`
- [ ] Ayrıştırma ve doğrulama (konumlu hatalar, bilinmeyen anahtar = hata); sürüm aralığı için mevcut `nodejs-semver`

### 14.2 Tema ayarları

- [ ] `site.toml` `[theme.options]`; `theme.toml` şemasına göre tür denetimi (`string`, `bool`, `int`, `color`, `enum`); eksik olan varsayılanı alır
- [ ] Şablonlarda `theme.options.<ad>`; Typst'te `@typeset/web` üzerinden; CSS'e özel özellik olarak aktarma yolu belgede

### 14.3 Kurulum

- [ ] `typeset add theme <git-url[#ref] | ./yerel/yol | arşiv.tar.gz>` → `.typeset/themes/<ad>/`; `site.toml`'a `theme = "<ad>"` yazımı onayla ya da `--yes` ile
- [ ] Git için sistemdeki `git` çağrılır (yoksa açık hata); yeni Rust git bağımlılığı eklenmez
- [ ] `typeset.lock`: ad, kaynak, çözülen commit ya da arşiv BLAKE3 özeti, sürüm. `typeset build` kilitteki temayı yoksa kurar (Docker'da çalışmalı)
- [ ] `typeset create --theme <...>` aynı yolu kullanır
- [ ] Site içindeki `themes/<ad>/` düzeni çalışmaya devam eder

### 14.4 Güncelleme

- [ ] `typeset upgrade theme <ad> [--to <ref>]`: yeni sürüm geçici klasöre iner; değişen/eklenen/silinen dosyalar ve sitenin ezdiği dosyalardan temada değişenler listelenir; site dosyalarına dokunulmaz; onaysız yazılmaz; `--yes`; kilit güncellenir
- [ ] Uyumsuz `typeset` aralığı: kurulumda hata, derlemede konumlu uyarı

### 14.5 Öncelik sırası

- [ ] site > kurulu tema > gömülü varsayılan; şablon, varlık, i18n ve static için testle sabitlenir

### 14.6 Referans temalar

- [ ] `examples/showcase/themes/default` → `theme.toml`'lu paket
- [ ] İkinci tema, farklı görsel dil (belge sitesi: kenar menü, sayfa içi içindekiler, öne çıkan arama); Faz 18'deki belge sitesinin temeli
- [ ] İki tema da showcase içeriğiyle `--strict` temiz (test)

### 14.7 Belgeler

- [ ] `docs/themes.md`: tema yazma, `theme.toml`, ayarlar, yayınlama (git deposu + etiket), kurma, güncelleme, ezme

## Testler

- [ ] `crates/typeset-site/tests/themes.rs`: yerel yol ve arşivden kurulum, kilit tekrarlanabilirliği, uyumsuz sürüm, ayar tür hataları, öncelik sırası, güncelleme farkı (git testi yerel `file://` depoyla, ağsız)

## Çıkış kriteri

İki farklı site aynı çekirdeği farklı tema/sürümle kullanıyor; güncelleme site ezmelerini bozmuyor; kilit dosyasıyla derleme tekrarlanabilir.

## Kapsam dışı

Tema kayıt defteri/pazarı, npm üzerinden tema dağıtımı, tema içinde Rust kodu.

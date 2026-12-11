# Faz 14 — Tema ekosistemi: paket, ayarlar, kalıtım, kurulum, güncelleme

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 13 (şablon genişletme `@theme/…` ve `@typeset/…` 13.5'te hazır).

## Bağlam: bugün ne var

- `site.toml`'da `theme = "<ad>"`, klasör `themes/<ad>/`. Katmanlar: şablon (`templates.rs`), varlık (`site.rs` `assets/`), arayüz sözcükleri (`i18n.rs`). Her birinde site temayı ezer, tema da gömülü varsayılanı.
- Temanın kimliği, sürümü, ayarları ve kaynağı yok. Klasör elle kopyalanıyor; güncellemenin yolu yok.
- `typeset add <paket>` npm paketleri için kullanılıyor. Bu yüzden tema komutları **ayrı bir grupta** olur (`typeset theme …`); `typeset add theme` npm'deki `theme` paketiyle karışırdı.
- Ayrı bir tema kayıt defteri ya da pazarı **yok**. Kaynaklar: git deposu, yerel klasör, `.tar.gz` arşivi.

## Sahibin kararı gereken noktalar

Fazın başında sorulur. Her birinde önerilen seçenek ilk sıradadır.

1. **Kurulan tema nerede durur?**
   - **Önerilen:** `themes/<ad>/`, git'e commit'lenir; `typeset.lock` kaynağını ve özetini tutar.
     - Docker/CI derlemesi ağ istemez.
     - Tema dosyaları gözle görülür.
     - Bugünkü düzen bozulmaz.
   - Alternatif: `.typeset/themes/<ad>/`, commit'lenmez, derlemede kilitten indirilir. Bu durumda Docker'da ağ gerekir, ya da `typeset vendor` temayı da kopyalar.
2. **Tema kalıtımı:** Bir tema başka bir temanın üstüne kurulabilsin mi (`extends = "default"`)?
   - Önerilen: evet, en fazla 3 kat.
3. **Temanın Typst yardımcıları:** Sayfalar `#import "@typeset/theme:0.1.0"` ile etkin temanın `typst/lib.typ`'sini alsın mı?
   - Önerilen: evet. Tema değişince sayfaların içe aktarması değişmez.

## Hedef kullanım

```sh
typeset theme add https://github.com/kisi/belge-temasi#v1.2.0
typeset theme list
typeset theme upgrade belge-temasi --to v1.3.0      # farkı gösterir, onay ister
typeset theme eject belge-temasi templates/page.html # dosyayı siteye kopyalar, ezmeye hazır
typeset create blogum --theme https://…              # yeni site, temasıyla
```

```toml
# site.toml
theme = "belge-temasi"

[theme.options]
accent = "#0F766E"
sidebar = "left"
show_toc = true
```

## Adımlar

### 14.1 Tema paketi: `theme.toml`

```toml
schema_version = 1
name = "belge-temasi"
version = "1.2.0"
typeset = ">=0.6, <0.8"        # uyumlu Typeset sürümleri
description = "Kenar menülü belge sitesi teması"
license = "MIT"
authors = ["…"]
homepage = "https://…"
extends = "default"            # isteğe bağlı, karar 2
languages = ["tr", "en"]       # i18n/ içinde sözcükleri olan diller

[npm]                          # temanın betiklerinin ihtiyaç duyduğu npm paketleri
preact = "^10.24"

[options.accent]
type = "color"
default = "#6B3FE7"
label = { tr = "Vurgu rengi", en = "Accent colour" }
css = "--accent"               # head.html bunu CSS değişkeni olarak yazar

[options.sidebar]
type = "enum"
values = ["left", "right", "none"]
default = "left"

[options.show_toc]
type = "bool"
default = true
```

- [ ] Temanın içeriği:
  - `templates/` (`og.typ` ve `pdf.typ` dahil)
  - `assets/` (CSS, TypeScript, yazı tipleri)
  - `i18n/`, `static/`, `typst/` (karar 3)
  - `data/` (Faz 16 bunu kullanır)
  - `README.md`, `screenshot.png` (isteğe bağlı)
- [ ] Ayrıştırma ve doğrulama:
  - Bilinmeyen anahtar hata verir.
  - Her hata dosya, satır ve anahtarla gösterilir.
  - Sürüm aralığı mevcut `nodejs-semver` ile okunur.
- [ ] `theme.toml`'u olmayan eski düzen `themes/<ad>/` uyarısız çalışmaya devam eder: adı klasör adı, sürümü "yerel", ayarı yok.
- [ ] Güvenlik sınırı: tema kanca **tanımlayamaz** (`[hooks]` yalnızca `site.toml`'da). Temanın TypeScript'i tarayıcı kodudur, derleme sırasında çalışmaz.

### 14.2 Ortak şema motoru ve tema ayarları

Faz 16 (koleksiyon şemaları, veri dosyası şemaları) aynı motoru kullanır. Bu yüzden ayrı bir modül olarak, temaya özel olmadan yazılır.

- [ ] `typeset-site/src/schema.rs` türleri:
  - Basit türler: `string`, `int`, `float`, `bool`, `color`, `url`, `date`, `datetime`, `enum`
  - Dosya: `image` (dosya var mı denetlenir)
  - Liste ve nesne: `list<T>`, `object` (iç alanlarla)
- [ ] Kısıtlar: `required`, `default`, `min`/`max`, `pattern` (regex), `values`, `deprecated = "mesaj"`, `renamed_from = "eski_ad"`.
- [ ] Hata iletileri: alan yolu (`options.colors.accent`), beklenen ve verilen tür, dosya ve satır; yazım hatası için "bunu mu demek istediniz" önerisi.
- [ ] `[theme.options]` şemaya göre denetlenir:
  - Eksik ayar varsayılanı alır.
  - Bilinmeyen ayar hata verir.
  - `renamed_from` ile eski ad uyarıyla kabul edilir.
- [ ] Ayarların okunduğu yerler:
  - Şablonlarda `theme.options.<ad>`; ayrıca `theme.name` ve `theme.version`.
  - Typst'te `site.theme.options` (`@typeset/web`).
  - TypeScript'te `import { theme } from "typeset"`, türleriyle (`env.d.ts`'e eklenir).
- [ ] `css = "--ad"` taşıyan ayarlar `:root { … }` olarak üretilen küçük bir CSS dosyasına yazılır (adı içerik özetiyle) ve `typeset/head.html` onu bağlar. Satır içi `<style>` kullanılmaz: CSP `style-src 'self'` buna izin vermiyor.
- [ ] `[env.<profil>]` içinde `theme.options` da ezilebilir (bugünkü profil kuralıyla).

### 14.3 Katmanlar ve kalıtım

- [ ] Sıra: site > tema > (üst tema > …) > gömülü varsayılan.
  - Her katman türü (şablon, varlık, i18n, static, data, typst, `og.typ`/`pdf.typ`) aynı sırayla çözülür.
  - Tek bir modül (`layers.rs`) tüm sırayı tutar; `templates.rs`, `i18n.rs` ve `site.rs` onu kullanır.
- [ ] `extends`:
  - En fazla 3 kat; döngü varsa iki temayı adıyla gösteren hata.
  - Üst tema da kurulu olmalı, kilitte ayrı satır olarak durur.
  - Ayar şemaları birleşir: alt tema bir ayarın varsayılanını değiştirebilir, türünü değiştiremez.
- [ ] Şablon adları:
  - `@theme/x.html` etkin temanınki.
  - `@theme:<ad>/x.html` belirli bir katmanınki: alt tema, üst temanın şablonunu genişletirken bunu kullanır.
  - `@typeset/x.html` gömülü olanı.
- [ ] Her katman türü için öncelik testi, kalıtımlı ve kalıtımsız.

### 14.4 Kurulum ve kilit dosyası

- [ ] `typeset theme add <kaynak> [--name <ad>] [--yes]`. Kaynaklar:
  - Git: `https://…`, `git@…`, `file://…`; `#ref` ile etiket, dal ya da commit.
    - Sistemdeki `git` kullanılır: `clone --depth 1`, sonra `checkout`.
    - Yeni bir Rust git bağımlılığı eklenmez; `git` yoksa açık bir hata verilir.
  - Yerel klasör.
  - `.tar.gz` (yerel ya da https; mevcut `ureq`).
- [ ] Kurulum adımları:
  1. Geçici klasöre indirilir.
  2. `theme.toml` doğrulanır.
  3. `typeset` sürüm aralığı denetlenir (uyumsuzsa hata).
  4. Hedefe taşınır (karar 1).
  5. `site.toml`'a `theme = "<ad>"` yazılır; onayla ya da `--yes` ile. Yorumlar korunur (`toml_edit`).
- [ ] `[npm]` bağımlılıkları sitenin `package.json`'ıyla karşılaştırılır. Eksik olanlar listelenir ve `typeset add` ile eklenmesi önerilir (onayla).
- [ ] Arşiv güvenliği:
  - Yol kaçışı (`../`), mutlak yol ve sembolik bağlar reddedilir.
  - Boyut sınırı vardır (ör. 50 MB) ve dosya sayısı sınırı vardır.
- [ ] `typeset.lock` (TOML, sıralı, tekrarlanabilir). Her tema için:
  - Ad, kaynak, istenen ref, çözülen commit.
  - Sürüm.
  - Dosya ağacının BLAKE3 özeti (yollar sıralı, içerikler dahil).
- [ ] `typeset build` ve `typeset doctor` kilidi denetler:
  - Tema klasörünün özeti kilitle uyuşmuyorsa "tema dosyası elle değişmiş" uyarısı verilir, `--strict`'te hata.
  - Kilitte olup diskte olmayan tema (karar 1'in alternatifi seçildiyse) kurulur, `--offline`'da hata verir.
- [ ] `typeset theme list`: kurulu temalar, sürümleri, kaynakları ve elle değişiklik olup olmadığı.
- [ ] `typeset theme remove <ad>`: tema kullanımdaysa onay ister.
- [ ] `typeset create --theme <kaynak>` aynı kurulum yolunu kullanır.

### 14.5 Güncelleme

- [ ] `typeset theme upgrade <ad> [--to <ref>] [--dry-run] [--yes]`:
  - Yeni sürüm geçici klasöre iner.
  - Liste: eklenen, değişen ve silinen tema dosyaları.
  - **Sitenin ezdiği dosyalardan temada değişenler** ayrıca işaretlenir; temanın eski ve yeni hali arasındaki fark gösterilir. Kullanıcı kendi kopyasına neyi taşıyacağını görür.
  - Ayar şeması değişiklikleri:
    - Kaldırılan ayar `site.toml`'da kullanılıyorsa hata.
    - `renamed_from` ile yeniden adlandırılan ayar için otomatik düzeltme önerilir.
    - Yeni zorunlu ayar için ne yazılacağı söylenir.
  - Tema dosyası elle değiştirilmişse (özet uyuşmuyorsa) `--force` olmadan durur.
  - Onaysız yazılmaz; kilit güncellenir.
- [ ] `typeset theme eject <ad> <dosya>`: temanın bir dosyasını sitenin aynı yoluna kopyalar ki site onu ezsin. Varsa üzerine yazmaz. Bir şablon için `{% extends "@theme/…" %}` ile başlayan iskelet de önerilebilir (`--extend`).

### 14.6 Tema yazarı araçları

- [ ] `typeset theme new <ad>`: iskelet tema. İçinde `theme.toml`, `base.html` (`@typeset/base.html`'i genişletir), bir CSS, bir i18n dosyası ve README.
- [ ] `typeset theme check [<klasör>]` (yayımlamadan önce):
  - `theme.toml` ve şema geçerli mi.
  - Her şablon ayrışıyor mu.
  - Şablonlarda kullanılan `theme.options.x` şemada var mı.
  - `__` iç değerlere erişim (13.5 uyarısı).
  - Gömülü örnek içerikle (her öğe türünü içeren küçük bir site) `--strict` derleme, HTML doğrulama ve erişilebilirlik denetimi (`a11y.rs`).
  - `languages`'taki her dil için i18n anahtarları eksiksiz mi.
- [ ] `typeset theme info <ad> [--format md|json]`: ayar tablosu (ad, tür, varsayılan, açıklama). Tema README'sine yapıştırılabilir.

### 14.7 `typeset dev` ile tema

- [ ] Tema dosyaları izlenir. Şablon, varlık ve i18n değişikliği bugünkü site katmanı gibi yenilenir.
- [ ] `[theme.options]` değişikliğinde yalnızca etkilenen çıktılar yenilenir (önbellek anahtarına ayarların özeti girer).
- [ ] `theme.toml` hatası dev'i durdurmaz; hata ekranında gösterilir.

### 14.8 Referans temalar

- [ ] `default` → `theme.toml`'lu paket, ayarlarıyla (vurgu rengi, içindekiler, yazı tipi ailesi, kart/liste görünümü).
- [ ] İkinci tema `docs` (belge sitesi):
  - Kenar menüsü (koleksiyon ağacından), sayfa içi içindekiler, öne çıkan arama.
  - Önceki/sonraki sayfa, "bu sayfayı düzenle" bağlantısı (ayar: depo adresi).
  - Faz 18'deki belge sitesinin temeli.
- [ ] Kalıtım örneği: showcase'te `default`'u genişleten küçük bir alt tema (testte kullanılır).
- [ ] Her tema showcase içeriğiyle `--strict`, HTML doğrulayıcı ve erişilebilirlik denetiminden temiz geçer (test).
- [ ] `typeset create --theme docs` gömülü temalardan kurar (ağ gerekmez).

### 14.9 Belgeler

- [ ] `docs/themes.md` (yeni), bölümler:
  - Tema kullanmak: kurmak, ayarlar, güncellemek, ezmek, `eject`.
  - Tema yazmak: düzen, `theme.toml` başvurusu, ayar türleri, CSS değişkenleri, kalıtım, Typst yardımcıları, npm bağımlılıkları.
  - Yayımlamak: git deposu ve etiket, sürümleme, `theme check`.
- [ ] `docs/templates.md`'nin "`default` teması" bölümü `themes.md`'ye bağlanır.
- [ ] `docs/reference/surface.md`: `theme.toml` şeması, `typeset theme` komutları, `typeset.lock` biçimi, yeni şablon adları.
- [ ] CHANGELOG ve geçiş notu (eski düzendeki temalar çalışmaya devam eder).

## Testler

- [ ] `crates/typeset-site/tests/themes.rs`:
  - Kurulum: yerel klasörden, arşivden, git'ten (yerel `file://` depo; ağ yok).
  - Kilit tekrarlanabilirliği.
  - Uyumsuz sürüm.
  - Ayar tür hataları ve konumları; `renamed_from` ve `deprecated`.
  - Öncelik sırası (her katman türü), kalıtım ve döngü hatası.
  - Güncelleme farkı ve ezme uyarısı.
  - Elle değişiklik algılama.
  - Arşiv güvenliği (`../`, sembolik bağ, boyut).
- [ ] CLI testleri: `theme add/list/upgrade/remove/eject/new/check/info`, `--yes`/`--dry-run`.
- [ ] `cached_equals_clean.rs`: tema ayarı değişir, tema dosyası değişir, tema değiştirilir.
- [ ] Tekrarlanabilirlik: aynı kilitle iki derleme bayt bayt aynı.

## Çıkış kriteri

- İki farklı site aynı çekirdeği farklı tema, sürüm ve ayarlarla kullanıyor.
- Tema güncellemesi sitenin ezdiği dosyaları bozmadan uygulanıyor ve ne değiştiğini gösteriyor.
- Kilit dosyasıyla derleme tekrarlanabilir.
- `typeset theme check` yayımlanacak bir temayı uçtan uca denetliyor.

## Kapsam dışı

- Tema kayıt defteri ya da pazarı.
- npm üzerinden tema dağıtımı.
- Temada Rust/WASM kodu ya da kanca.
- Bir sitede bölüm başına farklı tema.

# Faz 17 — Kararlılık ve 1.0

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 16. **Etiket push'u ve `main2` → `main` birleştirmesi sahibinin onayı olmadan yapılmaz.**

## Bağlam

Faz 8 ve 11'in yaklaşımı (çökme yalıtımı, `proptest`, "dev = temiz derleme") Faz 12–16'da eklenen parçalara uygulanır; public yüzey dondurulur; uyumluluk sözü yazılır.

## Adımlar

### 17.1 Çökme yalıtımı + rastgele girdi

- [ ] `typeset_html::guard` kapsamına: kanca çalıştırma, tema kurulumu ve kilit okuma, `theme.toml` ve `[theme.options]`, island props, veri dosyaları, koleksiyon şemaları, `from_data`
- [ ] `crates/typeset-cli/tests/crash.rs`'e her yeni koruma için `TEST_TYPESET_CRASH` noktası
- [ ] `proptest`: rastgele `theme.toml`, `typeset.lock`, `[hooks]`, şema tanımları, veri dosyaları, island props. Çökme yok, sonuç her seferinde aynı

### 17.2 "`typeset dev` = temiz derleme"

- [ ] `cached_equals_clean.rs` ikiz testine: kanca çıktısı değişir, tema güncellenir, tema ayarı değişir, island eklenir/silinir, veri dosyası değişir, şema bozulur ve düzelir
- [ ] `crates/typeset-cli/tests/dev.rs` hızlı kaydetme testine kanca ve veri dosyası

### 17.3 Public yüzeyin dondurulması

- [ ] `docs/reference/surface.md`'deki `kararlı` satırlar 1.0 yüzeyi olarak kilitlenir
- [ ] Anlık görüntü testleri: `@typeset/web` dışa aktarımları, `site.toml` şeması, `theme.toml` şeması, her alt komutun `--help` çıktısı
- [ ] Faz 12.6'daki `tfw` alias'ları 1.0'dan önce kaldırılmış olmalı (CHANGELOG'da)

### 17.4 Uyumluluk politikası

- [ ] `docs/compatibility.md`: SemVer (1.0+); minor/patch'te kararlı yüzeyde kırıcı değişiklik yok; kırıcı = major + geçiş rehberi + en az bir major boyunca uyarılı eski yol; Typst sürüm yükseltmesi = minor (çıktı farkı CHANGELOG'da); desteklenen platform: Linux x86_64 + ARM64
- [ ] `CHANGELOG.md` bölümleri standart: Eklenen / Değişen / Kullanımdan kalkan / Kaldırılan / Düzeltilen

### 17.5 Yönetişim

- [ ] `CONTRIBUTING.md` (geliştirme kurulumu, kalite kapıları, commit ve dil kuralları)
- [ ] `.github/ISSUE_TEMPLATE/`, `.github/pull_request_template.md` (Issues bugün kapalı; açılıp açılmayacağı sahibine sorulur)
- [ ] `SECURITY.md`: bildirim yolu; güven modeli (kancalar ve temalar site sahibinin güvendiği koddur)
- [ ] Lisans: kökte `LICENSE-MIT` ve `LICENSE-APACHE` var, `Cargo.toml` `MIT OR Apache-2.0`; README'ye lisans bölümü; ARCHITECTURE'daki "lisans seçilmedi" ifadesi düzeltilir

### 17.6 Belge tutarlılığı

- [ ] `docs/ARCHITECTURE.md`: durum "Taslak (onay bekliyor)" → onaylı; KR-11 yeni hali; depo durumu tek ifade; kalan `tfw` adları
- [ ] `docs/content.md`: `#set text` girişindeki ifade ile tablonun çelişkisi; "sayfa dili Faz 6'da" notu (6.1 bitti)
- [ ] Bütün `docs/` bağlantı ve çapa denetimi (5.10'daki yöntemle)

### 17.7 Ölçek ve hız

- [ ] `speed.rs`: 1.000 sayfada FOG-2 (kaydet→yenile p95 < 300 ms) kancalar, tema, island ve veri dosyalarıyla korunuyor
- [ ] 5.000 sayfalık üretilmiş sitede ilk derleme, önbellekli derleme ve bellek tepe değeri ölçülür; sonuç ARCHITECTURE'daki V-1 varsayımına yazılır

### 17.8 Sürüm 1.0.0 (hazırlık)

- [ ] `version = "1.0.0"`, CHANGELOG
- [ ] Docker imajı etiketleri `:1`, `:1.0`, `:1.0.0`, `:latest` (`docker.yml`)
- [ ] Sahibine sor: `main2` → `main` birleştirme (PR ile) ve `v1.0.0` etiketi

## Ek denetim

`cargo deny check`; showcase `--strict` temiz; haftalık `stability.yml` yeşil.

## Çıkış kriteri

Public yüzey dondurulmuş ve testle korunuyor; uyumluluk politikası yazılı; belgeler tutarlı; 1.0.0 yayına hazır (yayın sahibinin onayıyla).

# Faz 12 — Ad ve CLI: tfw → Typeset (12.3–12.9)

Ortak kurallar: [README.md](README.md). İş `main2` dalında.

## Bağlam

- Karar (sahibi, 09.12.2026): proje adı **Typeset**. Depo `efe-clk/typeset`, ikili `typeset`, Typst paketi `@typeset/web`, imaj `ghcr.io/efe-clk/typeset`.
- 12.2 (ad çakışma denetimi) tamam: `docs/decisions/12-ad-denetimi.md`. crates.io'da `typeset` adı başka bir projede; workspace `publish = false` olduğu için engel değil, crate adları `typeset-*` önekli olur. `PLAN.md`'de 12.2 kutusu henüz işaretli değil: ilk commit'te işaretle.
- `docs/decisions/12-ad-denetimi.md` dosya adı Türkçe (CLAUDE.md kuralına aykırı): `docs/decisions/12-name-check.md` olarak yeniden adlandır.
- 12.7'nin büyük kısmı zaten yapılmış (`ci.yml` ve `dist-workspace.toml` yalnızca Linux).

## Adımlar

### 12.3 Crate yeniden adlandırma (davranış değişmez)

- [ ] `crates/tfw-{html,typst,site,assets,server,cli}` → `crates/typeset-*` (`git mv` ile, geçmiş korunsun)
- [ ] Kök `Cargo.toml`: `[workspace.dependencies]` iç crate adları ve yolları; `repository = "https://github.com/efe-clk/typeset"`
- [ ] Bütün `use tfw_*` / `tfw_*::` → `typeset_*`; `TfwWorld` → `TypesetWorld`; `TEST_TFW_CRASH` → `TEST_TYPESET_CRASH`
- [ ] `tests/architecture.rs`: "yalnızca `typeset-typst` `typst-*`'a bağımlı olabilir" kuralı yeni adla
- [ ] `insta` anlık görüntüleri: yalnızca ad kaynaklı farklar kabul edilir; içerik farkı çıkarsa dur ve incele
- [ ] `licenses/THIRD-PARTY.md` yeniden üretilir (`licenses/about.toml`'daki komut)
- [ ] Bu adımda ikili adı `tfw` kalabilir; ikili ve komutlar 12.4'te

### 12.4 CLI gruplu yapı (`crates/typeset-cli/src/main.rs`)

Clap `#[command(name = "typeset")]`, ikili adı `typeset`.

| Grup | Komut | Eski |
|---|---|---|
| Yaşam döngüsü | `create <klasör> [--lang]` | `new` |
| | `dev`, `build`, `check` | aynı |
| | `preview` | yeni (12.5) |
| İçerik | `new page <yol> [--collection]` | `new-page` |
| | `new collection <yol>` | `new-page --collection` |
| Paket | `add <npm> [-D]`, `remove`, `install`, `vendor` | aynı |
| Bakım | `info` (yeni), `doctor`, `clean` | |
| Araçlar | `util render <dosya.typ>` | `render` |
| | `util highlight-css` | `highlight-css` |

- [ ] Çıkış kodları ve `--format json` aynen korunur. Not: `main.rs`'in başındaki yorum 0/1/2 diyor, `PLAN.md` 5.10 çıkış kodu 3'ten söz ediyor; koddaki gerçek durumu belgeyle eşitle
- [ ] `add theme` ve `upgrade theme` Faz 14'te gelir; şimdi boş iskelet eklenmez

### 12.5 Yeni komutlar

- [ ] `typeset preview [--root] [--out dist] [--port]`: `dist/`'i yerelde sunar (`typeset-server`'daki axum altyapısıyla). `_redirects.caddy`'deki yönlendirmeleri ve dil klasörüne göre `404.html`'i uygular. `dist/` yoksa kurulum hatası (çıkış kodu 2) ve "önce `typeset build`" mesajı
- [ ] `typeset info [--format json]`: typeset, Typst, `tsc`, `rolldown` sürümleri; hedef üçlü; önbellek konumu
- [ ] İkisi için CLI testi (`crates/typeset-cli/tests/`)

### 12.6 Geriye uyumluluk (bir minor sürüm; 0.6'da kaldırılır)

- [ ] `tfw` ikilisi: `typeset`'i aynı argümanlarla çalıştıran küçük bir yönlendirici ya da `argv[0]`'a bakan tek ikili (hangisi daha basitse); stderr'e bir kez uyarı
- [ ] Gizli alias'lar, her biri bir kez uyarıyla: `new <klasör>` → `create` (ilk argüman `page` ya da `collection` değilse), `new-page` → `new page`, `render` → `util render`, `highlight-css` → `util highlight-css`
- [ ] `@tfw/web` içe aktarımı çalışır + uyarı; asıl ad `@typeset/web`. `@tfw` ve `@typeset` ad alanları ayrılmış
- [ ] Ortam değişkenleri: `TYPESET_ENV`, `TYPESET_BASE_URL` öncelikli; `TFW_ENV`, `TFW_BASE_URL` okunur + uyarı. `import.meta.env`'deki `TFW_ENV` (Faz 9.4) aynı kurala uyar
- [ ] Önbellek: `.tfw/` varsa ve `.typeset/` yoksa ilk çalıştırmada yeniden adlandırılır; `typeset clean` ikisini de siler
- [ ] Gömülü şablon parçası `tfw/head.html` → `typeset/head.html`; eski yol bir sürüm boyunca çalışır
- [ ] Her alias için test (uyarı metni + aynı çıktı)

### 12.7 Linux-only'nin tamamlanması

- [ ] `crates/typeset-cli/src/dev.rs` `open_browser`: yalnızca `xdg-open`; macOS (`open`) ve Windows (`cmd /C start`) dalları silinir
- [ ] Kalan `cfg(windows)` / `cfg(target_os = "macos")` dalları gözden geçirilir; zararsız olanlara (ör. yol ayırıcı dönüşümü) dokunulmaz

### 12.8 Altyapı yeni adla

- [ ] `Dockerfile`, `docker/`, `.dockerignore`
- [ ] `dist-workspace.toml`: `install-path = "~/.typeset/bin"`; ardından CLAUDE.md "Releases" bölümündeki `dist generate` + `sed` düzeltmesi
- [ ] `.github/workflows/{ci,docker,release,stability}.yml`: imaj adı `ghcr.io/efe-clk/typeset`, ikili adı, yollar
- [ ] `deploy/Caddyfile`
- [ ] `examples/showcase` ve `tests/sites/*`: `@tfw/web` → `@typeset/web`, `tfw/head.html` → `typeset/head.html`
- [ ] `README.md`, `docs/*.md`, `CLAUDE.md`: proje adı, komutlar, crate düzeni
- [ ] `docs/ARCHITECTURE.md`: ad değişikliği notu (KR güncellemeleri Faz 13 ve 17.6'da)

### 12.9 Sürüm hazırlığı (yayınlama yok)

- [ ] `Cargo.toml` `version = "0.5.0"`
- [ ] `CHANGELOG.md` `## 0.5.0 - <tarih>`: kırıcı değişiklik; tek sayfalık geçiş rehberi (ikili, imaj, `@typeset/web`, ortam değişkenleri, komut adları, `.typeset/`)
- [ ] `v0.5.0` etiketi atılmaz; sahibine sorulur

## Ek denetim

`typeset build --root examples/showcase --strict` hatasız ve uyarısız; `tests/sites/blog` tekrarlanabilirlik testi (üç derleme bayt bayt aynı) geçer.

## Çıkış kriteri

Her yerde Typeset adı ve yeni CLI; eski adlar alias olarak çalışıp uyarı veriyor; showcase `--strict` temiz; belgeler tutarlı.

## Kapsam dışı

Yeni özellik yok. Kancalar (Faz 13), tema kurulumu (Faz 14), island (Faz 15) burada yapılmaz.

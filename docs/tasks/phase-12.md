# Faz 12 — Ad ve CLI: tfw → Typeset (12.3–12.9)

Ortak kurallar: [README.md](README.md). İş `main` dalında.

## Bağlam

- Karar (sahibi, 09.12.2026): proje adı **Typeset**. Depo `efe-clk/typeset`, ikili `typeset`, Typst paketi `@typeset/web`, imaj `ghcr.io/efe-clk/typeset`.
- 12.2 (ad çakışma denetimi) tamam: [`docs/decisions/12-name-check.md`](../decisions/12-name-check.md). crates.io'da `typeset` adı başka bir projede; workspace `publish = false` olduğu için engel değil, crate adları `typeset-*` önekli olur.
- 12.7'nin büyük kısmı zaten yapılmış (`ci.yml` ve `dist-workspace.toml` yalnızca Linux).

## Adımlar

### 12.3 Crate yeniden adlandırma (davranış değişmez)

- [x] `crates/tfw-{html,typst,site,assets,server,cli}` → `crates/typeset-*` (`git mv` ile, geçmiş korunsun)
- [x] Kök `Cargo.toml`: `[workspace.dependencies]` iç crate adları ve yolları; `repository = "https://github.com/efe-clk/typeset"`
- [x] Bütün `use tfw_*` / `tfw_*::` → `typeset_*`; `TfwWorld` → `TypesetWorld`; `TEST_TFW_CRASH` → `TEST_TYPESET_CRASH`
- [x] `tests/architecture.rs`: "yalnızca `typeset-typst` `typst-*`'a bağımlı olabilir" kuralı yeni adla
- [x] `insta` anlık görüntüleri: yalnızca ad kaynaklı farklar kabul edilir; içerik farkı çıkarsa dur ve incele
- [x] `licenses/THIRD-PARTY.md` yeniden üretilir (`licenses/about.toml`'daki komut)
- [x] Bu adımda ikili adı `tfw` kalabilir; ikili ve komutlar 12.4'te

### 12.4 CLI gruplu yapı (`crates/typeset-cli/src/main.rs`)

Komut yapısı burada; ikili ve clap adı `typeset`'e 12.6'da, `tfw` yönlendiricisiyle birlikte geçer (11.12.2026: araya Docker ve yayın akışı bozuk bir ara durum girmesin diye).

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

- [x] Çıkış kodları ve `--format json` aynen korunur. Kodda ve `docs/commands.md`'de 0/1/2 (denetlendi, 11.12.2026)
- [x] `add theme` ve `upgrade theme` Faz 14'te gelir; şimdi boş iskelet eklenmez

### 12.5 Yeni komutlar

- [x] `typeset preview [--root] [--out dist] [--port]`: `dist/`'i yerelde sunar (`typeset-server`'daki axum altyapısıyla). `_redirects.caddy`'deki yönlendirmeleri ve dil klasörüne göre `404.html`'i uygular. `dist/` yoksa kurulum hatası (çıkış kodu 2) ve "önce `typeset build`" mesajı
- [x] `typeset info [--format json]`: typeset, Typst, `tsc`, `rolldown` sürümleri; hedef üçlü; önbellek konumu
- [x] İkisi için CLI testi (`crates/typeset-cli/tests/`)

### 12.6 Geriye uyumluluk (bir minor sürüm; 0.6'da kaldırılır)

- [x] İkili adı `typeset` (`[[bin]]`, clap `#[command(name = "typeset")]`, testlerde `CARGO_BIN_EXE_typeset`; `Dockerfile`, `docker.yml` ve `docker/tfw.Dockerfile`'daki ikili yolu)
- [x] `tfw` ikilisi: `typeset`'i aynı argümanlarla çalıştıran küçük bir yönlendirici ya da `argv[0]`'a bakan tek ikili (hangisi daha basitse); stderr'e bir kez uyarı. Yapılan: `src/bin/tfw.rs`, yanındaki `typeset`'i `exec` eder
- [x] Gizli alias'lar, her biri bir kez uyarıyla: `new <klasör>` → `create` (ilk argüman `page` ya da `collection` değilse), `new-page` → `new page`, `render` → `util render`, `highlight-css` → `util highlight-css`
- [x] `@tfw/web` içe aktarımı çalışır + uyarı; asıl ad `@typeset/web`. `@tfw` ve `@typeset` ad alanları ayrılmış. Yapılan: uyarı içe aktarma satırını gösterir; kod, testler ve örnek site `@typeset/web`'e geçti
- [x] Ortam değişkenleri: `TYPESET_ENV`, `TYPESET_BASE_URL` öncelikli; `TFW_ENV`, `TFW_BASE_URL` okunur + uyarı. `import.meta.env`'deki `TFW_ENV` (Faz 9.4) aynı kurala uyar. Yapılan: genel `TYPESET_<ANAHTAR>` öneki (eski `TFW_<ANAHTAR>` da okunur); `TFW_*` görülürse bir kez uyarı; betiklerde `TYPESET_ENV` ve `@deprecated` işaretli `TFW_ENV`
- [x] Önbellek: `.tfw/` varsa ve `.typeset/` yoksa ilk çalıştırmada yeniden adlandırılır; `typeset clean` ikisini de siler. Ayrıca `tsconfig.json` eski yolu, `.gitignore` yalnızca `.tfw`'yi anıyorsa uyarı
- [x] Gömülü şablon parçası `tfw/head.html` → `typeset/head.html`; eski yol bir sürüm boyunca çalışır. `tfw/search.html` de aynı
- [x] Her alias için test (uyarı metni + aynı çıktı). `tests/legacy.rs`, `tests/clean.rs`, `typeset-typst/tests/compile.rs`, `typeset-site/tests/config.rs`; eski adları `typeset-site/tests/translations.rs` de kullanır

### 12.7 Linux-only'nin tamamlanması

- [x] `crates/typeset-cli/src/dev.rs` `open_browser`: yalnızca `xdg-open`; macOS (`open`) ve Windows (`cmd /C start`) dalları silinir
- [x] Kalan `cfg(windows)` / `cfg(target_os = "macos")` dalları gözden geçirilir; zararsız olanlara (ör. yol ayırıcı dönüşümü) dokunulmaz

### 12.8 Altyapı yeni adla

- [x] `Dockerfile`, `docker/`, `.dockerignore`
- [x] `dist-workspace.toml`: `install-path = "~/.typeset/bin"`; ardından CLAUDE.md "Releases" bölümündeki `dist generate` + `sed` düzeltmesi
- [x] `.github/workflows/{ci,docker,release,stability}.yml`: imaj adı `ghcr.io/efe-clk/typeset`, ikili adı, yollar. Ayrıca kullanıcı önbelleği `~/.cache/typeset/`, imajda `/usr/share/typeset/` ve `/usr/local/share/typeset/`; `release.yml` yeniden üretildi, değişmedi
- [x] `deploy/Caddyfile`
- [x] `examples/showcase` ve `tests/sites/*`: `@tfw/web` → `@typeset/web`, `tfw/head.html` → `typeset/head.html`
- [x] `README.md`, `docs/*.md`, `CLAUDE.md`: proje adı, komutlar, crate düzeni
- [x] `docs/ARCHITECTURE.md`: ad değişikliği notu (KR güncellemeleri Faz 13 ve 17.6'da)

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

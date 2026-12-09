# Faz 12.2: Typeset ad çakışma denetimi

Tarih: 09.12.2026. Dal: `main2`.

## Sonuçlar

| Alan | Durum | Etkisi | Karar |
|---|---|---|---|
| crates.io `typeset` | **Dolu.** soren-n'in "A DSL for defining source code pretty printers" crate'i (GPL-3.0, 5.0.0, Eylül 2026). İkili (`bin_names`) yok. | Workspace `publish = false`; crate'ler crates.io'ya yayımlanmıyor. Kurulum cargo-dist ikilisi ve Docker imajıyla, `cargo install` ile değil. | Engel değil. Crate adları `typeset-*` öneki taşır (`typeset-cli`, `typeset-site` …); `typeset` adının kendisi kullanılmaz. |
| crates.io ikili adı `typeset` | Çakışma yok (dolu crate ikili sağlamıyor). | Kullanıcının `PATH`'inde başka bir `typeset` olması beklenmiyor. | `typeset` ikili adı korunur. |
| Typst Universe `typeset` | Bu adda paket görülmedi; "typeset" sözcüğü yalnızca açıklamalarda geçiyor. | `@typeset/web` yerel (gömülü) ad alanı; Universe'in `@preview` ad alanıyla karışmaz. | `@typeset/web` korunur. `@typeset` ad alanı Typeset için ayrılmış sayılır (eski `@tfw` gibi). |
| `typeset.dev` | **Dolu, satışta** (GoDaddy satış sayfasına yönleniyor). | Belge sitesi için alan adı. | Sahibinin kararı: satın almak ya da başka alan adı (Faz 18'e kadar gerekmez). |
| GitHub org `typeset` | Bu oturumda doğrulanamadı. | Depo `efe-clk/typeset` altında; org gerekmez. | Engel değil. |
| Typst marka kuralları | Typst "Typst" adının kullanımı için marka kılavuzu yayımlıyor. | Ad "Typst" sözcüğünü içermiyor. | Sorun yok; README'de "Typst ile çalışır" ifadesi kılavuza göre yazılır. |

## 12.7 durumu

`.github/workflows/ci.yml` yalnızca `ubuntu-24.04` üzerinde çalışıyor; `dist-workspace.toml` hedefleri yalnızca `x86_64-unknown-linux-gnu` ve `aarch64-unknown-linux-gnu`. 12.7'nin büyük kısmı zaten yapılmış. Kalan tek iş: `crates/tfw-cli/src/dev.rs` içindeki `open_browser`'ın macOS (`open`) ve Windows (`cmd /C start`) dalları; Linux'ta yalnızca `xdg-open` kalır. Bu, 12.3'teki yeniden adlandırmayla aynı commit'te yapılır.

## Sonuç

12.2 tamam: Typeset adı, ikili adı `typeset`, `@typeset/web` ve `ghcr.io/efe-clk/typeset` ile ilerlemeye engel yok. Tek açık konu alan adı (Faz 18'e kadar beklemeye alınabilir).

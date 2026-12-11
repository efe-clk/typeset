# Görev tanımları (Faz 12–17, 19)

Bu klasör, `PLAN.md`'deki Faz 12–17 ve 19'un Claude Code için adım adım görev tanımlarını içerir. Depoda Issues kapalı olduğu için görevler dosya olarak tutulur.

| Sıra | Dosya | Konu | Önkoşul |
|---|---|---|---|
| 1 | [phase-12.md](phase-12.md) | Ad ve CLI: tfw → Typeset (12.3–12.9) | 12.1, 12.2 tamam |
| 2 | [phase-13.md](phase-13.md) | Genişletme noktaları: kararlı yüzey + kancalar | Faz 12 |
| 3 | [phase-14.md](phase-14.md) | Tema ekosistemi | Faz 13 |
| 4 | [phase-15.md](phase-15.md) | Bileşen modeli: island'lar | Faz 13 (Faz 14'ten sonra yapılır) |
| 5 | [phase-16.md](phase-16.md) | İçerik katmanı: veri, şemalar, veriden sayfa, sorgular | Faz 14 (ortak şema motoru) |
| 6 | [phase-17.md](phase-17.md) | Kararlılık ve 1.0 | Faz 16 |
| 7 | [phase-19.md](phase-19.md) | Yönetim paneli (`typeset admin`) | Faz 16 (1.0'dan sonra, 1.x) |

Faz 18 (İngilizce belgeler, belge sitesi) isteğe bağlıdır; ihtiyaç doğunca görev tanımı yazılır.

## Ortak kurallar

- Bütün iş `main` dalında yapılır (11.12.2026'dan beri; ayrı `main2` dalı bırakıldı).
- `CLAUDE.md` geçerlidir: yeni faza başlamadan önce sahibine sorulur; kod ve commit mesajları İngilizce, belgeler Türkçe, dosya ve klasör adları İngilizce.
- Her alt adımdan sonra kalite kapıları temiz geçer, küçük bir commit atılır ve `PLAN.md`'deki ilgili kutu işaretlenir:

```sh
cargo build -j 4
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

- Etiket push'u (sürüm yayını) sahibine sorulmadan yapılmaz.
- Görev tanımı kodla çelişirse kod esas alınır: dur, çelişkiyi sahibine bir cümleyle bildir, sonra devam et. Bu tanımlar kod derlenmeden, okunarak yazıldı.

## Claude Code'a nasıl verilir

```text
docs/tasks/phase-12.md dosyasını oku ve 12.3'ten başlayarak adımları sırayla uygula. Her alt adımdan sonra kalite kapılarını çalıştır, commit at, PLAN.md kutusunu işaretle ve bana tek satırla ne bittiğini söyle.
```

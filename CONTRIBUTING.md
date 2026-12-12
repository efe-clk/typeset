# Katkı rehberi

Typeset'e katkı vermeden önce mimari sınırları ve geliştirme kurallarını gözden geçirin: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [PLAN.md](PLAN.md) ve [docs/compatibility.md](docs/compatibility.md).

## Geliştirme kurulumu

1. Rust'ı [rustup](https://rustup.rs) ile kurun. Depodaki `rust-toolchain.toml` gereken sürümü kendisi seçer.
2. Depoyu klonlayın ve derleyin:

   ```sh
   git clone https://github.com/efe-clk/typeset
   cd typeset
   cargo build -j 4
   ```

   Typst'i ilk kez derlemek yüksek bellek kullanır; bellek yetersiz kalırsa `-j 2` kullanın. Derleme çıktılarını `/tmp` altına yönlendirmeyin (`target/` altında kalsın).
3. İsteğe bağlı araçlar:
   - TypeScript/kanca testleri için Node.js, Bun veya Deno (TypeScript derleyicisi `tsc` ilk testte otomatik indirilir).
   - Tarayıcı uçtan uca testleri için Chromium veya Chrome.
   - Bağımlılık denetimi için `cargo-deny` ve `cargo-about`.

## Kalite kapıları

Her değişiklik gönderilmeden önce şu dört komut hatasız ve uyarısız geçmelidir:

```sh
cargo build -j 4
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Ek kurallar:

- Her yeni HTML öğe eşlemesinin `insta` anlık görüntü testi olmalıdır.
- Bağımlılık değiştiyse `licenses/THIRD-PARTY.md` dosyası `licenses/about.toml` içindeki komutla yenilenmelidir (`cargo deny check` de temiz geçmelidir).
- Açık yüzeyi etkileyen değişikliklerde [docs/reference/surface.md](docs/reference/surface.md) ve anlık görüntü testleri (`crates/typeset-site/tests/surface.rs`, `crates/typeset-cli/tests/surface.rs`) birlikte güncellenmelidir.

## Mimari sınırlar

- `typst` facade crate'i kullanılmaz; yalnızca `typeset-typst` crate'i sabit sürümlü `typst-*` crate'lerine bağımlıdır (`tests/architecture.rs` bunu denetler).
- İşlem içi eklenti (in-process plugin) yoktur; genişletilebilirlik yalnızca açık yüzey ve `[hooks]` dış komutlarıyla sağlanır.
- Yalnızca Linux (`x86_64`, `aarch64`) desteklenir.

## Dil ve commit kuralları

| Ne | Dil |
|---|---|
| Kod, kod yorumları, commit mesajları | İngilizce |
| Kullanıcı belgeleri (`README.md`, `docs/`, `PLAN.md`, `CHANGELOG.md`) | Türkçe (İngilizce belgeler `docs/en/` altında) |
| Dosya ve klasör adları | Her zaman İngilizce |

Commit'ler küçük ve tek bir değişikliğe odaklı olmalıdır (`feat:`, `fix:`, `test:`, `docs:`, `chore:` önekleriyle).

## Lisans

Bu depoya gönderilen tüm katkılar, projenin kendi çift lisansı olan **MIT OR Apache-2.0** kapsamında kabul edilir ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).

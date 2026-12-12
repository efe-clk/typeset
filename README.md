# Typeset

Typst (`.typ`) ile yazılmış sayfalardan hızlı, erişilebilir ve arama motorlarına hazır statik web siteleri üreten, tek dosyalık bir komut satırı aracı.

```sh
typeset create sitem --lang tr  # yeni site
cd sitem
typeset dev --open              # yazarken tarayıcıda canlı önizleme
typeset build                   # yayına hazır site: dist/
```

## Ne yapar?

- **Typst'ten anlamlı HTML:** başlıklar, listeler, tablolar, şekiller, dipnotlar, alıntılar, kaynakça ve içindekiler HTML'in kendi öğelerine çevrilir. Matematik MathML olarak yazılır (Typst'in matematik fontuyla); çizimler sayfaya SVG olarak gömülür.
- **Site düzeni klasörlerden gelir:** `content/yazilar/ilk.typ` → `/yazilar/ilk/`. Koleksiyonlar (blog, haberler) sıralanır ve sayfalanır; etiketler, kategoriler ve kendi taksonomileriniz kendi sayfalarını alır.
- **Yayına hazır çıktı:**
  - Atom, RSS ve JSON beslemeleri; `sitemap.xml`, `robots.txt`.
  - Open Graph, Twitter kartları ve JSON-LD.
  - 404 sayfası; eski adreslerden yönlendirme.
  - Görsellerin küçük sürümleri ve AVIF'i; küçültülmüş HTML ve CSS; içerik özetli dosya adları.
  - Her sayfanın PDF sürümü, Typst'in kendi dizgisiyle; paylaşım görselleri bir Typst şablonundan; site içi arama.
- **Yazarken rahatlık:**
  - `typeset dev`: kaydettiğiniz anda tarayıcı yenilenir (yalnızca CSS değiştiyse sayfa yenilenmeden stil değişir), hatalar sayfanın üstünde gösterilir.
  - Kırık bağlantılar ve erişilebilirlik sorunları (eksik `alt`, atlanan başlık düzeyi) her derlemede raporlanır.
- **Temalar:** iki hazır tema (blog ve belge sitesi), ayarlarıyla; git'ten kurulan ve güncellenen, kendi yazdığınız ya da genişlettiğiniz temalar.
- **Typst'in tamamı:** Typst Universe paketleri (`#import "@preview/..."`), kendi Typst yardımcılarınız, `@typeset/web` ile site verisine erişim (sayfa listeleri, terimler, sayfalar arası bağlantılar).
- **Yayın:** Hazır `Dockerfile` ve Caddy ayarı ile Coolify gibi Docker tabanlı ortamlara tek adımda yayın.

Her özelliği bir arada gösteren örnek site [`examples/showcase/`](examples/showcase/), Typeset'in kendi `docs` temasıyla üretilmiş iki dilli belge sitesi ise [`examples/docs/`](examples/docs/) klasöründedir.

## Kurulum

Linux (x86_64, ARM64):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/efe-clk/typeset/releases/latest/download/typeset-cli-installer.sh | sh
```

`typeset` `~/.typeset/bin` klasörüne kurulur ve yola eklenir; yeni bir terminalde `typeset --version` ile denetleyin. Programlar tek tek de indirilebilir: [Sürümler](https://github.com/efe-clk/typeset/releases). Docker için hazır imaj `ghcr.io/efe-clk/typeset` ([Yayına almak](docs/deploy.md)). Kaynaktan kurmak: [Başlarken](docs/getting-started.md#kaynaktan-kurmak).

## Kullanım kılavuzu

Türkçe kılavuz [`docs/`](docs/README.md) klasöründedir ([English documentation](docs/en/README.md)):

| Konu | Belge |
|---|---|
| Kurulum, ilk site, günlük çalışma | [Başlarken](docs/getting-started.md) |
| Sayfalar, frontmatter, koleksiyonlar, etiketler, görseller, diller | [İçerik yazmak](docs/content.md) |
| `site.toml`'un bütün ayarları, profiller | [Yapılandırma](docs/configuration.md) |
| Temaları kurmak, ayarlamak, güncellemek, yazmak ve yayımlamak | [Temalar](docs/themes.md) |
| Şablonlar, CSS ve varlıklar | [Şablonlar ve temalar](docs/templates.md) |
| TypeScript betikleri, npm paketleri | [TypeScript betikleri](docs/scripts.md) |
| Etkileşimli parçalar: Preact, React, Solid, Vue, Svelte, Web Components | [Etkileşimli parçalar](docs/islands.md) |
| Derleme kancaları ve genişletme | [Typeset'i genişletmek](docs/extending.md) |
| Açık yüzey ve uyumluluk politikası | [Açık yüzey](docs/reference/surface.md), [Uyumluluk](docs/compatibility.md) |
| Docker, Caddy, Coolify, çevrimdışı derleme | [Yayına almak](docs/deploy.md) |
| Bütün komutlar ve seçenekleri | [Komutlar](docs/commands.md) |

## Proje

- Yol haritası ve ilerleme: [PLAN.md](PLAN.md)
- Mimari ve kararlar: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Uyumluluk politikası: [docs/compatibility.md](docs/compatibility.md)
- Katkı ve güvenlik: [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md)
- Değişiklikler: [CHANGELOG.md](CHANGELOG.md)

## Lisans

`typeset`, [MIT](LICENSE-MIT) veya [Apache-2.0](LICENSE-APACHE) lisanslarından birini seçerek kullanılabilir. `default` teması ve `@typeset/web` paketi de bu lisanslarla gelir; `typeset` ile üretilen siteler ise tamamen sahiplerinindir. Kullanılan üçüncü taraf yazılımların lisansları [`licenses/`](licenses/) klasöründedir.

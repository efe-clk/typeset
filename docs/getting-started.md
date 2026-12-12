# Başlarken

## Kurulum

Hazır programlar Linux (x86_64, ARM64) içindir. Kurmak için terminalde:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/efe-clk/typeset/releases/latest/download/typeset-cli-installer.sh | sh
```

Betik makinenize uygun programı indirir, `~/.typeset/bin` klasörüne koyar ve bu klasörü yola ekler. Yeni bir terminal açıp `typeset --version` ile denetleyin.

- **Güncellemek:** aynı komutu yeniden çalıştırın; en son sürüm kurulur.
- **Elle kurmak:** [Sürümler](https://github.com/efe-clk/typeset/releases) sayfasındaki arşivden `typeset` programını çıkarıp yoldaki bir klasöre koyun. Her arşivin yanında doğrulama için `.sha256` dosyası vardır.
- **Lisanslar:** Arşivlerdeki `THIRD-PARTY.md`, `FONTS.md` ve `ADMIN.txt`, `typeset`'in içindeki kütüphanelerin, fontların ve yönetim panelinin npm paketlerinin lisanslarıdır.
- **Neyin değiştiği:** [CHANGELOG.md](../CHANGELOG.md).

### Kaynaktan kurmak

Henüz yayınlanmamış değişiklikleri denemek için:

1. Rust'ı kurun: <https://rustup.rs>. Depodaki `rust-toolchain.toml` doğru sürümü kendisi indirir.
2. Depoyu indirip `typeset`'i kurun:

   ```sh
   git clone https://github.com/efe-clk/typeset
   cd typeset
   cargo install --path crates/typeset-cli --locked
   ```

İlk kurulum Typst'i de derlediği için birkaç dakika sürer ve çok bellek kullanır. Derleme bellek yetmediği için kesilirse `-j 2` ekleyerek yeniden deneyin. Güncellemek için depoda `git pull`, sonra aynı `cargo install` komutu.

## İlk site

```sh
typeset create sitem --lang tr
```

`sitem/` klasörü oluşur:

```text
sitem/
├── site.toml                  sitenin ayarları: ad, adres, dil, menü
├── content/                   sayfalar; klasör yapısı = adres yapısı
│   ├── index.typ              ana sayfa → /
│   ├── hakkinda.typ           → /hakkinda/
│   └── yazilar/               bir koleksiyon (blog)
│       ├── _collection.toml   koleksiyon ayarları; liste sayfası kendiliğinden üretilir
│       └── ilk-yazi.typ       → /yazilar/ilk-yazi/
└── .gitignore                 dist/ ve .typeset/ git'e girmez
```

`--lang tr` örnek metinleri Türkçe yazar; verilmezse İngilizce olur.

Sonradan ekleyebileceğiniz klasörler:

| Klasör | Ne için |
|---|---|
| `templates/` | Kendi sayfa şablonlarınız ([Şablonlar ve temalar](templates.md)) |
| `themes/<ad>/` | Bir tema (şablonlar ve CSS) |
| `assets/` | CSS ve tasarım görselleri; işlenir, adları içerik özetli olur |
| `data/` | Sayfaların, şablonların ve betiklerin okuduğu veri dosyaları: TOML, JSON, YAML, CSV ([İçerik yazmak](content.md#veri-dosyaları-data-file)) |
| `i18n/` | Şablonlardaki arayüz sözcükleri, her dil için bir dosya: `i18n/tr.toml` ([Şablonlar ve temalar](templates.md#arayüz-sözcükleri-i18n)) |
| `static/` | Olduğu gibi kopyalanan dosyalar (`favicon.ico`, `humans.txt`, indirilebilir dosyalar) |
| `fonts/` | Typst'in kullanacağı ek fontlar (matematik ve çizimler için) |
| `vendor/packages/` | Siteyle birlikte saklanan Typst paketleri ([Yayına almak](deploy.md)) |

## Yazarken: `typeset dev`

```sh
cd sitem
typeset dev --open
```

- Site <http://127.0.0.1:1111> adresinde açılır (`--port` ile değişir).
- Bir dosyayı kaydettiğiniz anda site yeniden derlenir ve tarayıcı kendiliğinden yenilenir.
- Hata varsa sayfanın üstünde dosya, satır ve açıklamayla bir panel çıkar; düzeltince kaybolur. Hata sürerken son çalışan sürüm gösterilmeye devam eder.
- Taslaklar ve ileri tarihli yazılar burada görünür (`site.toml`'daki `[env.development]` ayarı), yayında görünmez.
- Durdurmak için terminalde `Ctrl+C`.

## Yeni sayfa

```sh
typeset new page yazilar/ikinci-yazi
```

`content/yazilar/ikinci-yazi.typ` oluşur: başlığı dosya adından (`ikinci yazi`; düzeltmeniz gerekebilir), tarihi bugün, `draft: true`. Hazır olunca `draft: true` satırını silin. Sayfanın yapısı [İçerik yazmak](content.md)'ta anlatılıyor.

Yeni bir koleksiyon (ör. `notlar/`) için: `typeset new collection notlar`.

## Yayına hazır site: `typeset build`

```sh
typeset build
```

- Site `dist/` klasörüne üretilir. Bu klasör herhangi bir statik dosya sunucusuyla yayınlanabilir.
- Taslaklar ve ileri tarihli yazılar dışarıda kalır.
- Özet terminalde görünür: `built 3 pages: 0 errors, 0 warnings; wrote 9 files to dist in 0.1 s`.
- Hata varsa `dist/` değişmez; eski sürüm olduğu gibi kalır.
- `typeset preview` derlenen siteyi yayındaki gibi (yönlendirmeler ve 404 sayfalarıyla) bilgisayarınızda gösterir.

Yayından önce `site.toml`'daki `base_url`'i sitenin gerçek adresiyle değiştirin. Bağlantılar, beslemeler ve site haritası bu adresle yazılır.

Yayına alma (Docker, Coolify) için: [Yayına almak](deploy.md).

## Sorun çıkınca

- `typeset check`: siteyi yazmadan derler. Hataları, kırık bağlantıları ve erişilebilirlik uyarılarını gösterir. `--external` başka sitelere verilen bağlantıları da dener.
- `typeset doctor`: sayfaları derlemeden kurulumu denetler (`site.toml`, klasörler, fontlar, paketler, önbellek) ve ne gördüğünü anlatır.
- `typeset util render content/yazilar/ilk-yazi.typ`: tek bir dosyanın HTML'ini terminale yazar; bir öğenin neye çevrildiğini görmek için.
- `typeset clean`: `dist/` ve `.typeset/` (önbellek) klasörlerini siler. Garip bir durumda temiz başlangıç için.

Hata mesajları İngilizcedir; dosyayı, satırı ve sorunlu yeri gösterir:

```text
error: frontmatter field `date` must be a datetime, like `datetime(year: 2026, month: 12, day: 1)`, not str
 --> content/yazilar/ilk-yazi.typ:1:2
  |
1 | #metadata((
  |  ^^^^^^^^^^
built 5 pages: 1 errors, 0 warnings; ... nothing was written
```

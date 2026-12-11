# Komutlar

Her komut sitenin klasöründe (`site.toml`'un olduğu yerde) çalıştırılır; başka bir klasör için `--root yol`. Her komutun kendi yardımı vardır: `typeset build --help`.

Komutlar gruplara ayrılır:

| Grup | Komutlar |
|---|---|
| Sitenin yaşamı | `create`, `dev`, `build`, `check`, `preview` |
| İçerik | `new page`, `new collection` |
| Paketler | `add`, `remove`, `install`, `vendor` |
| Bakım | `info`, `doctor`, `clean` |
| Araçlar | `util render`, `util highlight-css` |

## `typeset create <klasör>`

Yeni bir site oluşturur: `site.toml`, ana sayfa, hakkında sayfası, bir yazı koleksiyonu ve ilk yazısı. Klasör olmamalı ya da boş olmalıdır.

| Seçenek | Ne yapar |
|---|---|
| `--lang tr` | Sitenin dili; `tr` için örnek metinler Türkçe, diğerlerinde İngilizce (varsayılan `en`) |

## `typeset new page <yol>`

`content/<yol>.typ` sayfasını oluşturur: başlık dosya adından, tarih bugün, `draft: true`. Var olan dosyanın üzerine yazmaz.

## `typeset new collection <yol>`

Yeni bir koleksiyon oluşturur: `content/<yol>/_collection.toml` ve koleksiyonu listeleyen `index.typ`. Var olan dosyanın üzerine yazmaz.

## `typeset dev`

Siteyi bilgisayarınızda sunar. Her kayıtta yeniden derler, tarayıcıyı yeniler ve hataları sayfanın üstünde gösterir. Yalnızca CSS dosyası değiştiyse sayfa yenilenmez: yeni stil yerine konur, sayfa kaldığı yerde durur. Diske bir şey yazmaz. Varsayılan profili `development`'tır.

| Seçenek | Ne yapar |
|---|---|
| `--port 1111` | Port (varsayılan 1111; `0` boş bir port seçer) |
| `--host 127.0.0.1` | Dinlenen adres. `0.0.0.0` aynı ağdaki telefondan bakmak için; ağınızdaki herkes görebilir |
| `--open` | Tarayıcıda açar |

Derleme seçeneklerinin çoğu (`--drafts`, `--future`, `--env`, `--offline`, `-j`) burada da geçerlidir.

## `typeset build`

Siteyi `dist/` klasörüne derler. Hata varsa hiçbir şey yazmaz ve çıkış kodu `1` olur.

| Seçenek | Ne yapar |
|---|---|
| `--env <ad>` | Profil (`[env.<ad>]`); varsayılan `TYPESET_ENV`, o da yoksa `production` |
| `--drafts`, `--future` | Taslakları, ileri tarihli sayfaları da yayınlar |
| `--base-url <adres>` | `site.toml`'daki `base_url` yerine (ör. bir önizleme adresi) |
| `--out <klasör>` | Çıktı klasörü (varsayılan `dist`) |
| `--offline` | Hiç paket indirmez |
| `--no-cache` | Önbelleği kullanmadan bütün sayfaları derler |
| `--no-hooks` | `[hooks]`'taki derleme kancalarını çalıştırmaz |
| `-j <sayı>` | Aynı anda kaç sayfa derleneceği (varsayılan işlemci sayısı). Bellek azsa düşürün |
| `--strict` | Uyarılar da derlemeyi başarısız sayar |
| `--timings` | Hangi aşamanın ve hangi sayfaların ne kadar sürdüğünü gösterir |
| `--format json` | Sonucu tek satır JSON olarak yazar (otomasyon için) |
| `--system-fonts` | Bilgisayardaki fontları da kullanır (çıktı makineye bağımlı olur) |

## `typeset check`

`build` gibi derler ama hiçbir şey yazmaz: hatalar, kırık bağlantılar, erişilebilirlik uyarıları, TypeScript betiklerinin tür hataları (sitenin `tsconfig.json`'uyla; [`[scripts] typecheck`](configuration.md#scripts)). `build`'in seçeneklerini alır (`--out` hariç).

| Seçenek | Ne yapar |
|---|---|
| `--external` | Başka sitelere verilen bağlantıları da dener (ağ gerekir; çalışanlar bir gün hatırlanır) |

Kırık dış bağlantılar uyarıdır; `--strict` ile derlemeyi başarısız sayar (çıkış kodu `1`).

## `typeset preview`

Derlenmiş siteyi (`dist/`) bilgisayarınızda, sunucudaki Caddy'nin sunduğu gibi sunar: yayından önce son bir bakış için. `typeset dev`'den farkı: sayfaları derlemez, değişiklikleri izlemez, sayfalara betik eklemez; `dist/`'te ne varsa onu gösterir.

- Eski adreslerin (`aliases`) yönlendirmeleri `_redirects.caddy`'deki gibi gerçek 301 olur; dosyanın kendisi sunulmaz.
- Olmayan bir adres, dil klasörünün 404 sayfasını (`/en/…` → `en/404.html`), yoksa `404.html`'i gösterir.
- `/yazilar` gibi eğik çizgisiz klasör adresi `/yazilar/`'a yönlendirilir.
- `dist/` yoksa önce `typeset build` çalıştırmanızı söyler (çıkış kodu `2`).

| Seçenek | Ne yapar |
|---|---|
| `--port 1111` | Port (varsayılan 1111; `0` boş bir port seçer) |
| `--host 127.0.0.1` | Dinlenen adres |
| `--out <klasör>` | Sunulacak klasör (varsayılan `dist`) |
| `--open` | Tarayıcıda açar |

Mutlak adresler (paylaşım kartları, kanonik adres, beslemeler) `base_url`'deki gerçek adresi gösterir; sayfalar arası bağlantılar yerelde çalışır.

## `typeset info`

`typeset`, Typst, TypeScript ve rolldown sürümlerini, programın derlendiği hedefi ve önbellek klasörlerini gösterir. Hata bildirirken eklemek için. `--format json` aynı bilgiyi tek satır JSON olarak yazar.

## `typeset doctor`

Sayfaları derlemeden kurulumu denetler ve gördüğünü anlatır: `site.toml`, içerik klasörü, şablonlar, çıktı klasörünün yazılabilirliği, fontlar, paket klasörleri, önbellek. Bir şey ters gittiğinde ilk bakılacak yer.

## `typeset util render <dosya.typ>`

Tek bir Typst dosyasını derleyip sayfa gövdesinin HTML'ini terminale yazar. Bir öğenin HTML'de neye dönüştüğünü görmek için.

## `typeset vendor`

Sayfaların kullandığı Typst paketlerini `vendor/packages/`'a kopyalar; böylece site ağsız derlenebilir ([Yayına almak](deploy.md#ağsız-derleme-typeset-vendor)). `--offline` ile yalnızca bilgisayarda zaten olan paketleri kopyalar.

## `typeset install`

Sitenin betikleri için `package.json`'daki npm paketlerini kurar; Node.js gerekmez. Sürümleri npm'in kurallarıyla seçer, npm'in kendi kilit dosyasını (`package-lock.json`) yazar ve paketleri `node_modules/`'a koyar. Kilit dosyasında olan ve hâlâ uyan sürümler değişmez. Her paket npm deposundan indirilir, kilit dosyasındaki özetiyle denetlenir ve `~/.cache/typeset/npm/`'de saklanır; paketlerin kurulum betikleri (`postinstall` vb.) hiç çalıştırılmaz. `--offline` ile yalnızca önbellekte olanları kurar.

`typeset build` ve `typeset dev` kilit dosyasını hiç değiştirmez: `node_modules/` eksikse ya da eskiyse paketleri kilit dosyasından aynen kurar. `package.json` kilit dosyasından sonra değiştiyse `typeset install` çalıştırmanızı söyler.

Sitede `yarn.lock`, `pnpm-lock.yaml` ya da `bun.lock` varsa paketleri o araç yönetir; Typeset `node_modules/`'a dokunmaz, olanı kullanır. npm'in kendisi de aynı `package-lock.json`'la çalışır.

## `typeset add <paket>…`

Paketleri `package.json`'a ekler ve kurar: `typeset add canvas-confetti`, `typeset add preact@^11`, `typeset add -D @types/canvas-confetti`. Sürüm yazılmazsa en son sürüm `^` ile yazılır (`^1.9.4`). `-D` paketi `devDependencies`'e koyar (türler gibi yalnızca geliştirirken gerekenler).

## `typeset remove <paket>…`

Paketleri `package.json`'dan, kilit dosyasından ve `node_modules/`'dan çıkarır.

## `typeset clean`

`dist/` ve `.typeset/` (önbellek) klasörlerini siler. Yalnızca sitenin klasörünün içindekileri siler.

## `typeset util highlight-css`

Kod renklendirme CSS'ini yazar ([Şablonlar ve temalar](templates.md#kod-renkleri)).

| Seçenek | Ne yapar |
|---|---|
| `--list` | Kullanılabilir renk şemaları |
| `--light <şema>`, `--dark <şema>` | Açık ve koyu tema şemaları |
| `--light-only` | Yalnızca açık tema |

## Çıkış kodları

| Kod | Anlamı |
|---|---|
| `0` | Başarılı |
| `1` | Derleme hatası (ya da `--strict` ile uyarı) |
| `2` | Yapılandırma ya da kullanım hatası (ör. `site.toml` hatalı, bilinmeyen seçenek) |

## Ortam değişkenleri

| Değişken | Ne yapar |
|---|---|
| `TYPESET_ENV` | Varsayılan profil |
| `TYPESET_<AYAR>` | `site.toml` ayarı: `TYPESET_BASE_URL`, `TYPESET_BUILD__MINIFY=false` ([Yapılandırma](configuration.md#ortam-değişkenleri)) |
| `SOURCE_DATE_EPOCH` | Derleme zamanı yerine sabit an (Unix saniyesi) |
| `NO_COLOR` | Renksiz çıktı |

## Eski adlar (0.6'ya kadar)

Program 0.5'te `tfw` adından `typeset` adına geçti. Eski adlar 0.6'ya kadar aynı işi yapar, her biri yeni adı söyleyen bir uyarıyla:

| Eski | Yeni |
|---|---|
| `tfw …` | `typeset …` |
| `tfw new <klasör>` | `typeset create <klasör>` |
| `tfw new-page <yol>` | `typeset new page <yol>` |
| `tfw new-page --collection <yol>` | `typeset new collection <yol>` |
| `tfw render`, `tfw highlight-css` | `typeset util render`, `typeset util highlight-css` |
| `TFW_ENV`, `TFW_<AYAR>` | `TYPESET_ENV`, `TYPESET_<AYAR>` |
| `#import "@tfw/web:0.1.0"` | `#import "@typeset/web:0.1.0"` |
| `{% include "tfw/head.html" %}` | `{% include "typeset/head.html" %}` (uyarısız) |
| `.tfw/` önbellek klasörü | `.typeset/`: ilk komutta kendiliğinden taşınır |

Eski bir sitede ayrıca `tsconfig.json`'daki `.tfw/scripts/env.d.ts`'i `.typeset/scripts/env.d.ts` yapın ve `.gitignore`'a `/.typeset/` ekleyin; program bunlar için de uyarır.

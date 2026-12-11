# Komutlar

Her komut sitenin klasöründe (`site.toml`'un olduğu yerde) çalıştırılır; başka bir klasör için `--root yol`. Her komutun kendi yardımı vardır: `tfw build --help`.

Komutlar gruplara ayrılır:

| Grup | Komutlar |
|---|---|
| Sitenin yaşamı | `create`, `dev`, `build`, `check`, `preview` |
| İçerik | `new page`, `new collection` |
| Paketler | `add`, `remove`, `install`, `vendor` |
| Bakım | `info`, `doctor`, `clean` |
| Araçlar | `util render`, `util highlight-css` |

## `tfw create <klasör>`

Yeni bir site oluşturur: `site.toml`, ana sayfa, hakkında sayfası, bir yazı koleksiyonu ve ilk yazısı. Klasör olmamalı ya da boş olmalıdır.

| Seçenek | Ne yapar |
|---|---|
| `--lang tr` | Sitenin dili; `tr` için örnek metinler Türkçe, diğerlerinde İngilizce (varsayılan `en`) |

## `tfw new page <yol>`

`content/<yol>.typ` sayfasını oluşturur: başlık dosya adından, tarih bugün, `draft: true`. Var olan dosyanın üzerine yazmaz.

## `tfw new collection <yol>`

Yeni bir koleksiyon oluşturur: `content/<yol>/_collection.toml` ve koleksiyonu listeleyen `index.typ`. Var olan dosyanın üzerine yazmaz.

## `tfw dev`

Siteyi bilgisayarınızda sunar. Her kayıtta yeniden derler, tarayıcıyı yeniler ve hataları sayfanın üstünde gösterir. Yalnızca CSS dosyası değiştiyse sayfa yenilenmez: yeni stil yerine konur, sayfa kaldığı yerde durur. Diske bir şey yazmaz. Varsayılan profili `development`'tır.

| Seçenek | Ne yapar |
|---|---|
| `--port 1111` | Port (varsayılan 1111; `0` boş bir port seçer) |
| `--host 127.0.0.1` | Dinlenen adres. `0.0.0.0` aynı ağdaki telefondan bakmak için; ağınızdaki herkes görebilir |
| `--open` | Tarayıcıda açar |

Derleme seçeneklerinin çoğu (`--drafts`, `--future`, `--env`, `--offline`, `-j`) burada da geçerlidir.

## `tfw build`

Siteyi `dist/` klasörüne derler. Hata varsa hiçbir şey yazmaz ve çıkış kodu `1` olur.

| Seçenek | Ne yapar |
|---|---|
| `--env <ad>` | Profil (`[env.<ad>]`); varsayılan `TFW_ENV`, o da yoksa `production` |
| `--drafts`, `--future` | Taslakları, ileri tarihli sayfaları da yayınlar |
| `--base-url <adres>` | `site.toml`'daki `base_url` yerine (ör. bir önizleme adresi) |
| `--out <klasör>` | Çıktı klasörü (varsayılan `dist`) |
| `--offline` | Hiç paket indirmez |
| `--no-cache` | Önbelleği kullanmadan bütün sayfaları derler |
| `-j <sayı>` | Aynı anda kaç sayfa derleneceği (varsayılan işlemci sayısı). Bellek azsa düşürün |
| `--strict` | Uyarılar da derlemeyi başarısız sayar |
| `--timings` | Hangi aşamanın ve hangi sayfaların ne kadar sürdüğünü gösterir |
| `--format json` | Sonucu tek satır JSON olarak yazar (otomasyon için) |
| `--system-fonts` | Bilgisayardaki fontları da kullanır (çıktı makineye bağımlı olur) |

## `tfw check`

`build` gibi derler ama hiçbir şey yazmaz: hatalar, kırık bağlantılar, erişilebilirlik uyarıları, TypeScript betiklerinin tür hataları (sitenin `tsconfig.json`'uyla; [`[scripts] typecheck`](configuration.md#scripts)). `build`'in seçeneklerini alır (`--out` hariç).

| Seçenek | Ne yapar |
|---|---|
| `--external` | Başka sitelere verilen bağlantıları da dener (ağ gerekir; çalışanlar bir gün hatırlanır) |

Kırık dış bağlantılar uyarıdır; `--strict` ile derlemeyi başarısız sayar (çıkış kodu `1`).

## `tfw preview`

Derlenmiş siteyi (`dist/`) bilgisayarınızda, sunucudaki Caddy'nin sunduğu gibi sunar: yayından önce son bir bakış için. `tfw dev`'den farkı: sayfaları derlemez, değişiklikleri izlemez, sayfalara betik eklemez; `dist/`'te ne varsa onu gösterir.

- Eski adreslerin (`aliases`) yönlendirmeleri `_redirects.caddy`'deki gibi gerçek 301 olur; dosyanın kendisi sunulmaz.
- Olmayan bir adres, dil klasörünün 404 sayfasını (`/en/…` → `en/404.html`), yoksa `404.html`'i gösterir.
- `/yazilar` gibi eğik çizgisiz klasör adresi `/yazilar/`'a yönlendirilir.
- `dist/` yoksa önce `tfw build` çalıştırmanızı söyler (çıkış kodu `2`).

| Seçenek | Ne yapar |
|---|---|
| `--port 1111` | Port (varsayılan 1111; `0` boş bir port seçer) |
| `--host 127.0.0.1` | Dinlenen adres |
| `--out <klasör>` | Sunulacak klasör (varsayılan `dist`) |
| `--open` | Tarayıcıda açar |

Mutlak adresler (paylaşım kartları, kanonik adres, beslemeler) `base_url`'deki gerçek adresi gösterir; sayfalar arası bağlantılar yerelde çalışır.

## `tfw info`

`tfw`, Typst, TypeScript ve rolldown sürümlerini, programın derlendiği hedefi ve önbellek klasörlerini gösterir. Hata bildirirken eklemek için. `--format json` aynı bilgiyi tek satır JSON olarak yazar.

## `tfw doctor`

Sayfaları derlemeden kurulumu denetler ve gördüğünü anlatır: `site.toml`, içerik klasörü, şablonlar, çıktı klasörünün yazılabilirliği, fontlar, paket klasörleri, önbellek. Bir şey ters gittiğinde ilk bakılacak yer.

## `tfw util render <dosya.typ>`

Tek bir Typst dosyasını derleyip sayfa gövdesinin HTML'ini terminale yazar. Bir öğenin HTML'de neye dönüştüğünü görmek için.

## `tfw vendor`

Sayfaların kullandığı Typst paketlerini `vendor/packages/`'a kopyalar; böylece site ağsız derlenebilir ([Yayına almak](deploy.md#ağsız-derleme-tfw-vendor)). `--offline` ile yalnızca bilgisayarda zaten olan paketleri kopyalar.

## `tfw install`

Sitenin betikleri için `package.json`'daki npm paketlerini kurar; Node.js gerekmez. Sürümleri npm'in kurallarıyla seçer, npm'in kendi kilit dosyasını (`package-lock.json`) yazar ve paketleri `node_modules/`'a koyar. Kilit dosyasında olan ve hâlâ uyan sürümler değişmez. Her paket npm deposundan indirilir, kilit dosyasındaki özetiyle denetlenir ve `~/.cache/tfw/npm/`'de saklanır; paketlerin kurulum betikleri (`postinstall` vb.) hiç çalıştırılmaz. `--offline` ile yalnızca önbellekte olanları kurar.

`tfw build` ve `tfw dev` kilit dosyasını hiç değiştirmez: `node_modules/` eksikse ya da eskiyse paketleri kilit dosyasından aynen kurar. `package.json` kilit dosyasından sonra değiştiyse `tfw install` çalıştırmanızı söyler.

Sitede `yarn.lock`, `pnpm-lock.yaml` ya da `bun.lock` varsa paketleri o araç yönetir; tfw `node_modules/`'a dokunmaz, olanı kullanır. npm'in kendisi de aynı `package-lock.json`'la çalışır.

## `tfw add <paket>…`

Paketleri `package.json`'a ekler ve kurar: `tfw add canvas-confetti`, `tfw add preact@^11`, `tfw add -D @types/canvas-confetti`. Sürüm yazılmazsa en son sürüm `^` ile yazılır (`^1.9.4`). `-D` paketi `devDependencies`'e koyar (türler gibi yalnızca geliştirirken gerekenler).

## `tfw remove <paket>…`

Paketleri `package.json`'dan, kilit dosyasından ve `node_modules/`'dan çıkarır.

## `tfw clean`

`dist/` ve `.tfw/` (önbellek) klasörlerini siler. Yalnızca sitenin klasörünün içindekileri siler.

## `tfw util highlight-css`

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
| `TFW_ENV` | Varsayılan profil |
| `TFW_<AYAR>` | `site.toml` ayarı: `TFW_BASE_URL`, `TFW_BUILD__MINIFY=false` ([Yapılandırma](configuration.md#ortam-değişkenleri)) |
| `SOURCE_DATE_EPOCH` | Derleme zamanı yerine sabit an (Unix saniyesi) |
| `NO_COLOR` | Renksiz çıktı |

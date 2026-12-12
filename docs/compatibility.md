# Uyumluluk politikası

Typeset, **1.0.0** sürümünden itibaren [SemVer 2.0.0](https://semver.org/lang/tr/) sürümleme kurallarına uyar. Bu belge, sitelerin, temaların ve derleme kancalarının yeni sürümlerden ne bekleyebileceğini tanımlar.

## Açık yüzey ve sürüm kuralları

Kararlı kabul edilen her şey [Açık yüzey](reference/surface.md) sayfasında `kararlı` olarak işaretlenmiştir: CLI komutları ve seçenekleri, çıkış kodları, ortam değişkenleri, dizin düzeni, `site.toml` / `theme.toml` / `_collection.toml` / `_from_data.toml` / `typeset.lock` anahtarları, frontmatter alanları, `@typeset/web` işlevleri, şablon değişkenleri ve filtreleri, kanca sözleşmesi ve TypeScript modülleri. Bu yüzey anlık görüntü testleriyle korunur.

| Sürüm türü | Örnek | Ne beklenir? |
|---|---|---|
| **Yama** (`PATCH`) | `1.0.0 → 1.0.1` | Yalnızca hata ve güvenlik düzeltmeleri. Kararlı yüzeyde değişiklik yoktur. |
| **Küçük** (`MINOR`) | `1.0.0 → 1.1.0` | Geriye uyumlu yeni özellikler, yeni ayarlar ve isteğe bağlı alanlar. Kararlı yüzeyde kırıcı değişiklik yapılmaz. |
| **Ana** (`MAJOR`) | `1.x → 2.0.0` | Kararlı yüzeyde kırıcı değişiklik olabilir. Her kırıcı değişiklik için: (1) en az bir ana sürüm boyunca eski yol uyarıyla çalışmaya devam eder, (2) [CHANGELOG](../CHANGELOG.md)'da adım adım geçiş rehberi verilir. |

`iç` işaretli öğeler (insan için yazılan hata metinlerinin tam cümleleri, `.typeset/` önbellek biçimi, `/assets/` altındaki özetli adlar, gömülü şablonların iç HTML'i) bu sözün dışındadır ve haber verilmeden değişebilir.

## Typst ve bağımlılık yükseltmeleri

- **Typst yükseltmesi** bir **küçük** (`MINOR`) sürüm değişikliğidir. Typst'in kendisi bir öğenin dizgisini, matematik çıktısını ya da standart kütüphane davranışını değiştirirse, bu farklar [CHANGELOG](../CHANGELOG.md)'da açıkça belirtilir.
- **TypeScript (`tsc`)** ve **`rolldown`** yükseltmeleri de geriye uyumluysa küçük sürümde yapılır; kırmaya yol açacak bir davranış değişikliği not edilir.
- Yeni bir **erişilebilirlik uyarısı** ya da yeni bir **denetim uyarısı** eklenmesi kırıcı değişiklik sayılmaz (`--strict` kullanan siteler yükseltmede yeni uyarıları görebilir).

## Temalar

Bir tema `theme.toml` içinde `typeset = ">=1.0, <2.0"` aralığını belirtir. Typeset 1.x sürümleri bu aralığa uyan temaları kırmaz; yeni bir tema özelliği eklenirse yalnızca isteyen temalar kullanır.

## Desteklenen platformlar

- **Linux `x86_64` (`x86_64-unknown-linux-gnu`)**
- **Linux `ARM64` (`aarch64-unknown-linux-gnu`)**

Hazır ikililer ve `ghcr.io/efe-clk/typeset` Docker imajı bu iki mimari için derlenir ve CI'da denenir. macOS ve Windows kapsam dışıdır.

## Değişiklik günlüğü biçimi

[CHANGELOG.md](../CHANGELOG.md) her sürümde şu standart bölümleri kullanır (yalnızca dolu olanlar yazılır):

- **Eklenen:** yeni özellikler ve ayarlar.
- **Değişen:** mevcut davranışlardaki geriye uyumlu değişiklikler.
- **Kullanımdan kalkan:** sonraki ana sürümde kaldırılacak, şimdilik uyarıyla çalışan yollar.
- **Kaldırılan:** kaldırılan özellikler (yalnızca ana sürümlerde).
- **Düzeltilen:** hata ve güvenlik düzeltmeleri.
- **Geçiş:** yükseltirken yapılması gereken adımlar (varsa).

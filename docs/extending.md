# Typeset'i genişletmek

Typeset tek parça bir programdır: eklenti yüklemez, içine dışarıdan kod almaz. Her özellik içindedir ve `site.toml`'dan açılıp kapanır. Bu, her sürümün aynı testlerden geçmesini ve sitenizin yıllarca aynı şekilde derlenmesini sağlar.

Yine de her site bir gün Typeset'in bilmediği bir şey ister. Bunun iki yolu var:

1. **Açık yüzey:** ayarlar, şablonlar, temalar ve Typst tarafındaki `@typeset/web`. Kararlı olan her şey [Açık yüzey](reference/surface.md) sayfasında listelenir; bir sürümde değişirse [CHANGELOG](../CHANGELOG.md)'da bir geçiş notu olur.
2. **Derleme kancaları:** derlemeden önce ya da sonra çalışan kendi programlarınız. Typeset'in yapmadığı bir işi (veri çekmek, istatistik üretmek, ek bir denetim) kendiniz eklersiniz.

## Hangisini ne zaman?

| İstediğiniz | Yol |
|---|---|
| Sayfanın görünüşünü ya da iskeletini değiştirmek | [Şablonlar](templates.md), CSS |
| Temanın bir şablonunun yalnızca bir bölümünü değiştirmek | [`@theme/` ile genişletmek](templates.md#şablonları-genişletmek) |
| `<head>`'e etiket eklemek | [`@typeset/typeset/head.html`'i sarmak](templates.md#şablonları-genişletmek) |
| Sayfada veriyle bir şey çizmek, hesaplamak | Typst (`json()`, `csv()`, `@typeset/web`) |
| Tarayıcıda çalışan bir davranış | [TypeScript betikleri](scripts.md) |
| Sayfanın bir yerinde etkileşimli bir bileşen | [Etkileşimli parçalar](islands.md) |
| Derlemeden önce dışarıdan veri getirmek ya da dosya üretmek | `pre_build` kancası |
| Derlenmiş siteden bir şey üretmek ya da onu denetlemek | `post_build` kancası |

## Kancalar

Bir kanca, `site.toml`'daki `[hooks]` bölümüne yazılan bir programdır:

```toml
[hooks]
pre_build = ["hooks/fetch-data.sh"]
post_build = ["hooks/stats.ts"]
```

- `pre_build` kancaları Typeset siteyi okumadan önce çalışır. Sitenin klasörüne dosya yazabilirler; örneğin `content/` için bir sayfa ya da `data/` için bir [veri dosyası](content.md#veri-dosyaları-data-file).
- `post_build` kancaları site hatasız derlendikten sonra, dosyalar `dist/`'e yazılmadan önce çalışır. Derlenmiş siteyi `TYPESET_DIST` klasöründe görürler.
- İki tür de `TYPESET_OUT` klasörüne yazdıklarını siteye ekler.

Her ayar ve kural (sıra, zaman aşımı, profiller, `--no-hooks`) [Yapılandırma: `[hooks]`](configuration.md#hooks) bölümündedir. Kancanın aldığı değişkenlerin listesi [Açık yüzey: Kancalar](reference/surface.md#kancalar)'dadır.

### Kanca neyi görür, neyi göremez?

Kanca ayrı bir süreçtir ve Typeset'le yalnızca dosyalar ve `TYPESET_*` değişkenleri üzerinden konuşur:

- Sitenin klasöründe çalışır (`TYPESET_ROOT`), sizin izinlerinizle. Kanca sizin kodunuzdur; güvenmediğiniz bir kancayı eklemeyin.
- Typeset'in belleğini, ara verilerini ya da sayfaların derlenmemiş halini göremez. Typeset'in gördüğünü görmek istiyorsa derlenmiş siteyi (`TYPESET_DIST`) okur.
- Bir kabuk (`sh`) tarafından okunmaz: `"a.sh | b.sh"` çalışmaz. Böyle bir şey için bir betik yazın.
- Bittiğinde arkada bıraktığı süreçler durdurulur.

### Kabuk betiğiyle kanca

En basit kanca bir kabuk betiğidir. Çalıştırılabilir olmalıdır (`chmod +x hooks/version.sh`):

```sh
#!/bin/sh
# hooks/version.sh: sitenin hangi commit'ten derlendiğini yayınlar.
set -e
git rev-parse HEAD > "$TYPESET_OUT/version.txt"
```

```toml
[hooks]
post_build = ["hooks/version.sh"]
```

Kanca sıfır olmayan bir kodla çıkarsa derleme durur ve hiçbir dosya yazılmaz. Kancanın stderr'e yazdığı son satırlar hata mesajında görünür. Bu yüzden `set -e` ve anlaşılır hata mesajları işe yarar.

### TypeScript ile kanca

Kabuk bilmeyen biri kancasını TypeScript ile yazabilir. Typeset dosyayı derler, türlerini denetler ve sistemde kurulu Node.js, Bun ya da Deno ile çalıştırır.

1. Node.js, Bun ya da Deno'dan birinin kurulu olduğundan emin olun (`node --version`). Docker imajında Node.js hazırdır.
2. Kancayı yazın:

   ```ts
   // hooks/stats.ts
   import { distFiles, readDist, write } from "typeset/hooks";

   const pages = distFiles().filter((file) => file.endsWith(".html"));
   let words = 0;
   for (const page of pages) {
     words += readDist(page).replace(/<[^>]*>/g, " ").split(/\s+/).filter(Boolean).length;
   }
   write("stats.json", { pages: pages.length, words });
   ```

3. `site.toml`'a ekleyin: `post_build = ["hooks/stats.ts"]`.
4. Düzenleyicinizin `typeset/hooks`'u tanıması için `hooks/tsconfig.json` ekleyin ([örnek](configuration.md#typescript-ve-javascript-kancaları)).

`typeset build`'den sonra `dist/stats.json` oradadır. Örnek sitede aynı kanca çalışır: [`examples/showcase/hooks/stats.ts`](../examples/showcase/hooks/stats.ts).

`typeset/hooks` modülünün bütün işlevleri ve TypeScript kancalarının kuralları [Yapılandırma](configuration.md#typescript-ve-javascript-kancaları)'dadır. Kısaca:

- Kanca başka `.ts` dosyalarını göreli yolla alabilir; npm paketlerini `typeset add` ile kurup kullanabilir.
- Tür hataları derleme hatasıdır (`typeset dev`'de uyarı); yeri dosya, satır ve sütunla gösterilir.
- `node:fs` gibi modüllerin türleri için `typeset add -D @types/node`.

### Örnekler

**Dışarıdan veri getirmek (`pre_build`).** Bir API'den veri çekip [`data/`](content.md#veri-dosyaları-data-file) klasörüne yazın:

```sh
#!/bin/sh
# hooks/fetch-data.sh
set -e
mkdir -p data
curl -fsS https://api.example.com/projects.json > data/projeler.json
```

Dosya bundan sonra sıradan bir veri dosyasıdır: sayfada `data-file("projeler")`, şablonda `data.projeler`, TypeScript'te `typeset/data/projeler`. Yanıt bozuksa derleme dosyanın satırıyla durur, eksik bir site yayınlanmaz. `data/` olduğu gibi yayınlanmaz; yalnızca okuyan sayfalar kullanır. Üretilen dosyaları `.gitignore`'a eklemeyi unutmayın.

**Derlenmiş siteyi denetlemek (`post_build`).** Bir sorun bulunca sıfır olmayan kodla çıkan kanca, yayını durdurur:

```sh
#!/bin/sh
# hooks/no-lorem.sh: "Lorem ipsum" kalmış sayfa yayınlanmasın.
if grep -rl "Lorem ipsum" "$TYPESET_DIST" --include='*.html' >&2; then
  echo "bu sayfalarda örnek metin kalmış" >&2
  exit 1
fi
```

**Yalnızca yayında çalışan kanca.** Kancalar profille değiştirilebilir. `typeset dev`'de yavaş bir kancayı kapatmak için:

```toml
[hooks]
pre_build = ["hooks/fetch-data.sh"]

[env.development.hooks]
pre_build = []
```

### İyi bir kanca

- **Hep aynı sonucu versin.** Aynı girdiyle aynı dosyaları yazan kanca, Typeset'in tekrarlanabilir derlemesini bozmaz. Saati dosyaya yazmanız gerekiyorsa `SOURCE_DATE_EPOCH` değişkenine bakın: tanımlıysa sabit bir derleme anı verir.
- **Yalnızca kendi dosyalarını yazsın.** Siteye eklenecekleri `TYPESET_OUT`'a yazın; `dist/`'e doğrudan yazmayın (Typeset onu kancadan sonra yeniden yazar). Typeset'in ürettiği bir dosyanın üzerine yazmak hatadır.
- **Kısa sürsün.** Varsayılan süre 60 saniyedir (`timeout`). Ağdan veri çeken bir kanca için zaman aşımını kendi aracınızda da ayarlayın (`curl --max-time 20`).
- **`typeset dev`'i düşünsün.** Kancalar her yeniden derlemede çalışır. `changed()` (ya da `TYPESET_CHANGED`) hangi dosyaların değiştiğini söyler; kanca ilgisiz bir değişiklikte işini atlayabilir. Kancanın çalışırken sitenin klasörüne yazdığı dosyalar yeni bir derleme başlatmaz.
- **Hata mesajı versin.** Neyin yanlış gittiğini stderr'e yazın; Typeset son 20 satırı gösterir.

# Faz 18.3: Typst Universe'te ayrı yardımcı paket kararı

Tarih: 12.12.2026.

## Soru

Typeset'in sayfalara sunduğu yardımcılar (`@typeset/web:0.1.0`) için [Typst Universe](https://typst.app/universe/) (`@preview/...`) üzerinde ayrıca yayımlanan bir yardımcı paket gerekiyor mu?

## Değerlendirme

| Kriter | Gömülü `@typeset/web:0.1.0` | Ayrı `@preview/typeset-...` paketi |
|---|---|---|
| Çevrimdışı derleme | İkilinin içinde hazır; `typeset vendor` ya da ağ gerekmez | İlk derlemede indirme ve `vendor/packages/` kopyası gerekir |
| Sürüm uyumu | Typeset ikilisiyle birebir kilitli; 1.0 açık yüzeyi anlık görüntü testleriyle korunur | İkili sürümü ile Universe paket sürümünün kayma riski doğar |
| Çalışma biçimi | Site motorunun sağladığı sanal JSON dosyalarına (`site`, `pages`, `data-file`, `item`) ve HTML dönüştürücüsünün tanıdığı özel etiketlere (`<typeset-island>`, `<typeset-script>`, `<typeset-page-link>`) dayanır | Düz `typst compile` ile çalıştırıldığında bu sanal dosyalar ve dönüştürücü etiketleri yoktur; işlevlerin büyük kısmı yalnızca boş yer tutucu (stub) olabilir |
| Tema yardımcıları | `@typeset/theme:0.1.0` ve `@typeset/theme-<ad>:0.1.0` doğrudan etkin temanın `typst/lib.typ` dosyasından çözülür | Her temanın paketini ayrı ayrı Universe'e göndermek gerekir |
| Bakım yükü | Sıfır ek yayın kanalı | Typst Universe PR süreci, ek sürümleme ve çift belge bakımı |

## Karar

**Typst Universe'te ayrı bir yardımcı paket yayımlanmaz.** Gömülü `@typeset/web:0.1.0` (ve tema yardımcıları için `@typeset/theme:0.1.0`) Typeset sitelerinin tüm gereksinimlerini ağsız, sürüm kayması olmadan ve 1.0 açık yüzey güvencesiyle karşılar.

## Yeniden değerlendirme koşulu

Dış kullanıcılar Typeset dışındaki araçlarda (ör. yalnızca sade `typst compile` veya Tinymist editör tamamlaması) `@typeset/web` çağrıları içeren sayfaları Typeset olmadan derlemek için salt-imza (stub) bir paket talep ederse, yalnızca editör/önizleme amaçlı küçük bir `@preview` paketi ya da yerleşik bir `typeset util emit-stubs` komutu yeniden değerlendirilir.

#metadata((
  title: "Uyumluluk Politikası",
  summary: "Dondurulmuş 1.0 açık yüzeyi, SemVer güvencesi ve Typst yükseltme politikası.",
  weight: 30,
  translation_key: "compatibility",
))<frontmatter>

#import "@typeset/theme:0.1.0": note

= Anlamsal Sürümleme (1.0+)

`1.0.0` sürümünden başlayarak Typeset dondurulmuş açık yüzeyi için SemVer uygular:

- *Yama (`1.0.x`):* kırıcı değişiklik olmadan hata düzeltmeleri, güvenlik ve hız iyileştirmeleri.
- *Küçük (`1.x.0`):* geriye dönük uyumlu yeni özellikler, yeni ayar anahtarları, yeni CLI seçenekleri ve Typst derleyici yükseltmeleri.
- *Ana (`2.0.0`):* açık yüzeyde kırıcı değişiklikler — her zaman geçiş rehberi ve en az bir ana sürüm boyunca kullanımdan kalkma uyarılarıyla.

= Dondurulmuş Açık Yüzey

Aşağıdaki sözleşmeler anlık görüntü testleriyle korunur ve `1.x` boyunca kararlıdır:

- CLI alt komutları, seçenekleri, `--format json` alanları ve çıkış kodları (`0`, `1`, `2`).
- Yapılandırma şemaları (`site.toml`, `theme.toml`, `typeset.lock`, `_collection.toml`, `_from_data.toml` ve `[schema]` türleri).
- Yerleşik frontmatter alanları ve `@typeset/web:0.1.0` dışa aktarımları.
- Şablon arama sırası, `@theme/` ve `@typeset/` kalıtım önekleri, belgelenmiş şablon değişkenleri/işlevleri ve `base.html` blokları (`head`, `main`).
- Kanca ortam değişkenleri (`TYPESET_*`) ve `typeset/hooks` yardımcı modülü.
- Tarayıcı JS modülleri (`typeset`, `typeset/data/*`, `typeset/islands/*`) ve CSS parça durum öznitelikleri (`data-island`, `data-island-ready`, `data-island-error`).

#note[
  İnsan için yazılan hata cümleleri, `.typeset/` önbellek yapısı, içerik özetli varlık dosya adları ve `__` ile başlayan şablon değişkenleri iç sayılır; sürümler arasında değişebilir.
]

= Typst Derleyici Yükseltmeleri

Typeset belirli bir Typst sürümünü içine gömer (`typeset info` ile görülür). Typst yükseltmesi küçük (`minor`) sürümdür; sözdizimi veya HTML/MathML çıktısındaki farklar `CHANGELOG.md`'de açıkça belirtilir.

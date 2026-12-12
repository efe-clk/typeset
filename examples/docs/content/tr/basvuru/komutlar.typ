#metadata((
  title: "Komutlar",
  summary: "CLI alt komutları, ortak seçenekler ve çıkış kodları.",
  weight: 20,
  translation_key: "commands",
))<frontmatter>

#import "@typeset/web:0.1.0": data-file

= Komut Özeti

Aşağıdaki tablo `data/commands.toml` dosyasından `data-file("commands")` ile doğrudan üretilir:

#table(
  columns: (auto, 1fr),
  table.header([*Komut*], [*Ne yapar*]),
  ..data-file("commands").items.map(cmd => (raw(cmd.name), cmd.tr)).flatten(),
)

= Ortak Seçenekler

- `--strict`: herhangi bir uyarı çıkarsa `1` koduyla başarısız olur.
- `--offline`: derleme veya denetim sırasında ağ erişimini kapatır.
- `--env <ad>`: `site.toml`'daki `[env.<ad>]` profilini seçer.
- `--report`: `typeset build` sonunda sayfa sayfa betik ve parça boyutu raporu yazar.
- `--format json`: makinenin okuyabileceği JSON çıktısı üretir.
- `--no-hooks`: `[hooks]` komutlarını atlar.

= Çıkış Kodları

#table(
  columns: (auto, 1fr),
  table.header([*Kod*], [*Anlamı*]),
  [`0`], [Başarılı],
  [`1`], [Derleme hatası (veya `--strict` ile uyarı)],
  [`2`], [Yapılandırma ya da kullanım hatası],
)

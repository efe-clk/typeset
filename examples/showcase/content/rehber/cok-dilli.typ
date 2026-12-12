#import "@typeset/web:0.1.0": page, page-link

#metadata((
  title: "Çok dilli siteler",
  weight: 14,
  date: datetime(year: 2026, month: 11, day: 27),
  summary: "Dil klasörleri, çeviri bağlantıları, dile özel menüler ve beslemeler.",
  tags: ("çok dil",),
  categories: "içerik",
  series: "İleri konular",
))<frontmatter>

Bu sitenin iki dili var: Türkçe (varsayılan, kökte) ve İngilizce (`content/en/`).

= Çeviriler nasıl bağlanır?

/ Aynı yol: `iletisim.typ` ile `iletisim.en.typ` kendiliğinden eşleşir.
/ `translation_key`: Adları farklı sayfalar aynı anahtarla bağlanır: `hakkinda.typ` ile `en/about.typ` (`"about"`), `rehber/kurulum.typ` ile `en/guide/installation.typ` (`"install"`).

Bağlı sayfalar `<head>`'de `hreflang` taşır; tema sayfanın altında öteki dildeki sürüme bağlantı verir. #page-link("kurulum.typ")[Kurulum] sayfasının altına bakın.

= Bu sayfanın çevirileri

#let others = page().translations
#if others.len() == 0 [Bu sayfanın çevirisi yok; `page().translations` boş bir dizi.] else [
  #for t in others [- #link(t.url)[#t.title] (#t.lang)]
]

= Dile özel ayarlar

İngilizce sayfaların site adı (_Typeset Guide_) ve menüleri `site.toml`'daki `[lang.en]` bölümündedir. Koleksiyonlar, etiket sayfaları ve beslemeler her dilde ayrıdır: `/en/news/atom.xml`. İngilizce 404 sayfasını Typeset kendisi üretir.

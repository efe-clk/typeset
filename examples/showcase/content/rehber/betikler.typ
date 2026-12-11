#import "@typeset/web:0.1.0": script, data, page-link

#metadata((
  title: "TypeScript betikleri",
  weight: 11,
  date: datetime(year: 2026, month: 12, day: 6),
  summary: "Tema ve sayfa betikleri, Typst'ten betiğe veri, tür denetimi.",
  tags: ("TypeScript", "şablonlar"),
  categories: "görünüm",
  series: "İleri konular",
))<frontmatter>

Typeset `assets/` içindeki TypeScript dosyalarını derler: türlerini denetler, içe aktardıklarını birleştirir, küçültür. Node.js gerekmez.

= Temanın betiği

Bu sitenin teması her sayfaya bir betik ekler; kod bloklarındaki "Kopyala" düğmeleri ondan gelir. Şablonda (`themes/default/templates/base.html`) tek satırdır:

```jinja
{{ script('js/main.ts') }}
```

Betik `themes/default/assets/js/main.ts`'tir; ortak yardımcıları `_dom.ts`'ten alır. Adı `_` ile başlayan dosya ayrıca yayınlanmaz, onu içe aktaran betiklere girer.

= Sayfanın betiği ve verisi

Bir betik yalnızca bir sayfada gerekiyorsa sayfaya eklenir. Bu sayfa aşağıdaki satışları Typst'ten betiğe verir; betik (`assets/js/grafik.ts`) onlardan bir grafik çizer. Betik çalışmazsa tablo yerinde kalır.

#let satislar = (
  title: "Aylık satışlar",
  months: ("Eyl", "Eki", "Kas", "Ara"),
  values: (12, 19, 7, 15),
)

#data("satislar", satislar)
#script("js/grafik.ts")

#html.elem("div", attrs: (id: "grafik"))[
  #table(
    columns: satislar.months.len() + 1,
    [*Ay*], ..satislar.months,
    [*Satış*], ..satislar.values.map(str),
  )
]

Sayfada iki satır yeter:

```typst
#data("satislar", (
  title: "Aylık satışlar",
  months: ("Eyl", "Eki"),
  values: (12, 19),
))
#script("js/grafik.ts")
```

Betik veriyi türüyle okur:

```ts
import { data } from "typeset";

interface Sales { title: string; months: string[]; values: number[] }
const sales = data<Sales>("satislar");
```

Her iki betik de `_dom.ts`'i kullandığı için o kod bir kez, ayrı bir parça olarak yayınlanır; sayfa onu `modulepreload` ile önceden yükletir.

= Tür hataları

`typeset build` ve `typeset check` tür hatasında durur ve dosyayla satırı söyler. `typeset dev` aynı hatayı uyarı olarak gösterir, betik yine çalışır. Ayarlar sitenin kökündeki `tsconfig.json`'dadır; düzenleyiciler de onu okur.

Ayrıntılar: #page-link("sablonlar.typ")[şablonlar ve tema] bölümü ve Typeset'in `docs/scripts.md` belgesi.

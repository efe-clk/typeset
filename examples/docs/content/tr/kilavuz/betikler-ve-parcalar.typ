#metadata((
  title: "Betikler ve Parçalar",
  summary: "Sıfır kurulumlu TypeScript paketleme, tür güvenli sayfa verisi, npm paketleri ve etkileşimli parçalar.",
  weight: 40,
  translation_key: "scripts-and-islands",
))<frontmatter>

#import "@typeset/theme:0.1.0": note

= Gömülü TypeScript

Tarayıcı kodunu `assets/` altına `.ts` veya `.tsx` olarak yazın ve şablonda (`{{ script('js/main.ts') }}`) ya da sayfada ekleyin:

```typst
#import "@typeset/web:0.1.0": data, script

#data("grafik", (etiketler: ("Ç1", "Ç2", "Ç3"), degerler: (12, 19, 27)))
#script("js/grafik.ts")
```

Typeset içe aktarmaları birleştirir, ortak parçaları ayırır, `tsc` ile türleri denetler ve kullanılmayan kodu atar; düz TypeScript, Preact, React ve Web Components için Node.js gerekmez.

npm paketlerini doğrudan komut satırından ekleyin:

```sh
typeset add preact
```

= Etkileşimli Parçalar

`island()` ile sayfanın istediğiniz yerine etkileşimli bir bileşen yerleştirin:

```typst
#import "@typeset/web:0.1.0": island

#island("islands/quiz.tsx", props: (level: 2), load: "visible")[
  Etkileşimli sınav ekrana girince yüklenir.
]
```

Desteklenen `load` stratejileri:

- `"load"`: sayfa hazır olur olmaz yüklenir.
- `"idle"`: tarayıcı boş kalınca (`timeout` sınırıyla).
- `"visible"`: ekrana `margin` mesafesine yaklaşınca.
- `"interaction"`: fare üstüne gelince, odaklanınca veya tıklanınca (ilk tıklama korunur).
- `"media(...)"`: CSS medya sorgusu tuttuğunda.
- `"manual"`: betiğiniz `hydrate(el)` çağırdığında.

#note[
  `typeset check` ve `typeset build`, Typst'ten gelen `props` değerlerini parçanın TypeScript türlerine göre denetler ve uyuşmazlıkları doğrudan `island()` satırında gösterir.
]

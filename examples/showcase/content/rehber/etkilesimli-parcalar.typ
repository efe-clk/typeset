#import "@typeset/web:0.1.0": island, page-link

#metadata((
  title: "Etkileşimli parçalar",
  weight: 13,
  date: datetime(year: 2026, month: 12, day: 12),
  summary: "Sayfanın bir yerine bağlanan bileşenler: ne zaman yüklenecekleri, değerleri ve birbirleriyle konuşmaları.",
  tags: ("TypeScript", "şablonlar"),
  categories: "görünüm",
  series: "İleri konular",
))<frontmatter>

Sayfanın çoğu düz HTML'dir; yalnızca birkaç yeri tıklanınca bir şey yapar. `island` bir betiği sayfadaki yerine bağlar ve ancak gerektiğinde yükletir. Gövdesine yazdığınız, betik gelene kadar (ya da hiç gelmezse) görünen içeriktir.

= İlk tıklamada yüklenen parça

Aşağıdaki düğmelerin betiği, siz düğmeye yaklaşana kadar indirilmez (`load: "interaction"`). İlk tıklama kaybolmaz.

#let books = (
  (id: "dizgi", title: "Dizginin Temelleri", price: 180),
  (id: "web", title: "Web İçin Yazmak", price: 140),
)

#for book in books {
  island("islands/add-to-cart.ts", props: book, load: "interaction", class: "product")[
    *#book.title*, #book.price TL
    #html.elem("button", attrs: (type: "button"))[Sepete ekle]
  ]
}

= Birbiriyle konuşan parçalar

Sepetin kendisi ayrı bir parçadır. Düğmeler "cart" kanalına yazar, sepet onu dinler:

#island("islands/cart.ts", id: "cart")[Sepet boş.]

```ts
import { channel } from "typeset";

export const cart = channel<Item[]>("cart");
```

= Ekrana girince yüklenen Preact bileşeni

Bu küçük sınav Preact ile yazıldı (`assets/islands/quiz.tsx`). Betiği, kutu ekrana yaklaşınca iner (`load: "visible"`); soruları Typst'ten gelir.

#let questions = (
  (
    text: "Typeset içeriği hangi dilde yazılır?",
    answers: ("Markdown", "Typst", "HTML"),
    right: 1,
  ),
  (
    text: "Adı _ ile başlayan bir betiğe ne olur?",
    answers: ("Ayrıca yayınlanmaz", "Derleme durur", "İki kez yüklenir"),
    right: 0,
  ),
)

#island("islands/quiz.tsx", id: "quiz", props: (questions: questions), load: "visible", margin: "200px")[
  #for question in questions [
    - #question.text Yanıt: #question.answers.at(question.right).
  ]
]

```typst
#island("islands/quiz.tsx", props: (questions: questions), load: "visible")[
  Betik yoksa sorular ve yanıtları burada görünür.
]
```

Bir soruda `right` yerine `rigth` yazılsaydı `typeset build` bu sayfanın satırını göstererek dururdu: bileşenin beklediği değerler TypeScript ile denetlenir.

React, Solid, Vue, Svelte ve tarayıcının kendi öğeleri de aynı yolla kullanılır. Ayrıntılar: #page-link("betikler.typ")[TypeScript betikleri] bölümü ve Typeset'in `docs/islands.md` belgesi.

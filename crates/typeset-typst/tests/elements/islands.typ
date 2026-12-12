#import "@typeset/web:0.1.0": island

#island("islands/counter.tsx", props: (start: 3, when: datetime(year: 2026, month: 12, day: 1)), load: "visible")[
  Counter is *loading*…

  - one
  - two
]

In a line of text: #island("/islands/like.ts", inline: true, class: "like", id: "likes")[3 likes], done.

#island("islands/empty.ts", tag: "my-map", load: "media((min-width: 800px))")

#let card(n) = island("islands/card.ts", props: (n: n, text: "</script>"))[Card #n, with #island("islands/like.ts", inline: true)[a like]]

#card(1)
#card(2)

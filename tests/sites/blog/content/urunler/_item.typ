#import "@typeset/web:0.1.0": item, page

#eval(item().tanitim, mode: "markup")

Fiyatı #item().fiyat lira. Sonraki: #if page().next != none { page().next.title } else [yok].

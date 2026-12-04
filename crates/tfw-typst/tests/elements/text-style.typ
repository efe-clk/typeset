// Text styles (KR-5, 7.4): what differs from the page's outside style.
Plain #text(weight: "bold")[bold] #text(style: "italic")[italic]
#text(weight: "bold", style: "italic")[both] #text(weight: "light")[light]
#text(weight: 800)[extra bold].

#text(fill: rgb("#c00"))[red words in one run] and
#text(fill: rgb(0, 0, 255, 50%))[translucent].
#text(fill: gradient.linear(red, blue))[gradient is left to the theme].

#text(size: 20pt)[big] #text(size: 0.8em)[small] #text(size: 11pt)[same].

#text(font: "DejaVu Sans Mono")[monospaced] #text(font: ("New Computer Modern", "Libertinus Serif"))[serif]
#text(font: "DejaVu Sans")[sans] #text(font: "No Such Font")[unknown].

#text(lang: "en")[English words] and #text(lang: "en", region: "gb")[British].

#text(fill: rgb("#c00"))[a *strong* word, _emphasis_ and a #link("https://example.com")[link]].

#strong[Strong is not doubled] and #emph[neither is emphasis].

#show heading: set text(fill: rgb("#060"))
= Green heading

#set text(fill: rgb("#00c"))
Blue from here on.

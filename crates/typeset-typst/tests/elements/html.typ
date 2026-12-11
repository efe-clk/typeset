// Typst's `html` module (7.7): elements written by the author.
#html.elem("article", attrs: (class: "card", data-kind: "note"))[
  = Inside

  A paragraph with #html.elem("span", attrs: (class: "tag"))[inline *markup*] in it.
]

#html.details[
  #html.summary[More]
  Hidden text.
]

Line#html.br()break and #html.elem("kbd")[Ctrl] + #html.elem("kbd")[C].

#html.elem("script", attrs: (type: "module"))[#"if (a < b) { console.log('<ok>'); }"]

#html.elem("style")[```css
.card { color: red; }
```]

#html.frame[#rect(width: 10pt, height: 10pt)]

// In an equation, `html` elements show their content (like in the PDF).
$ #html.elem("mi", attrs: (mathvariant: "normal"))[x] + #html.elem("span")[text] $

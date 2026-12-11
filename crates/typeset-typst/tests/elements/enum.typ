+ one
+ two

#enum(start: 5, [five], [six])

#enum(reversed: true, [c], [b], [a])

3. explicit three
7. explicit seven

#enum(numbering: "a.", [alpha], [beta])

#enum(numbering: "I.", start: 4, [four], [five])

#enum(numbering: "a)", [paren], [paren two])

#enum(numbering: "(1)", reversed: true, [two], [one])

#set enum(numbering: "1.a.", full: true)
+ outer
  + inner
  + inner two
+ outer two

#set enum(numbering: n => "Step " + str(n) + ":", full: false)
+ first
+ second "quoted"

#set enum(numbering: n => "it's " + str(n))
+ apostrophe

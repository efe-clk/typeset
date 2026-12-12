#import "@typeset/web:0.1.0": item

#let member = item()

#eval(member.about.en, mode: "markup")

Joined on #member.joined.display("[day padding:none] [month repr:long] [year]").

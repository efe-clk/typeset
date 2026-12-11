#let works = bytes(```yaml
knuth:
  type: book
  title: The Art of Computer Programming
  author: Knuth, Donald E.
  date: 1968
  publisher: Addison-Wesley
turing:
  type: article
  title: On Computable Numbers
  author: Turing, Alan M.
  date: 1936
  parent:
    type: periodical
    title: Proceedings of the London Mathematical Society
```.text)

Knuth wrote a classic @knuth. Turing came earlier @turing @knuth.

As #cite(<turing>, form: "prose") showed, some numbers are not computable.

#bibliography(works, title: [References])

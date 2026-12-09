// Chapters and parts unnumbered in the PDF, as on the site (the developer, 2026-12-09).
//
// Quarto's Typst book template (orange-book 0.7.1) numbers headings whatever `number-sections`
// says; a set rule at the start of the body overrides it for everything after.
#set heading(numbering: none)

// A link leaving the book (to Wikipedia, say) also gets its address in a footnote, so the one PDF
// keeps it on paper (the developer, 2026-12-09). Links within the book point to a place, not a
// string, and are left alone. The address is plain text, not a link, else this rule would apply
// to it again.
#show link: it => {
  if type(it.dest) == str and not it.dest.starts-with("mailto:") {
    it
    footnote(text(hyphenate: false, it.dest))
  } else {
    it
  }
}

// Its parts draw a Roman numeral in their own code. This `part` replaces the template's for the
// parts that follow: the same page (style 0) without the numeral, the template's states updated
// through their keys, so its contents and headers still see the part; the part counter never
// stepped.
#import "@preview/orange-book:0.7.1": my-outline-small

#let part(title) = {
  pagebreak(to: "odd")
  state("part-change", false).update(x => true)
  state("part-state", none).update(x => title)
  [
    #context {
      let her = here()
      state("part-location", none).update(x => her)
    }

    #context {
      let main-color = state("main-color-state", none).at(here())
      set par(justify: false)
      place(block(width: 100%, height: 100%, outset: (x: 3cm, bottom: 2.5cm, top: 3cm), fill: main-color.lighten(70%)))
      place(top + right, text(fill: black, size: 3em, weight: "bold", box(width: 60%, title)))
      align(bottom + right, my-outline-small(
        title,
        state("appendix-state", none),
        state("part-state", none),
        state("part-location", none),
        state("part-change", false),
        counter("part-counter"),
        main-color,
        textSize1: 1.5em,
        textSize2: 1.3em,
        textSize3: 1.1em,
        textSize4: 1.1em,
        depth: state("outline-small-depth-state", none).at(here()),
        width: state("outline-small-width-state", none).at(here()),
      ))
    }
  ]
}

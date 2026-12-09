// The contents without part numerals (the developer, 2026-12-09), included in the header, before
// the template, since the contents come before the body (unnumbered.typ). orange-book's contents
// draw each part's numeral in a box 1.1cm wide (my-outline.typ), which is "N" now that the parts
// never step their counter; the box becomes blank space of its width, so the part's title bar
// starts where the chapter titles do and ends where their page numbers do.
//
// Each entry also keeps a column 1.2cm wide for its number, empty now: the whole contents are
// widened by it on the left (the developer, 2026-12-09), so entries and part bars (drawn with the
// entries) start flush with the title's box. Each entry is widened, not the whole contents: the
// title's heading breaks the page, which Typst forbids inside a container.
#show outline: it => {
  show box.where(width: 1.1cm): h(1.1cm)
  // The template's space above a part bar sits at the top of the pad, where Typst drops weak
  // space: it is put back outside, for the first chapter of each part.
  show outline.entry: e => {
    if e.level == 1 and state("part-change", false).at(e.element.location()) {
      v(1.2cm, weak: true)
    }
    pad(left: -1.2cm, e)
  }
  it
}

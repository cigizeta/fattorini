-- Every section heading (level 2) gets a "Top" link at its right end, back to the page's start
-- (the developer, 2026-12-07). Styled by theme-light.scss; HTML only, the book has no use for it.
function Header(el)
  -- `.no-top` spares a heading already at the top (the homepage's Contents).
  if el.level == 2 and quarto.doc.is_format("html") and not el.classes:includes("no-top") then
    el.content:insert(pandoc.RawInline("html", '<span class="top-link">[<a href="#">Top</a>]</span>'))
  end
  return el
end

-- Navigation as in Quarto's own guide (the developer, 2026-12-07): above each page's title a small
-- trail, "Home > chapter > page". Each page's chapter is read from _quarto-book.yml, the one list
-- of the pages, so nothing here repeats it. Quarto's own title block is off (title-block-style: none), so the trail
-- can stand above the title, which this filter writes itself. HTML only.

local root = nil

local function read_file(path)
  local file = io.open(path, "r")
  if not file then
    return nil
  end
  local text = file:read("a")
  file:close()
  return text
end

local function read_order()
  local text = read_file(root .. "/_quarto-book.yml")
  if not text then
    return {}
  end
  local meta = pandoc.read("---\n" .. text .. "\n---\n", "markdown").meta
  local pages = {}
  for _, entry in ipairs(meta.book.chapters) do
    if entry.part then
      local part = pandoc.utils.stringify(entry.part)
      for _, chapter in ipairs(entry.chapters) do
        table.insert(pages, { path = pandoc.utils.stringify(chapter), part = part })
      end
    end
  end
  return pages
end

function Pandoc(doc)
  if not quarto.doc.is_format("html") then
    return doc
  end
  root = quarto.project.directory:gsub("\\", "/")
  local here = quarto.doc.input_file:gsub("\\", "/"):sub(#root + 2)
  -- The homepage alone opens with its own links (_links.html), on the site only: the book's
  -- formats cannot take HTML.
  if here == "index.md" then
    local links = read_file(root .. "/_links.html")
    if links then
      doc.blocks:insert(1, pandoc.RawBlock("html", links))
    end
    return doc
  end
  local pages = read_order()
  for i, page in ipairs(pages) do
    if page.path == here then
      local title = pandoc.utils.stringify(doc.meta.title or "")
      local anchor = page.part:lower():gsub("%s+", "-")
      local head = {
        pandoc.Div(pandoc.Plain({
          pandoc.Link("Home", "../index.html"),
          pandoc.Str(" > "),
          pandoc.Link(page.part, "../index.html#" .. anchor),
          pandoc.Str(" > "),
          pandoc.Str(title),
        }), { class = "trail" }),
        pandoc.Header(1, title, { class = "page-title" }),
      }
      -- Quarto would print the title again above the trail: the title moves to `pagetitle`, which
      -- keeps the browser tab's name, and leaves the page to the one written here.
      doc.meta.pagetitle = doc.meta.title
      doc.meta.title = nil
      doc.meta.description = nil
      for k = #head, 1, -1 do
        doc.blocks:insert(1, head[k])
      end
      return doc
    end
  end
  return doc
end

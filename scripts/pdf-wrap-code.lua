-- Display-only break opportunities in inline code, so long identifiers wrap in
-- table cells. The Markdown source is unchanged.
--
-- LaTeX: escape the text and allow a line break after each of _ / . : -
-- DOCX: insert U+200B (zero-width space) after the same characters.

local latex_escape = {
  ["\\"] = "\\textbackslash{}",
  ["{"] = "\\{",
  ["}"] = "\\}",
  ["$"] = "\\$",
  ["&"] = "\\&",
  ["#"] = "\\#",
  ["^"] = "\\textasciicircum{}",
  ["_"] = "\\_",
  ["%"] = "\\%",
  ["~"] = "\\textasciitilde{}",
}

local function latex_code(text)
  local out = text:gsub("[\\{}$&#^_%%~]", latex_escape)
  out = out:gsub("([_/%.:%-])", "%1\\allowbreak{}")
  return "\\texttt{" .. out .. "}"
end

function Code(element)
  if FORMAT == "latex" or FORMAT == "beamer" then
    return pandoc.RawInline("latex", latex_code(element.text))
  end
  if FORMAT == "docx" then
    element.text = element.text:gsub("([_/%.:%-])", "%1\226\128\139")
    return element
  end
end

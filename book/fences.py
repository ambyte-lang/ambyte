"""Shared fence boundaries for the book's top-level, language-tagged examples."""
import re

OPEN = re.compile(r' {0,3}(`{3,}|~{3,})(\w+)[ \t]*')


def dedent(line, indent):
    """Remove up to the opener indentation, preserving extra code indentation."""
    # Pandoc expands tabs before parsing GitHub-flavored Markdown.
    line = line.expandtabs(4)
    return line[min(indent, len(line) - len(line.lstrip(' '))):]


def read_example(lines, start, stop, opening):
    marker = opening[1]
    indent = opening.start(1)
    closing = re.compile(r' {0,3}' + marker[0] + '{' + str(len(marker)) + r',}[ \t]*')
    for i in range(start, stop):
        if closing.fullmatch(lines[i]):
            return [dedent(line, indent) for line in lines[start:i]], i + 1
    raise ValueError('Unclosed code block or page break inside code')


def examples(markdown):
    lines = markdown.splitlines()
    i = 0
    while i < len(lines):
        opening = OPEN.fullmatch(lines[i])
        i += 1
        if opening:
            body, i = read_example(lines, i, len(lines), opening)
            yield '\n'.join(body)

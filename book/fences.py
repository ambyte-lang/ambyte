"""Shared fence boundaries for the book's top-level, language-tagged examples."""
import re

OPEN = re.compile(r'(`{3,}|~{3,})(\w+)[ \t]*')


def read_example(lines, start, stop, marker):
    closing = re.compile(r' {0,3}' + marker[0] + '{' + str(len(marker)) + r',}[ \t]*')
    for i in range(start, stop):
        if closing.fullmatch(lines[i]):
            return lines[start:i], i + 1
    raise ValueError('Unclosed code block or page break inside code')


def examples(markdown):
    lines = markdown.splitlines()
    i = 0
    while i < len(lines):
        opening = OPEN.fullmatch(lines[i])
        i += 1
        if opening:
            body, i = read_example(lines, i, len(lines), opening[1])
            yield '\n'.join(body)

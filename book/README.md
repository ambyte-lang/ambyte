# Ambyte · What It Feels Like to Think in Ambyte

[Read the manuscript](AMBYTE.md) · [Web edition](https://ambyte-lang.github.io/ambyte/) · [PDF](https://ambyte-lang.github.io/ambyte/Ambyte.pdf)

Edit `AMBYTE.md` once for both editions. The web edition embeds the newly built PDF for offline reading. The PDF also has a stable standalone URL. Both use the bundled fonts and the same curves from `cover.py`. Each font family includes its OFL notice.

## Build from the repository root

Install Python 3.12, make, Node.js, sha256sum and Pandoc 3.x. Then run

```sh
python3 -m venv book/.venv
. book/.venv/bin/activate
python -m pip install -r book/requirements.txt
make -C book check
```

Open `book/build/site/index.html` or `book/build/site/Ambyte.pdf`. Generated files stay under the ignored build directory. Only these two files are staged for Pages.

## Edit the print layout

Keep paragraphs on one physical line. Standalone HTML comments name the print pages. Move them with their content. Insert a unique marker such as `<!-- page: extra-example -->` before a complete block if a page overflows. Keep tables, fences and headings together. The compositor fits each marked page within a limited range, then fails if the content still does not fit.

Update `index.json` when subjects move. Preserve anchors used by illustrations, internal links and index entries. The preview layout has room for the introduction, orientation, 14 chapters and 36 index entries. Expand the contents and index layouts and corresponding checks before adding chapters. The web renderer uses Pandoc. The PDF renderer supports the narrower Markdown subset used by this book. Inspect both outputs after structural changes.

## Publish

The [Book workflow](../.github/workflows/book.yml) builds and checks both editions for changes to this directory or the workflow. Pull requests can produce a review artifact. Deployment requires a successful build on upstream main. To republish without editing the book, run Book manually on main. Keep the repository Pages source set to GitHub Actions.

Before publishing, check the PDF page extents, internal links, HTML anchors, source snippets and embedded PDF equality with the build command above. Review the cover and code layout visually. The build does not execute examples, validate remote URLs or prove browser compatibility.

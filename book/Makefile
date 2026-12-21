PYTHON ?= python3
.PHONY: all check
all: check
check:
	sha256sum -c fonts/SHA256SUMS
	$(PYTHON) book.py
	$(PYTHON) verify.py
	$(PYTHON) html_build.py
	$(PYTHON) check_html.py
	$(PYTHON) -m unittest -q test_checks
	node --check reader.js
	mkdir -p build/site
	cp build/index.html build/Ambyte.pdf build/site/

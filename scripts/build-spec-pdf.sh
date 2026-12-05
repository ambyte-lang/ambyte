#!/usr/bin/env bash
# Build the PDF edition of docs/SPEC_ambyte-core-semantics-v0.md.
#
# Usage:   scripts/build-spec-pdf.sh [OUTPUT.pdf]
# Default: build/ambyte-core-semantics-v0.pdf (build/ is ignored by git).
# Needs:   pandoc and tectonic on PATH. Tectonic may download TeX support
#          files on its first run.
# Effects: writes OUTPUT.pdf (creating its directory); nothing else in the
#          repository changes. The PDF is a build output: do not commit it.
# Exit:    0 on success; 2 if a tool is missing; pandoc's status otherwise.

main() {
  set -euo pipefail
  unset CDPATH GLOBIGNORE

  local repo_root out tool
  repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
  out="${1:-build/ambyte-core-semantics-v0.pdf}"

  for tool in pandoc tectonic; do
    if ! command -v "$tool" >/dev/null 2>&1; then
      printf 'build-spec-pdf: %s is not installed\n' "$tool" >&2 || :
      return 2
    fi
  done

  cd -- "$repo_root"
  mkdir -p -- "$(dirname -- "$out")"
  command pandoc docs/SPEC_ambyte-core-semantics-v0.md \
    --from=markdown+gfm_auto_identifiers-latex_macros \
    --lua-filter=scripts/pdf-wrap-code.lua \
    --pdf-engine=tectonic \
    --toc \
    -V geometry:margin=2.2cm \
    -V fontsize=10pt \
    -V colorlinks=true \
    --output="$out"
  printf 'Wrote %s\n' "$out"
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
  main "$@"
fi

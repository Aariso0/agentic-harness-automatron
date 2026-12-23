#!/bin/sh
set -eu

cd "$(dirname "$0")/../../.."

status=0
legacy_paths=':(exclude)ui :(exclude)cmake :(exclude)CMakeLists.txt :(exclude)packaging :(exclude).github/workflows/cmake-single-platform.yml :(exclude)docs/adr :(exclude)docs/agent-docs/investigations/history.md :(exclude)modules/ui-introspection/finalizer.md :(exclude)crates/desktop-ui/scripts/check-tree.sh'

scan() {
  label="$1"
  pattern="$2"
  if git grep -nEI "$pattern" -- . $legacy_paths >/tmp/automatron-check-tree.out 2>/dev/null; then
    echo "legacy reference ($label):" >&2
    cat /tmp/automatron-check-tree.out >&2
    status=1
  fi
}

scan "Voice-AI" 'Voice-AI'
scan "CMake" '(^|[^[:alnum:]_])CMake([^[:alnum:]_]|$)'
scan "Qt" '(^|[^[:alnum:]_])Qt([^[:alnum:]_]|$)'
scan "flatpak" '(^|[^[:alnum:]_])[Ff]latpak([^[:alnum:]_]|$)'
scan "ui/" '(^|[^[:alnum:]_-])ui/'

find crates/desktop-ui -path '*/target' -prune -o -type f \( -name '*.cpp' -o -name '*.h' -o -name '*.hpp' -o -name 'CMakeLists.txt' \) -print >/tmp/automatron-check-tree.out
if [ -s /tmp/automatron-check-tree.out ]; then
  echo "unexpected legacy source files:" >&2
  cat /tmp/automatron-check-tree.out >&2
  status=1
fi

if [ "${1:-}" = "--final" ]; then
  for path in ui CMakeLists.txt cmake packaging .github/workflows/cmake-single-platform.yml; do
    if [ -e "$path" ]; then
      echo "legacy path still present: $path" >&2
      status=1
    fi
  done
fi

if [ "$status" -ne 0 ]; then
  exit 1
fi

echo "tree check passed"

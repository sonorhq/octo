#!/usr/bin/env bash
# Puts the wire-samples test module into an Octo checkout. Safe to run twice; a missing target or
# anchor means upstream moved, and the run fails so the schedule shows it.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
octo="${1:?usage: apply.sh <octo-dir>}"
dir="$octo/crates/octo/src/services/subsonic"
mod_rs="$dir/mod.rs"
anchor="mod subsonic_wire_golden_tests;"

if [ ! -d "$dir" ] || [ ! -f "$mod_rs" ]; then
  echo "apply.sh: $mod_rs is missing; upstream moved the subsonic service" >&2
  exit 1
fi
if [ "$(grep -cxF "$anchor" "$mod_rs")" != "1" ]; then
  echo "apply.sh: the anchor '$anchor' is not in $mod_rs exactly once; upstream changed it" >&2
  exit 1
fi

cp -f "$here/sonor_wire_samples_tests.rs" "$dir/sonor_wire_samples_tests.rs"

if ! grep -qxF "mod sonor_wire_samples_tests;" "$mod_rs"; then
  awk -v anchor="$anchor" '
    { print }
    $0 == anchor { print "#[cfg(test)]"; print "mod sonor_wire_samples_tests;" }
  ' "$mod_rs" > "$mod_rs.sonor-tmp"
  mv "$mod_rs.sonor-tmp" "$mod_rs"
fi
echo "apply.sh: sonor_wire_samples_tests is in place in $dir"

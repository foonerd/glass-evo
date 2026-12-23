#!/bin/sh
# face-module-gate.sh MODULE.wasm
# A module for a browser must not reach the system's clock. In a browser a
# module has no system behind it: the standard library's clock stops the
# module where it is asked, and the page loses its face. The linker keeps
# the library's words for that stop in a module that can reach the clock
# and drops them from one that cannot, so a module that holds them is
# refused here: in the workshop pass and at the release build alike. The
# time in a browser is the page's, handed in with every frame (lead's
# clock, the log's).
#
# The words are the pinned toolchain's own. Where its library for a
# browser module no longer holds them, this gate cannot see and says so,
# instead of passing a module it did not read. Run from the repository.
set -eu
module=${1:?face-module-gate.sh MODULE.wasm}
words='time not implemented on this platform'
[ -s "$module" ] || { echo "face-module-gate: no module at $module" >&2; exit 2; }
std=$(ls "$(rustc --print sysroot)"/lib/rustlib/wasm32-unknown-unknown/lib/libstd-*.rlib 2>/dev/null | head -n 1)
if [ -z "$std" ] || ! grep -q -a "$words" "$std"; then
  echo "face-module-gate: the toolchain's library for a browser module does not stop its clock with the words this gate looks for (\"$words\"): read them again in the library's source for this toolchain and set them here" >&2
  exit 2
fi
if grep -q -a "$words" "$module"; then
  echo "face-module-gate: $module can reach the system clock, which a browser module does not have: the page's face would stop where it is asked. Take the time from what the page sets with every frame (lead::clock_us, lead::epoch_nanos)." >&2
  exit 1
fi
echo "face-module-gate: $module reaches no system clock"

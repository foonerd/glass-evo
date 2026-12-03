#!/bin/bash
# The proof that the build's download still finds its way through GitHub's
# API (scripts/fetch.sh). That way is taken only while GitHub's download
# path is down, which is rare, so nothing else would say that it had broken
# before the day it is needed: this says so at every push.
#
# SDL's source, which the Android build takes from a GitHub release, is
# fetched with the release's download address closed to curl (github.com is
# sent to this machine, to a port where nothing listens), GitHub's API and
# the machines that hold the bytes reached as ever, and is held to the
# digest scripts/ship-android.sh names.
#
# GH_TOKEN, when set, authenticates the API's two questions.
set -euo pipefail
ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^SDL_VERSION=//p' "$ROOT/scripts/ship-android.sh")
sha=$(sed -n 's/^SDL_SHA256=//p' "$ROOT/scripts/ship-android.sh")
[ -n "$version" ] && [ -n "$sha" ] || { echo "fetch-check: scripts/ship-android.sh names no SDL version and digest" >&2; exit 1; }
name=SDL2-$version.tar.gz

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# curl reads this for every call fetch.sh makes, and for those alone.
printf 'connect-to = "github.com:443:127.0.0.1:1"\n' > "$work/.curlrc"
if ! CURL_HOME=$work bash "$ROOT/scripts/fetch.sh" \
  "https://github.com/libsdl-org/SDL/releases/download/release-$version/$name" "$work/$name" "$sha" 2> "$work/said"; then
  cat "$work/said" >&2
  echo "fetch-check: $name did not arrive through GitHub's API" >&2
  exit 1
fi
if ! grep -q "asking GitHub's API" "$work/said"; then
  cat "$work/said" >&2
  echo "fetch-check: the download address answered, so the API was never asked: nothing is proven" >&2
  exit 1
fi
echo "fetch-check: $name arrived through GitHub's API and is the file expected"

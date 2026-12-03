#!/bin/bash
# One download for the build scripts: fetch.sh URL FILE [SHA256].
# A connection that fails or stalls is tried again. The file appears under
# its name only when it is whole, and, with a digest given, only when it is
# the file expected.
#
# A file of a GitHub release, asked for by its download address
# (https://github.com/OWNER/REPO/releases/download/TAG/NAME), that does not
# arrive that way is asked for once more through GitHub's API, which other
# machines serve: the download path has answered 504 for over an hour while
# the API delivered the same files. GH_TOKEN, when set, authenticates the
# API's two questions (a workflow's own token will do); without it they
# count against the sixty an hour GitHub allows an address. Whichever way
# the file came, it is held to the digest given here or, by the caller, to
# the signature it verifies.
set -euo pipefail
url=$1
file=$2
sha=${3:-}
part=$file.part
mkdir -p "$(dirname "$file")"
trap 'rm -f "$part" "$part.listing"' EXIT

download() {
  curl -fL --no-progress-meter --retry 5 --retry-delay 3 --retry-all-errors \
    --connect-timeout 20 --speed-limit 1024 --speed-time 30 "$@"
}

# A question to the API: tried again where the connection fails or the API
# is busy, not where it answers no (a release or a file that is not there,
# a limit reached), which asking again does not change.
ask() {
  curl -fL --no-progress-meter --retry 5 --retry-delay 3 --retry-connrefused \
    --connect-timeout 20 --max-time 60 "$@"
}

# The same file through the API: the release's listing names every asset's
# own address just before its name, and that address, asked for as a file,
# delivers it. curl does not carry the token on to the machine the API
# sends it to for the bytes.
from_api() {
  local rest repo tag name asset
  rest=${url#https://github.com/}
  repo=$(printf '%s' "$rest" | cut -d/ -f1-2)
  rest=${rest#*/releases/download/}
  tag=${rest%/*}
  name=${rest##*/}
  ask ${GH_TOKEN:+-H "Authorization: Bearer $GH_TOKEN"} -H 'Accept: application/vnd.github+json' \
    -o "$part.listing" "https://api.github.com/repos/$repo/releases/tags/$tag" \
    || { echo "fetch: GitHub's API did not list the release $tag of $repo" >&2; return 1; }
  asset=$(grep -oE '"(url|name)": *"[^"]*"' "$part.listing" | awk -F'"' -v want="$name" '
    $2 == "url" && $4 ~ /^https:\/\/api\.github\.com\/repos\/.*\/releases\/assets\/[0-9]+$/ { address = $4; next }
    $2 == "name" { if (address != "" && $4 == want) { print address; exit } address = "" }')
  [ -n "$asset" ] || { echo "fetch: the release $tag of $repo lists no file named $name" >&2; return 1; }
  download ${GH_TOKEN:+-H "Authorization: Bearer $GH_TOKEN"} -H 'Accept: application/octet-stream' \
    -o "$part" "$asset" \
    || { echo "fetch: GitHub's API did not deliver $name of the release $tag of $repo" >&2; return 1; }
}

if ! download -o "$part" "$url"; then
  case "$url" in
    https://github.com/*/*/releases/download/*/*)
      echo "fetch: $url did not arrive by the download path; asking GitHub's API for the same file" >&2
      from_api || exit 1
      ;;
    *) exit 1 ;;
  esac
fi
if [ -n "$sha" ]; then
  got=$(sha256sum "$part" | cut -d' ' -f1)
  [ "$got" = "$sha" ] || { echo "fetch: $url has sha256 $got, expected $sha" >&2; exit 1; }
fi
mv "$part" "$file"

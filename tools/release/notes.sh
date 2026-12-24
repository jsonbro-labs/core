#!/bin/sh
# Checks that a tag names the version in Cargo.toml and prints that version's section of
# CHANGELOG.md, which becomes the text of the release.
#
#   tools/release/notes.sh v0.1.0
set -eu
cd "$(dirname "$0")/../.."

tag=${1:?usage: notes.sh <tag>}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)

if [ "$tag" != "v$version" ]; then
  echo "The tag is $tag, but Cargo.toml has version $version, so the tag must be v$version." >&2
  exit 1
fi

# From the version's heading to the next one, or to the links at the end.
notes=$(awk -v heading="## [$version]" '
  index($0, heading) == 1 { found = 1; next }
  found && (/^## / || /^\[[^]]*\]: /) { exit }
  found { print }
' CHANGELOG.md)

if [ -z "$(printf '%s' "$notes" | tr -d '[:space:]')" ]; then
  echo "CHANGELOG.md has no text under \"## [$version]\"." >&2
  exit 1
fi
printf '%s\n' "$notes"

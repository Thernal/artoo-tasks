#!/bin/sh
# package.sh <artoo-version> <target>: a release build for that Artoo release, in dist/ under the name Artoo's
# Settings → Plugins looks for: <id>-sdk<N>-<target>.zip when the SDK says its version N (one build for every Artoo
# with that SDK), else <id>-<artoo-version>-<target>.zip.
set -e
cd "$(dirname "$0")/.."
version=$1 target=$2
library=$(sh scripts/build.sh release "$version" "$target")
id=$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)
sdk=${ARTOO_SDK:-$(sh scripts/fetch-sdk.sh "$version" "$target")}
major=$(sed -n 's/^sdk=\([0-9][0-9]*\).*/\1/p' "$sdk/sdk.txt")
mkdir -p dist
if [ -n "$major" ]; then
  out=$PWD/dist/$id-sdk$major-$target.zip
else
  out=$PWD/dist/$id-$version-$target.zip
fi
rm -f "$out"
cd "$(dirname "$library")"
if command -v zip >/dev/null; then
  zip -q "$out" "$(basename "$library")"
else
  7z a -bd "$out" "$(basename "$library")" >/dev/null
fi
echo "$out"

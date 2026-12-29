#!/usr/bin/env bash
# Builds the Arch package from a finished .deb: build.sh <file.deb> <output folder>
# Runs as root in a clean Arch container, because makepkg refuses to run as root itself.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
deb="$(realpath "$1")"
out="$(realpath "$2")"
version="$(sed -n 's/^  "version": "\(.*\)",$/\1/p' "$here/../../src-tauri/tauri.conf.json")"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
sed "s/^pkgver=.*/pkgver=$version/" "$here/PKGBUILD" >"$work/PKGBUILD"
# makepkg uses these instead of downloading its sources.
cp "$deb" "$work/decepticon-console-$version.deb"
cp "$here/../../LICENSE" "$work/decepticon-console-$version-LICENSE"
chown -R nobody "$work"
# The dependencies are only needed to run the app, and this step only repackages it.
(cd "$work" && setpriv --reuid=nobody --clear-groups env HOME="$work" PKGEXT=.pkg.tar.zst makepkg --nodeps)
cp "$work"/decepticon-console-"$version"-*.pkg.tar.zst "$out/decepticon-console-linux-x86_64.pkg.tar.zst"

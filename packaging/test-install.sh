#!/usr/bin/env bash
# Installs from a local folder in a clean container and checks that the app can load.
#   docker run --rm -v "$PWD:/src:ro" fedora:latest bash /src/packaging/test-install.sh /src/dist-packages
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"

# Clean images have no package lists yet, and Ubuntu's has no curl. A real desktop has both.
if command -v apt-get >/dev/null; then
  apt-get update -qq && apt-get install -y -qq curl ca-certificates >/dev/null
elif command -v pacman >/dev/null; then
  pacman -Syu --noconfirm >/dev/null
fi

DECEPTICON_CONSOLE_URL="file://$1" bash "$here/../install.sh"

missing="$(ldd /usr/bin/decepticon-console 2>&1 | grep -E 'not found' || true)"
if [ -n "$missing" ]; then
  echo "Libraries are missing:" >&2
  echo "$missing" >&2
  exit 1
fi
ls /usr/share/applications/*ecepticon*.desktop >/dev/null
echo "Installed, and every library it needs is present."

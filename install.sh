#!/usr/bin/env bash
# Installs the latest Decepticon Console on Ubuntu, Fedora, Garuda and their relatives.
#   curl -fsSL https://raw.githubusercontent.com/rokon-kit/deception/main/install.sh | bash
set -euo pipefail

# Where the packages are. Tests point this at a local folder.
BASE_URL="${DECEPTICON_CONSOLE_URL:-https://github.com/rokon-kit/deception/releases/latest/download}"

fail() {
  printf 'Error: %s\n' "$1" >&2
  exit 1
}

as_root() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
  elif command -v sudo >/dev/null; then
    sudo "$@"
  else
    fail "installing a package needs root, and sudo is not available."
  fi
}

# Prints apt, dnf or pacman. ID_LIKE covers derivatives such as Garuda (arch) or Mint (ubuntu).
package_manager() {
  local ID="" ID_LIKE=""
  [ -r /etc/os-release ] || fail "/etc/os-release is missing, so the distribution is unknown."
  # shellcheck source=/dev/null
  . /etc/os-release
  case " $ID $ID_LIKE " in
    *" ubuntu "* | *" debian "*) echo apt ;;
    *" fedora "*) echo dnf ;;
    *" arch "*) echo pacman ;;
    *) fail "$ID is not supported. Packages: https://github.com/rokon-kit/deception/releases" ;;
  esac
}

# The whole script is one function, so a download that stops halfway runs nothing.
main() {
  local manager file
  [ "$(uname -s)" = Linux ] || fail "this script is for Linux. See the README for other systems."
  [ "$(uname -m)" = x86_64 ] || fail "only 64-bit Intel and AMD computers are supported, not $(uname -m)."
  command -v curl >/dev/null || fail "curl is needed. Install it and run this again."
  manager="$(package_manager)"
  case "$manager" in
    apt) file=decepticon-console-linux-amd64.deb ;;
    dnf) file=decepticon-console-linux-x86_64.rpm ;;
    pacman) file=decepticon-console-linux-x86_64.pkg.tar.zst ;;
  esac

  # Not local: the trap runs after this function has returned.
  folder="$(mktemp -d)"
  trap 'rm -rf "$folder"' EXIT
  # apt reads packages as its own unprivileged user.
  chmod 755 "$folder"
  echo "Downloading $file"
  curl -fsSL --retry 3 -o "$folder/$file" "$BASE_URL/$file" || fail "could not download $BASE_URL/$file"
  curl -fsSL --retry 3 -o "$folder/SHA256SUMS" "$BASE_URL/SHA256SUMS" || fail "could not download the checksums."
  (cd "$folder" && grep -F "  $file" SHA256SUMS | sha256sum --check --status) || fail "$file does not match its checksum."

  echo "Installing (this may ask for your password)"
  case "$manager" in
    apt)
      as_root apt-get update -qq
      as_root apt-get install -y "$folder/$file"
      ;;
    dnf) as_root dnf install -y "$folder/$file" ;;
    # This script never runs `pacman -Sy`: a partial upgrade can break an Arch system.
    pacman)
      as_root pacman -U --noconfirm "$folder/$file" ||
        fail "pacman could not install it. Update the system with 'sudo pacman -Syu', then try again."
      ;;
  esac

  echo
  echo "Decepticon Console is installed. Open it from your applications menu."
  if ! command -v decepticon >/dev/null && [ ! -x "$HOME/.local/bin/decepticon" ]; then
    echo "It needs Docker and Decepticon: https://github.com/BitterSecurity/Decepticon#install"
  fi
}

main "$@"

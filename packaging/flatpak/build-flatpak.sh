#!/usr/bin/env bash
set -euo pipefail
[[ $# == 3 ]] || { echo 'usage: build-flatpak.sh BINARY VERSION ARCH' >&2; exit 2; }
binary=$(realpath "$1"); version=$2; arch=$3
[[ -x $binary && $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 2
case "$arch" in x86_64|aarch64) ;; *) exit 2 ;; esac
root=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$root/build/flatpak-input" "$root/dist/linux"
install -m755 "$binary" "$root/build/flatpak-input/rustywx"
flatpak-builder --user --force-clean --repo="$root/build/flatpak-repo" \
  "$root/build/flatpak-build" "$root/packaging/flatpak/com.github.kerryhatcher.rustywx.yml"
flatpak build-bundle --arch="$arch" --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo \
  "$root/build/flatpak-repo" "$root/dist/linux/rustywx-$version-$arch.flatpak" com.github.kerryhatcher.rustywx

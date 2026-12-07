#!/usr/bin/env bash
# Build Linux release packages from the already built binary on the target architecture.
set -euo pipefail
[[ $# == 3 ]] || { echo 'usage: build-packages.sh BINARY VERSION ARCH' >&2; exit 2; }
binary=$(realpath "$1"); version=$2; arch=$3
[[ -x $binary && $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 2
case "$arch" in x86_64|aarch64) ;; *) exit 2 ;; esac
root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/dist/linux"; mkdir -p "$out"
stage=$(mktemp -d); trap 'rm -rf "$stage"' EXIT
install -Dm755 "$binary" "$stage/usr/bin/rustywx"
install -Dm644 "$root/packaging/appimage/rustywx.desktop" "$stage/usr/share/applications/rustywx.desktop"
install -Dm644 "$root/app/assets/icon/rustywx.svg" "$stage/usr/share/icons/hicolor/scalable/apps/rustywx.svg"
install -Dm644 "$root/packaging/appimage/com.github.kerryhatcher.rustywx.metainfo.xml" "$stage/usr/share/metainfo/com.github.kerryhatcher.rustywx.metainfo.xml"
install -Dm644 "$root/LICENSE" "$stage/usr/share/doc/rustywx/copyright"
case "$arch" in x86_64) deb_arch=amd64 ;; aarch64) deb_arch=arm64 ;; esac
glibc_version=$(LC_ALL=C readelf --version-info "$binary" | grep -oE 'GLIBC_[0-9]+\.[0-9]+' | sed 's/GLIBC_//' | sort -Vu | tail -n 1)
[[ $glibc_version =~ ^[0-9]+\.[0-9]+$ ]] || { echo 'Could not determine glibc requirement' >&2; exit 1; }
mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: rustywx
Version: $version
Section: science
Priority: optional
Architecture: $deb_arch
Maintainer: RustyWX contributors
Depends: libc6 (>= $glibc_version), libgcc-s1, libx11-6, libxkbcommon0, libwayland-client0, libvulkan1
Homepage: https://github.com/kerryhatcher/rustywx
Description: Live NEXRAD Level II weather radar viewer
 RustyWX displays live Doppler radar, alerts and tropical-cyclone overlays.
CONTROL
dpkg-deb --build --root-owner-group "$stage" "$out/rustywx-$version-$arch.deb"

rpm_dir=$(mktemp -d)
trap 'rm -rf "$stage" "$rpm_dir"' EXIT
mkdir -p "$rpm_dir"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
rpmbuild -bb --target "$arch" --define "_topdir $rpm_dir" \
  --define "package_version $version" --define "source_stage $stage" \
  "$root/packaging/linux/rustywx.spec"
rpm_file="$rpm_dir/RPMS/$arch/rustywx-$version-1.$arch.rpm"
[[ -f $rpm_file ]] || { echo "RPM not found: $rpm_file" >&2; exit 1; }
cp "$rpm_file" "$out/rustywx-$version-$arch.rpm"

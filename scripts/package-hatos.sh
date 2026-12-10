#!/usr/bin/env bash
set -euo pipefail

# Package a native HATOS guest build using the shared repository format tool.
: "${HATOS_SOURCE:?Set HATOS_SOURCE to a HATOS checkout with scripts/rack-pack.py}"
builder=$(realpath "$HATOS_SOURCE/scripts/rack-pack.py")
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
bootstrap_target=x86_64-unknown-linux-musl
build_dir=$(realpath -m "${CARGO_TARGET_DIR:-target}")
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/bin" "$stage/runtime" "$stage/licenses"

# Use one build host for the app and runtime so the libc symbol versions agree.
cargo build --locked --release --target "$target" --target-dir "$build_dir" -p rustywx
rustc --edition 2024 --target "$bootstrap_target" -C opt-level=2 -C strip=symbols \
    scripts/hatos-launch.rs -o "$stage/bin/launch"
install -m 0755 "$build_dir/$target/release/rustywx" "$stage/bin/rustywx"
install -m 0644 LICENSE "$stage/LICENSE"

install_runtime() {
    local name=$1 deb=$2 rpm_name=$3 source license directory
    source=$(ldconfig -p | awk -v name="$name" '$1 == name && /x86-64/ && !found { print $NF; found = 1 }')
    if [[ -z $source ]]; then
        printf 'Missing x86-64 runtime library %s\n' "$name" >&2
        return 1
    fi
    install -m 0755 "$source" "$stage/runtime/$name"
    if command -v dpkg-query >/dev/null && dpkg-query -W "$deb" >/dev/null 2>&1; then
        dpkg-query -W -f='${binary:Package} ${Version} ${source:Package} ${source:Version}\n' "$deb" \
            >> "$stage/runtime-packages.txt"
        install -D -m 0644 "/usr/share/doc/$deb/copyright" "$stage/licenses/$deb/copyright"
    elif command -v rpm >/dev/null; then
        rpm -q --qf '%{NAME} %{VERSION}-%{RELEASE} %{SOURCERPM}\n' "$rpm_name.x86_64" \
            >> "$stage/runtime-packages.txt"
        directory="/usr/share/licenses/$rpm_name"
        for license in "$directory"/*; do
            [[ -f $license ]] || continue
            install -D -m 0644 "$license" "$stage/licenses/$rpm_name/${license##*/}"
        done
        [[ -d "$stage/licenses/$rpm_name" ]]
    else
        printf 'Cannot identify the distribution package for %s\n' "$name" >&2
        return 1
    fi
}

install_runtime ld-linux-x86-64.so.2 libc6 glibc
install_runtime libc.so.6 libc6 glibc
install_runtime libm.so.6 libc6 glibc
install_runtime libgcc_s.so.1 libgcc-s1 libgcc
install_runtime libffi.so.8 libffi8 libffi
install_runtime libwayland-client.so.0 libwayland-client0 libwayland-client
install_runtime libxkbcommon.so.0 libxkbcommon0 libxkbcommon

# Older libxkbcommon needs the include tree even for a compositor-supplied keymap.
install -d "$stage/runtime/xkb"
cp -RL /usr/share/X11/xkb/. "$stage/runtime/xkb/"
if command -v dpkg-query >/dev/null && dpkg-query -W xkb-data >/dev/null 2>&1; then
    dpkg-query -W -f='${binary:Package} ${Version} ${source:Package} ${source:Version}\n' xkb-data \
        >> "$stage/runtime-packages.txt"
    install -D -m 0644 /usr/share/doc/xkb-data/copyright "$stage/licenses/xkb-data/copyright"
else
    rpm -q --qf '%{NAME} %{VERSION}-%{RELEASE} %{SOURCERPM}\n' xkeyboard-config \
        >> "$stage/runtime-packages.txt"
    install -D -m 0644 /usr/share/licenses/xkeyboard-config/COPYING \
        "$stage/licenses/xkeyboard-config/COPYING"
fi
# Refuse a runtime that only resolves on the packaging host.
for elf in "$stage/bin/rustywx" "$stage/runtime/libwayland-client.so.0" "$stage/runtime/libxkbcommon.so.0"; do
    "$stage/runtime/ld-linux-x86-64.so.2" --inhibit-cache --library-path "$stage/runtime" --list "$elf" |
        awk -v prefix="$stage/runtime/" '
            $2 == "=>" && index($3, prefix) != 1 { print "Unbundled runtime dependency: " $0 > "/dev/stderr"; failed = 1 }
            END { exit failed }
        '
done
sort -u -o "$stage/runtime-packages.txt" "$stage/runtime-packages.txt"
install -m 0644 "${HATOS_CA_BUNDLE:-/etc/ssl/certs/ca-certificates.crt}" \
    "$stage/runtime/ca-certificates.crt"
(cd "$stage/runtime" && sha256sum ca-certificates.crt) > "$stage/ca-bundle.sha256"
version=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c '
import json, sys
print(next(package["version"] for package in json.load(sys.stdin)["packages"]
           if package["name"] == sys.argv[1]))
' 'rustywx')
output="${1:-$build_dir/hatos/rustywx-$version.tar.gz}"
python3 "$builder" --id rustywx --version "$version" --base-min 1 --base-max 1 \
    --licenses AGPL-3.0-only --source-revision "$(git rev-parse HEAD)" \
    --wayland RustyWX bin/launch --payload "$stage" --output "$output"
printf 'Package %s\n' "$output"

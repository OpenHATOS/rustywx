# Linux releases

Release-please builds x86-64 and AArch64 archives, signed AppImages, Debian
packages, RPM packages, and Flatpak bundles and attaches them to GitHub Releases.
The existing AppImage signing secrets remain required. Flatpak bundles use the
Freedesktop 24.08 runtime from Flathub; install that remote when prompted.
Install a downloaded package with `sudo apt install ./rustywx-*.deb`,
`sudo dnf install ./rustywx-*.rpm`, or `flatpak install --user ./rustywx-*.flatpak`.
The packages are release assets, not configured apt or dnf repositories, so
updates require downloading a newer release. `cargo binstall rustywx` selects
the matching archive using the crate metadata after the crate is published.

To build locally, first build the release binary, install `dpkg-deb` and `rpmbuild`,
then run `packaging/linux/build-packages.sh target/release/rustywx VERSION ARCH`.
For Flatpak install flatpak-builder and the Freedesktop SDK and Platform 24.08
from Flathub, then run `packaging/flatpak/build-flatpak.sh target/release/rustywx VERSION ARCH`.
ARCH is `x86_64` or `aarch64` and must match the binary and host. Artifacts
are written to `dist/linux`.

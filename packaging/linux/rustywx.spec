Name:           rustywx
Version:        %{package_version}
Release:        1
Summary:        Live NEXRAD Level II weather radar viewer
License:        AGPL-3.0-only
URL:            https://github.com/kerryhatcher/rustywx
Requires:       libX11, libxkbcommon, wayland-libs-client, vulkan-loader

%description
RustyWX is a live NEXRAD Level II weather radar viewer with alerts and
 tropical-cyclone overlays.

%install
mkdir -p "%{buildroot}"
cp -a "%{source_stage}/usr" "%{buildroot}/"

%files
/usr/bin/rustywx
/usr/share/applications/rustywx.desktop
/usr/share/icons/hicolor/scalable/apps/rustywx.svg
/usr/share/metainfo/com.github.kerryhatcher.rustywx.metainfo.xml
%license /usr/share/doc/rustywx/copyright

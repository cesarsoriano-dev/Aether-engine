Name:           aether-engine
Version:        0.1.0
Release:        0
Summary:        Zero-Idle reactive desktop engine and dynamic theme daemon
License:        MIT OR Apache-2.0
Group:          System/GUI/Other
URL:            https://github.com/cesarsoriano-dev/Aether-engine

BuildRequires:  cargo
BuildRequires:  rust >= 1.85
BuildRequires:  pkgconfig
BuildRequires:  qt6-shadertools-devel
BuildRequires:  systemd-rpm-macros

%description
Aether Engine provides an asynchronous Rust daemon (aetherd), native CLI
(aetherctl), modular edition manifests, and an optional Zero-Idle Quickshell
(Qt6/QML) frontend across 11 Wayland and X11 editions.

%package wayland-shell
Summary:        Zero-Idle Quickshell (Qt6/QML) frontend for Wayland editions
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name} = %{version}-%{release}
Requires:       quickshell
Recommends:     qt6-multimedia-imports
Recommends:     ffmpeg
Suggests:       hyprcursor
Suggests:       rsvg-convert

%description wayland-shell
Installs the Quickshell QML shell and aether-shell.service user unit used by
Tier 1 and Tier 2 Wayland editions (Hyprland, Niri, Sway, River, LabWC,
MangoWC). Tier 3 editions do not require this subpackage.

%package hyprland
Summary:        Aether Engine Hyprland edition keybind snippet
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name}-wayland-shell = %{version}-%{release}
Recommends:     hyprland
Recommends:     grim
Recommends:     slurp
Recommends:     wl-clipboard
Suggests:       hyprpicker
Suggests:       hyprcursor

%description hyprland
Isolated Hyprland keybind snippet for Aether Engine (non-destructive).

%package niri
Summary:        Aether Engine Niri edition keybind snippet
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name}-wayland-shell = %{version}-%{release}
Recommends:     niri
Recommends:     grim
Recommends:     slurp
Recommends:     wl-clipboard

%description niri
Isolated Niri KDL keybind snippet for Aether Engine (non-destructive).

%package sway
Summary:        Aether Engine Sway/SwayFX edition keybind snippet
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name}-wayland-shell = %{version}-%{release}
Recommends:     sway
Recommends:     grim
Recommends:     slurp
Recommends:     wl-clipboard

%description sway
Isolated Sway/SwayFX keybind snippet for Aether Engine (non-destructive).

%package river
Summary:        Aether Engine River edition init snippet
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name}-wayland-shell = %{version}-%{release}
Recommends:     river
Recommends:     grim
Recommends:     slurp
Recommends:     wl-clipboard

%description river
Isolated River init snippet for Aether Engine (non-destructive).

%package labwc
Summary:        Aether Engine LabWC edition rc snippet
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name}-wayland-shell = %{version}-%{release}
Recommends:     labwc
Recommends:     grim
Recommends:     slurp
Recommends:     wl-clipboard

%description labwc
Isolated LabWC rc.xml snippet for Aether Engine (non-destructive).

%package mangowc
Summary:        Aether Engine MangoWC edition keybind snippet
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name}-wayland-shell = %{version}-%{release}
Recommends:     grim
Recommends:     slurp
Recommends:     wl-clipboard
Suggests:       mangowc

%description mangowc
Isolated MangoWC keybind snippet for Aether Engine (non-destructive).

%package i3
Summary:        Aether Engine i3 edition keybind snippet (daemon-only)
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name} = %{version}-%{release}
Recommends:     i3
Recommends:     picom
Recommends:     maim
Recommends:     xclip
Suggests:       i3lock-color

%description i3
Isolated i3 keybind snippet for Aether Engine Theme Bridge mode.

%package bspwm
Summary:        Aether Engine bspwm/sxhkd edition keybind snippet (daemon-only)
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name} = %{version}-%{release}
Recommends:     bspwm
Recommends:     sxhkd
Recommends:     picom
Recommends:     maim
Recommends:     xclip

%description bspwm
Isolated bspwm/sxhkd keybind snippet for Aether Engine Theme Bridge mode.

%package openbox
Summary:        Aether Engine Openbox edition rc snippet (daemon-only)
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name} = %{version}-%{release}
Recommends:     openbox
Recommends:     picom
Recommends:     maim
Recommends:     xclip

%description openbox
Isolated Openbox rc.xml snippet for Aether Engine Theme Bridge mode.

%package qtile
Summary:        Aether Engine Qtile edition config snippet (daemon-only)
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name} = %{version}-%{release}
Recommends:     qtile
Recommends:     picom
Recommends:     maim
Recommends:     xclip

%description qtile
Isolated Qtile Python snippet for Aether Engine Theme Bridge mode.

%package awesome
Summary:        Aether Engine AwesomeWM edition Lua snippet (daemon-only)
Group:          System/GUI/Other
BuildArch:      noarch
Requires:       %{name} = %{version}-%{release}
Recommends:     awesome
Recommends:     picom
Recommends:     maim
Recommends:     xclip

%description awesome
Isolated AwesomeWM Lua snippet for Aether Engine Theme Bridge mode.

%build
cargo build --release --locked --workspace

%install
install -Dm755 target/release/aetherd %{buildroot}%{_bindir}/aetherd
install -Dm755 target/release/aetherctl %{buildroot}%{_bindir}/aetherctl
install -Dm644 packaging/desktop/aether-handler.desktop %{buildroot}%{_datadir}/applications/aether-handler.desktop
install -Dm644 systemd/aetherd.service %{buildroot}%{_userunitdir}/aetherd.service
install -Dm644 systemd/aether-shell.service %{buildroot}%{_userunitdir}/aether-shell.service
install -dm755 %{buildroot}%{_datadir}/aether-engine/shell
cp -a shell/. %{buildroot}%{_datadir}/aether-engine/shell/
install -dm755 %{buildroot}%{_datadir}/aether-engine/editions
cp -a editions/. %{buildroot}%{_datadir}/aether-engine/editions/
install -dm755 %{buildroot}%{_datadir}/aether-engine/systemd
for snippet in \
    hyprland-aether-binds.conf \
    niri-aether-binds.kdl \
    sway-aether-binds.conf \
    river-aether-init-snippet.sh \
    labwc-aether-rc-snippet.xml \
    mangowc-aether-binds.conf \
    i3-aether-binds.conf \
    bspwm-sxhkd-aether-binds \
    openbox-aether-rc-snippet.xml \
    qtile-aether-snippet.py \
    awesome-aether-rc-snippet.lua; do
    install -Dm644 "systemd/${snippet}" "%{buildroot}%{_datadir}/aether-engine/systemd/${snippet}"
done

%post
%systemd_user_post aetherd.service

%preun
%systemd_user_preun aetherd.service

%postun
%systemd_user_postun aetherd.service

%post wayland-shell
%systemd_user_post aether-shell.service

%preun wayland-shell
%systemd_user_preun aether-shell.service

%postun wayland-shell
%systemd_user_postun aether-shell.service

%files
%license LICENSE-MIT LICENSE-APACHE
%{_bindir}/aetherd
%{_bindir}/aetherctl
%{_datadir}/applications/aether-handler.desktop
%{_userunitdir}/aetherd.service
%dir %{_datadir}/aether-engine
%{_datadir}/aether-engine/editions/
%dir %{_datadir}/aether-engine/systemd

%files wayland-shell
%{_userunitdir}/aether-shell.service
%{_datadir}/aether-engine/shell/

%files hyprland
%{_datadir}/aether-engine/systemd/hyprland-aether-binds.conf

%files niri
%{_datadir}/aether-engine/systemd/niri-aether-binds.kdl

%files sway
%{_datadir}/aether-engine/systemd/sway-aether-binds.conf

%files river
%{_datadir}/aether-engine/systemd/river-aether-init-snippet.sh

%files labwc
%{_datadir}/aether-engine/systemd/labwc-aether-rc-snippet.xml

%files mangowc
%{_datadir}/aether-engine/systemd/mangowc-aether-binds.conf

%files i3
%{_datadir}/aether-engine/systemd/i3-aether-binds.conf

%files bspwm
%{_datadir}/aether-engine/systemd/bspwm-sxhkd-aether-binds

%files openbox
%{_datadir}/aether-engine/systemd/openbox-aether-rc-snippet.xml

%files qtile
%{_datadir}/aether-engine/systemd/qtile-aether-snippet.py

%files awesome
%{_datadir}/aether-engine/systemd/awesome-aether-rc-snippet.lua

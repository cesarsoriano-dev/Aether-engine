Name:           aether-engine
Version:        0.1.0
Release:        0
Summary:        Zero-Idle Wayland reactive desktop engine and dynamic theme daemon
License:        MIT OR Apache-2.0
Group:          System/GUI/Other
URL:            https://github.com/cesarsoriano-dev/aether-engine

BuildRequires:  cargo
BuildRequires:  rust >= 1.85
BuildRequires:  qt6-shadertools-devel
Requires:       quickshell
Recommends:     qt6-multimedia-imports
Recommends:     ffmpeg
Suggests:       hyprcursor
Suggests:       rsvg-convert

%description
Aether Engine v2.1 provides an asynchronous Rust daemon (aetherd), native CLI
(aetherctl), and Zero-Idle Quickshell (Qt6/QML) frontend for Hyprland and Niri.

%build
cargo build --release --locked --workspace

%install
install -Dm755 target/release/aetherd %{buildroot}%{_bindir}/aetherd
install -Dm755 target/release/aetherctl %{buildroot}%{_bindir}/aetherctl
install -Dm644 packaging/desktop/aether-handler.desktop %{buildroot}%{_datadir}/applications/aether-handler.desktop

%files
%{_bindir}/aetherd
%{_bindir}/aetherctl
%{_datadir}/applications/aether-handler.desktop

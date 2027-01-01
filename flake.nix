{
  description = "Aether Engine — Zero-Idle Wayland reactive desktop engine and dynamic theme daemon (Rust + Quickshell)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
      mkAetherPackage = pkgs:
        pkgs.rustPlatform.buildRustPackage {
          pname = "aether-engine";
          version = "0.1.0";
          src = pkgs.lib.cleanSource self;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = [
            pkgs.pkg-config
          ];

          doCheck = true;

          postInstall = ''
            install -Dm644 packaging/desktop/aether-handler.desktop \
              "$out/share/applications/aether-handler.desktop"
            install -dm755 "$out/share/aether-engine/shell"
            cp -r shell/. "$out/share/aether-engine/shell/"
            install -dm755 "$out/share/aether-engine/editions"
            cp -r editions/. "$out/share/aether-engine/editions/"
            install -dm755 "$out/lib/systemd/user"
            substitute systemd/aetherd.service \
              "$out/lib/systemd/user/aetherd.service" \
              --replace-fail "/usr/bin/aetherd" "$out/bin/aetherd" \
              --replace-fail "/usr/bin/aetherctl" "$out/bin/aetherctl"
            substitute systemd/aether-shell.service \
              "$out/lib/systemd/user/aether-shell.service" \
              --replace-fail "/usr/share/aether-engine/shell" "$out/share/aether-engine/shell"
            install -dm755 "$out/share/aether-engine/systemd"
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
              install -Dm644 "systemd/$snippet" \
                "$out/share/aether-engine/systemd/$snippet"
            done
          '';

          meta = with pkgs.lib; {
            description = "Zero-Idle reactive desktop engine and dynamic theme daemon (Rust + Quickshell)";
            homepage = "https://github.com/cesarsoriano-dev/Aether-engine";
            license = with licenses; [ mit asl20 ];
            platforms = platforms.linux;
            mainProgram = "aetherctl";
          };
        };
    in
    {
      overlays.default = final: _prev: {
        aether-engine = mkAetherPackage final;
      };

      packages = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          aether-engine = mkAetherPackage pkgs;
        in
        {
          inherit aether-engine;
          default = aether-engine;
        }
      );

      apps = forAllSystems (system:
        let
          pkg = self.packages.${system}.aether-engine;
        in
        {
          aetherctl = {
            type = "app";
            program = "${pkg}/bin/aetherctl";
          };
          aetherd = {
            type = "app";
            program = "${pkg}/bin/aetherd";
          };
          default = {
            type = "app";
            program = "${pkg}/bin/aetherctl";
          };
        }
      );

      devShells = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              cargo
              rustc
              rustfmt
              clippy
              cargo-nextest
              pkg-config
              kdePackages.qtdeclarative
              kdePackages.qtshadertools
              kdePackages.qtmultimedia
              ffmpeg-headless
              imagemagick
              jq
            ];
          };
        }
      );

      checks = forAllSystems (system: {
        aether-engine = self.packages.${system}.aether-engine;
      });

      homeManagerModules = {
        aether-engine = { lib, pkgs, ... }: {
          imports = [ ./packaging/nixos/home-manager-module.nix ];
          services.aether-engine.package =
            lib.mkDefault self.packages.${pkgs.stdenv.hostPlatform.system}.aether-engine;
          programs.aether-engine.package =
            lib.mkDefault self.packages.${pkgs.stdenv.hostPlatform.system}.aether-engine;
        };
        default = self.homeManagerModules.aether-engine;
      };
    };
}

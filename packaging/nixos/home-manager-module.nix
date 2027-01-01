{ config, lib, pkgs, ... }:

let
  svcCfg = config.services.aether-engine;
  progCfg = config.programs.aether-engine;
  enabled = progCfg.enable || svcCfg.enable;
  pkg = if progCfg.enable then progCfg.package else svcCfg.package;
  enableVideo =
    if progCfg.enable then progCfg.enableVideoWallpapers else svcCfg.enableVideoWallpapers;

  supportedEditions = [
    "hyprland"
    "niri"
    "sway"
    "river"
    "labwc"
    "mangowc"
    "i3"
    "bspwm"
    "openbox"
    "qtile"
    "awesome"
  ];

  waylandShellEditions = [
    "hyprland"
    "niri"
    "sway"
    "river"
    "labwc"
    "mangowc"
  ];

  isWaylandShellEdition = lib.elem progCfg.edition waylandShellEditions;
in
{
  options.services.aether-engine = {
    enable = lib.mkEnableOption "Aether Engine Zero-Idle desktop daemon";
    package = lib.mkOption {
      type = lib.types.package;
      description = "Package providing aetherd, aetherctl, editions/, and shell/ assets.";
    };
    enableVideoWallpapers = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install optional Qt6 Multimedia (kdePackages.qtmultimedia) and ffmpeg for VP9 WebM live wallpapers on Wayland editions.";
    };
  };

  options.programs.aether-engine = {
    enable = lib.mkEnableOption "Aether Engine declarative edition configuration";
    package = lib.mkOption {
      type = lib.types.package;
      description = "Package providing aetherd, aetherctl, editions/, and shell/ assets.";
    };
    edition = lib.mkOption {
      type = lib.types.enum supportedEditions;
      default = "hyprland";
      description = "Target Aether Engine edition. Tier 1 and Tier 2 Wayland editions enable aether-shell.service; Tier 3 editions enable only aetherd.service.";
    };
    enableBootCursorHydration = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Enable deterministic BootHydrationPlan cursor restoration at daemon startup (Prompt 002). Sets AETHER_BOOT_CURSOR_HYDRATION for aetherd.";
    };
    enableVideoWallpapers = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install optional Qt6 Multimedia (kdePackages.qtmultimedia) and ffmpeg for VP9 WebM live wallpapers on Tier 1 and Tier 2 Wayland editions.";
    };
    quickshellPackage = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = pkgs.quickshell or null;
      description = "Quickshell package executed by aether-shell.service on Tier 1 and Tier 2 Wayland editions.";
    };
  };

  config = lib.mkIf enabled {
    assertions = [
      {
        assertion = !isWaylandShellEdition || progCfg.quickshellPackage != null;
        message = "programs.aether-engine.quickshellPackage must be set when using Wayland shell edition '${progCfg.edition}'.";
      }
    ];

    home.packages = [ pkg ]
      ++ lib.optionals (isWaylandShellEdition && progCfg.quickshellPackage != null) [
        progCfg.quickshellPackage
      ]
      ++ lib.optionals (isWaylandShellEdition && enableVideo) [
        pkgs.kdePackages.qtmultimedia
        pkgs.ffmpeg-headless
      ];

    systemd.user.services.aetherd = {
      Unit = {
        Description = "Aether Engine v2.1 Zero-Idle Theme & Shell Daemon";
        Documentation = "https://github.com/cesarsoriano-dev/Aether-engine";
        After = [ "graphical-session.target" ];
        PartOf = [ "graphical-session.target" ];
      };
      Service = {
        Type = "notify";
        ExecStart = "${pkg}/bin/aetherd";
        ExecStartPost = "-${pkg}/bin/aetherctl sound play startup";
        ExecStop = "-${pkg}/bin/aetherctl sound play shutdown";
        Restart = "on-failure";
        RestartSec = 2;
        WatchdogSec = 15;
        Environment = [
          "RUST_LOG=info"
          "AETHER_EDITION=${progCfg.edition}"
          "AETHER_BOOT_CURSOR_HYDRATION=${if progCfg.enableBootCursorHydration then "1" else "0"}"
        ];
      };
      Install = {
        WantedBy = [ "graphical-session.target" ];
      };
    };

    systemd.user.services.aether-shell = lib.mkIf isWaylandShellEdition {
      Unit = {
        Description = "Aether Engine v2.1 Zero-Idle Quickshell Frontend";
        Documentation = "https://github.com/cesarsoriano-dev/Aether-engine";
        PartOf = [ "graphical-session.target" ];
        BindsTo = [ "aetherd.service" ];
        After = [ "aetherd.service" "graphical-session.target" ];
      };
      Service = {
        Type = "simple";
        ExecStart = "${lib.getExe progCfg.quickshellPackage} -p ${pkg}/share/aether-engine/shell/shell.qml";
        Restart = "on-failure";
        RestartSec = 2;
      };
      Install = {
        WantedBy = [ "graphical-session.target" ];
      };
    };
  };
}

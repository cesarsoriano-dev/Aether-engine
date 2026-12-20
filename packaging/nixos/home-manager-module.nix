{ config, lib, pkgs, ... }:

let
  cfg = config.services.aether-engine;
in
{
  options.services.aether-engine = {
    enable = lib.mkEnableOption "Aether Engine v2.1 Zero-Idle Wayland daemon";
    package = lib.mkOption {
      type = lib.types.package;
      description = "Package providing aetherd and aetherctl binaries.";
    };
    enableVideoWallpapers = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install optional Qt6 Multimedia (kdePackages.qtmultimedia) and ffmpeg for patent-free VP9 WebM live wallpapers.";
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ]
      ++ lib.optionals cfg.enableVideoWallpapers [
        pkgs.kdePackages.qtmultimedia
        pkgs.ffmpeg-headless
      ];

    systemd.user.services.aetherd = {
      Unit = {
        Description = "Aether Engine v2.1 Zero-Idle Theme & Shell Daemon";
        After = [ "graphical-session.target" ];
        PartOf = [ "graphical-session.target" ];
      };
      Service = {
        Type = "notify";
        ExecStart = "${cfg.package}/bin/aetherd";
        Restart = "on-failure";
        WatchdogSec = 30;
      };
      Install = {
        WantedBy = [ "graphical-session.target" ];
      };
    };
  };
}

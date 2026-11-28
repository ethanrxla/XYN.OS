# Desktop foundation (ADR 006): KDE Plasma on Wayland as the initial base for the integrated Music shell.
# There is one Music environment; this module does not add modes or a separate DAW launcher.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.xyn.desktop;
in
{
  options.xyn.desktop = {
    enable = lib.mkEnableOption "the KDE Plasma desktop foundation" // {
      default = true;
    };
    autoLogin = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Log the primary user straight into the studio session (test guests only).";
    };
  };

  config = lib.mkIf cfg.enable {
    services.displayManager.sddm = {
      enable = true;
      wayland.enable = true;
    };
    services.desktopManager.plasma6.enable = true;

    services.displayManager.autoLogin = lib.mkIf cfg.autoLogin {
      enable = true;
      inherit (config.xyn.base) user;
    };

    # Supporting tools that serve music work (graph view, levels, diagnostics). No general-purpose bundles.
    environment.systemPackages = with pkgs; [
      qpwgraph
      pavucontrol
      helvum
    ];
  };
}

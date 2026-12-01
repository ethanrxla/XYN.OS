# Xyn programs from the pinned Rust workspace (ADR 005, docs/13): the `xyn` CLI and REPL, the
# `xyn-tui` mixer and editors, render, fixture and trace tools, and the MCP bridge.
# Test guests can also run the silent preview control service, which serves the real project
# model and history with no audio engine, so the clients work before an engine adapter exists.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.xyn.apps;
  inherit (pkgs.callPackage ../../rust.nix { }) workspace;
in
{
  options.xyn.apps = {
    enable = lib.mkEnableOption "the Xyn command-line and terminal programs" // {
      default = true;
    };
    previewService = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Start the silent preview control service in every user session, on the socket `xyn` and
        `xyn-tui` use, with projects in ~/XynOS/Projects. Test guests only: it makes no sound,
        records nothing and loads no plugins. Replace it with the real daemon when one exists.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ workspace ];

    systemd.user.services.xyn-control-preview = lib.mkIf cfg.previewService {
      description = "XynOS control service (silent preview, no audio engine)";
      wantedBy = [ "default.target" ];
      serviceConfig = {
        ExecStart = "${workspace}/bin/xyn-control-preview";
        # systemd removes the directory when the service stops, so no socket outlives it.
        RuntimeDirectory = "xyn";
        RuntimeDirectoryMode = "0700";
        Restart = "on-failure";
      };
    };
  };
}

# Native desktop profile (Ryzen 7 9700X / RTX 5070, docs/01-product.md).
# NOT deployable yet: replace ./hardware-configuration.nix with the output of
# `nixos-generate-config` on the dedicated XynOS SSD, after a backup and explicit human approval.
{ lib, ... }:
{
  imports = [ ./hardware-configuration.nix ];

  networking.hostName = "xyn-desktop";

  # Password is set at install time (`nixos-install` / `passwd`), never committed.
  users.mutableUsers = true;

  boot.loader.systemd-boot.enable = true;
  boot.loader.efi.canTouchEfiVariables = false;

  # RTX 50-series (Blackwell) needs the open kernel module. Unfree driver allowed by name only.
  services.xserver.videoDrivers = [ "nvidia" ];
  hardware.graphics.enable = true;
  hardware.nvidia = {
    open = true;
    modesetting.enable = true;
  };
  nixpkgs.config.allowUnfreePredicate =
    pkg:
    builtins.elem (lib.getName pkg) [
      "nvidia-x11"
      "nvidia-settings"
    ];

  # Native timing work starts conservative; lower only with measured loopback results (T16).
  xyn.audio.quantum = 128;
}

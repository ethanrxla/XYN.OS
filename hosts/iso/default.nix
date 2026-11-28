# Live ISO. Build: `nix build .#nixosConfigurations.xyn-iso.config.system.build.isoImage`
# Live-only for now: the bundled Calamares installer writes a stock NixOS configuration, not XynOS.
# Don't install from it. A XynOS install profile (imports sharedModules plus generated hardware,
# boot and user settings) is installer work for T20; until then deploy guests from the flake.
{ lib, modulesPath, ... }:
{
  imports = [ (modulesPath + "/installer/cd-dvd/installation-cd-graphical-calamares-plasma6.nix") ];

  networking.hostName = "xyn-live";

  image.baseName = lib.mkForce "xynos-live";

  # The installer profile defines its own `nixos` live user and display manager settings.
  xyn.desktop.enable = lib.mkForce false;
  users.mutableUsers = lib.mkForce true;
  services.openssh.enable = lib.mkForce false;
}

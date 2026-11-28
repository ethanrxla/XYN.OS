# Installer / live ISO. Build: `nix build .#nixosConfigurations.xyn-iso.config.system.build.isoImage`
# Installs only to the disk the human selects (T20). Never run against a physical disk without approval.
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

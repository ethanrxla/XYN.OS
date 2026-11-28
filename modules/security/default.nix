# Trust boundaries (docs/09-security-licensing.md): key-only SSH, no root login, no public listeners.
{ lib, ... }:
{
  services.openssh = {
    enable = lib.mkDefault true;
    openFirewall = lib.mkDefault true;
    settings = {
      PasswordAuthentication = false;
      KbdInteractiveAuthentication = false;
      PermitRootLogin = "no";
    };
  };

  networking.firewall.enable = true;

  # sudo asks for the user's password; no blanket NOPASSWD grants.
  security.sudo.wheelNeedsPassword = true;
}

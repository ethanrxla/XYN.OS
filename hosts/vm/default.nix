# Generic x86_64 test guest (VirtualBox, VMware or QEMU). Disposable: the Git repo is authoritative.
{ lib, modulesPath, ... }:
{
  imports = [ (modulesPath + "/profiles/qemu-guest.nix") ];

  networking.hostName = "xyn-vm";

  boot.loader.systemd-boot.enable = true;
  boot.loader.efi.canTouchEfiVariables = false;

  # Matches the label the installer runbook creates on the guest disk.
  fileSystems."/" = {
    device = "/dev/disk/by-label/nixos";
    fsType = "ext4";
  };
  fileSystems."/boot" = {
    device = "/dev/disk/by-label/boot";
    fsType = "vfat";
    options = [ "umask=0077" ];
  };

  virtualisation.virtualbox.guest.enable = lib.mkDefault true;
  virtualisation.vmware.guest.enable = lib.mkDefault true;

  xyn.desktop.autoLogin = true;

  # Test guests only: a known console password so the VM is usable before SSH keys are added.
  # SSH stays key-only (modules/security). Change it after first boot with `passwd`.
  users.users.developer.initialPassword = "xyn";

  # `nix build .#nixosConfigurations.xyn-vm.config.system.build.vm` (QEMU runner) settings.
  virtualisation.vmVariant = {
    virtualisation = {
      memorySize = 4096;
      cores = 4;
      diskSize = 8192;
      qemu.options = [
        "-audiodev none,id=snd0"
        "-device intel-hda"
        "-device hda-duplex,audiodev=snd0"
      ];
    };
  };
}

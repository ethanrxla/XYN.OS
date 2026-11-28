# SSH public keys trusted on the disposable test guests only (xyn-vm, xyn-vbox). Never imported by
# the ISO or desktop hosts. Public keys only: add one line per developer machine, remove it to revoke.
{
  xyn.base.authorizedKeys = [
    # Ethan's PC (WSL2), used by scripts/deploy-vm.
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFyNjb8Wob5mfAJxuLV8vp72480b1g23i7fkKyZJWudK rxla-pc-1 claude agent"
  ];
}

# Runbook: build in WSL2, test in VirtualBox (Windows 11)

This is for you to run on your PC. Nothing here touches your partitions, Windows settings beyond
what each step says, or Pop!_OS. Steps marked **(installs)** change your machine; skip any you
don't want.

WSL2 is the build host. VirtualBox runs the actual XynOS guest. WSL is never the test OS (it uses
Microsoft's kernel and no real audio path).

## 1. WSL2 build host (once)

1. **(installs)** In PowerShell: `wsl --install -d Ubuntu-24.04`, then reboot if asked.
2. **(installs)** In the Ubuntu shell, install Nix (multi-user):
   ```
   sh <(curl -L https://nixos.org/nix/install) --daemon
   ```
3. Enable flakes:
   ```
   mkdir -p ~/.config/nix && echo 'experimental-features = nix-command flakes' >> ~/.config/nix/nix.conf
   ```
4. Clone onto the Linux filesystem (not `/mnt/c`, which is slow):
   ```
   mkdir -p ~/projects && cd ~/projects && git clone https://github.com/ethanrxla/XYN.OS xynos && cd xynos
   ```
5. Enter the dev shell and run the fast gate:
   ```
   nix develop
   scripts/check
   ```
   Expect `all checks passed!` then `check: ok`.

### Optional: VM audio test inside WSL

Windows 11 exposes KVM to WSL2 by default. If `ls -l /dev/kvm` shows the device:
```
scripts/test-vm
```
This boots a headless XynOS VM, plays a generated 1 kHz sine through PipeWire, captures it and
checks it isn't silent, and checks `pw-jack` sees the graph. Without `/dev/kvm` Nix refuses to run it.

## 2. Build the VirtualBox appliance

In WSL, from the repo:
```
scripts/build-vbox
mkdir -p /mnt/c/XynOS && cp -L result-vbox/*.ova /mnt/c/XynOS/
```
The first build downloads several GB from cache.nixos.org and takes a while.

## 3. Import and configure in VirtualBox

1. **(installs)** VirtualBox 7.1 or newer.
2. File → Import Appliance → `C:\XynOS\xynos*.ova`. Keep the defaults (8 GB RAM, 6 vCPU).
3. Settings → Audio: Host Audio Driver **Windows Audio Session (WASAPI)**, Controller **Intel HD Audio**,
   tick **Enable Audio Output** and **Enable Audio Input**.
4. Optional shared folder for your own test audio: Settings → Shared Folders → add
   `C:\XynOS\audio`, name `audio`, tick **Auto-mount**. It appears in the guest at `/media/sf_audio`.
5. Optional SSH from Windows: Settings → Network → Adapter 1 (NAT) → Port Forwarding → host
   `127.0.0.1:2222` → guest `22`. SSH is key-only. Keys trusted on the test guests live in
   `hosts/test-guest-keys.nix`; add yours there (public key only) and rebuild the OVA, or deploy to the
   running guest with `scripts/deploy-vm`.

If the VirtualBox status bar shows a green turtle, VirtualBox is running on top of Hyper-V (needed by
WSL2). That is expected and slower; it's fine for functional tests, not for timing.

## 4. First boot checks (T01 / D02)

The guest logs in to Plasma automatically as `developer` (console password `xyn`; change it with
`passwd`). Open Konsole and run:

| Check | Command | Pass if |
|---|---|---|
| Services up | `systemctl --user status pipewire wireplumber pipewire-pulse` | all `active (running)` |
| One audio daemon | `pgrep -a pulseaudio` | prints nothing |
| Graph | `wpctl status` | an output device under Sinks |
| Clock | `pw-metadata -n settings` | `clock.rate` 48000. Quantum shows 1024: PipeWire raises it on purpose inside any VM. Native hardware uses 128. |
| Sound | `speaker-test -c 2 -t sine -l 1` | you hear a tone on both sides |
| JACK view | `pw-jack jack_lsp` | lists system playback ports |
| Your audio | `pw-play /media/sf_audio/<file>.wav` | plays cleanly |
| Patchbay | open **qpwgraph** | the graph shows the playing stream |

### Xyn programs (silent preview)

Test guests install the Xyn programs and start `xyn-control-preview`, a control service with the
real project model, undo history and project files but **no audio engine**: edits and transport
work, nothing plays, recording is refused and no plugin is loaded. It is replaced by the real
daemon once an engine adapter exists. Projects are saved in `~/XynOS/Projects`.

| Check | Command | Pass if |
|---|---|---|
| Service up | `systemctl --user status xyn-control-preview` | `active (running)` |
| CLI | `xyn call project.get` | prints a project at revision 0 or later |
| Mixer and editors | `xyn-tui` | opens; `?` shows the keys, `q` quits |
| REPL | `xyn` | opens a prompt; `:help` lists the routes |

### Updating an imported VM in place

An imported `XynOS` VM can update itself from the repository without a new OVA. Take a
VirtualBox snapshot first, then in the guest:

```sh
sudo nixos-rebuild boot --flake github:ethanrxla/XYN.OS/<commit>#xyn-vbox
```

and restart. The previous build stays in the boot menu. Images built before git was added to the
base system lack `git`, which the flake's musnix input needs; on those, run the same command
inside `nix shell nixpkgs#git --command ...` once. From the same build on, the `vbox` PAM service
lets `VBoxManage guestcontrol XynOS run --username developer ...` run commands in the guest.

## 5. Report back

Paste into the thread, or into `docs/status.md` on a branch:

- commit hash (`git rev-parse --short HEAD`), VirtualBox version, Windows build
- each check above: pass / fail, with the command output for any fail
- anything audible: clicks, dropouts, distortion

Only results you actually observed go in `docs/status.md`.

## Rolling back

The guest is disposable: delete the VM in VirtualBox and re-import the `.ova`. In WSL,
`git checkout <old-commit> && scripts/build-vbox` rebuilds any earlier version.

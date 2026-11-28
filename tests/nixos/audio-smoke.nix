# D02/D03 audio smoke test: boots the XynOS audio stack headless and checks that
# PipeWire runs with the Xyn clock settings, that audio actually flows through a
# graph node, and that JACK clients see the same graph via pw-jack.
#
# Run: nix build .#checks.x86_64-linux.audio-smoke -L
# Needs KVM for reasonable speed; without it QEMU falls back to TCG (slow but works).
{
  pkgs,
  sharedModules,
  fixtures,
}:
pkgs.testers.runNixOSTest {
  name = "xyn-audio-smoke";

  # musnix adds a nixpkgs overlay, so the node needs its own pkgs instance.
  node.pkgsReadOnly = false;

  nodes.machine = {
    imports = sharedModules;

    xyn.desktop.enable = false;
    xyn.audio.realtimeKernel = false;

    users.users.developer = {
      uid = 1000;
      initialPassword = "test";
      # Start the user's systemd manager (and so PipeWire) at boot without a login.
      linger = true;
    };

    # A null sink gives the graph a real node to play into and capture from,
    # without depending on emulated sound hardware.
    services.pipewire.extraConfig.pipewire."91-xyn-test-sink"."context.objects" = [
      {
        factory = "adapter";
        args = {
          "factory.name" = "support.null-audio-sink";
          "node.name" = "xyn-test-sink";
          "node.description" = "Xyn test sink";
          "media.class" = "Audio/Sink";
          "audio.position" = "FL,FR";
          "monitor.channel-volumes" = true;
        };
      }
    ];

    environment.systemPackages = [ pkgs.procps ];
    virtualisation.memorySize = 2048;
  };

  testScript = ''
    import re

    FIX = "${fixtures}"

    def as_dev(cmd):
        return machine.succeed(
            "runuser -u developer -- env XDG_RUNTIME_DIR=/run/user/1000 sh -c "
            + "'" + cmd + "'"
        )

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("pipewire.service", "developer")
    machine.wait_for_unit("wireplumber.service", "developer")
    machine.wait_for_unit("pipewire-pulse.socket", "developer")

    with subtest("no PulseAudio daemon"):
        machine.fail("pgrep -x pulseaudio")

    with subtest("rtkit available for realtime scheduling"):
        machine.wait_for_unit("rtkit-daemon.service")

    with subtest("Xyn clock settings applied"):
        settings = as_dev("pw-metadata -n settings")
        print(settings)
        assert "clock.rate" in settings
        assert "48000" in settings, "default rate is not 48000"
        conf = as_dev("pw-config -n pipewire.conf merge context.properties")
        print(conf)
        assert re.search(r'"default\.clock\.quantum"\s*:\s*128', conf), "quantum is not 128"
        assert re.search(r'"default\.clock\.min-quantum"\s*:\s*32', conf), "min-quantum is not 32"

    with subtest("test sink is in the graph"):
        machine.wait_until_succeeds(
            "runuser -u developer -- env XDG_RUNTIME_DIR=/run/user/1000 "
            + "pw-cli ls Node | grep -q xyn-test-sink",
            timeout=60,
        )

    with subtest("audio flows: play a 1 kHz sine and capture it from the sink monitor"):
        as_dev(
            "timeout 6 pw-record --target xyn-test-sink "
            + "-P stream.capture.sink=true --rate 48000 --channels 2 /tmp/cap.wav "
            + "> /tmp/rec.log 2>&1 & sleep 1; "
            + "pw-play --target xyn-test-sink " + FIX + "/sine-1k-18dbfs-5s.wav; wait"
        )
        stat = as_dev("sox /tmp/cap.wav -n stat 2>&1")
        print(stat)
        m = re.search(r"RMS\s+amplitude:\s+([0-9.eE+-]+)", stat)
        assert m is not None, "sox stat printed no RMS amplitude"
        rms = float(m.group(1))
        # -18 dBFS sine has RMS ~0.089; allow wide margin for resampling/volume.
        assert rms > 0.01, f"captured audio is silent (RMS {rms})"

    with subtest("JACK clients see the PipeWire graph"):
        ports = as_dev("pw-jack jack_lsp")
        print(ports)
        assert "xyn-test-sink" in ports, "pw-jack does not list the test sink"
  '';
}

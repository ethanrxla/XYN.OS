# Audio foundation (ADR 002, ADR 003, docs/05-audio.md).
# PipeWire + WirePlumber own the device graph; ALSA, PulseAudio and JACK clients go through PipeWire.
# No independent PulseAudio or JACK daemon is started. JACK clients (e.g. a Sushi spike) run under the
# `pw-jack` wrapper; the global `services.pipewire.jack` switch is deprecated upstream (LD_LIBRARY_PATH).
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.xyn.audio;
in
{
  options.xyn.audio = {
    enable = lib.mkEnableOption "the XynOS audio foundation" // {
      default = true;
    };
    sampleRate = lib.mkOption {
      type = lib.types.ints.positive;
      default = 48000;
      description = "Default graph sample rate. 48 kHz per docs/05-audio.md; no surprise rate switches.";
    };
    allowedRates = lib.mkOption {
      type = lib.types.listOf lib.types.ints.positive;
      default = [
        44100
        48000
        96000
      ];
      description = "Rates PipeWire may switch the device to when a stream requests them.";
    };
    quantum = lib.mkOption {
      type = lib.types.ints.positive;
      default = 128;
      description = ''
        Default buffer size in samples. 128 @ 48 kHz = 2.667 ms per buffer.
        A safe baseline (AUD-01); lower values belong to a measured native profile, not the VM.
      '';
    };
    minQuantum = lib.mkOption {
      type = lib.types.ints.positive;
      default = 32;
      description = "Smallest buffer a client may request (32 = the documented stretch target).";
    };
    maxQuantum = lib.mkOption {
      type = lib.types.ints.positive;
      default = 1024;
      description = "Largest buffer a client may request (Master preset upper bound).";
    };
    realtimeKernel = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Build and boot musnix's PREEMPT_RT kernel. Off by default: it is compiled from source
        (no binary cache) and only meaningful on a native profile with measured results.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = cfg.minQuantum <= cfg.quantum && cfg.quantum <= cfg.maxQuantum;
        message = "xyn.audio: require minQuantum <= quantum <= maxQuantum.";
      }
      {
        assertion = builtins.elem cfg.sampleRate cfg.allowedRates;
        message = "xyn.audio: sampleRate must be one of allowedRates.";
      }
    ];

    # Realtime limits, audio group and RT-friendly sysctls from musnix.
    musnix = {
      enable = true;
      kernel.realtime = cfg.realtimeKernel;
      rtcqs.enable = true;
    };

    # Diagnostics used by the runbooks and tests (pw-top, pw-dump, wpctl, pw-jack, aplay, sox).
    environment.systemPackages = with pkgs; [
      alsa-utils
      pipewire
      pipewire.jack # provides `pw-jack`
      wireplumber
      jack-example-tools # jack_lsp, jack_iodelay (latency measurement, docs/05-audio.md)
      sox
    ];

    security.rtkit.enable = true;
    services.pulseaudio.enable = false;

    services.pipewire = {
      enable = true;
      alsa.enable = true;
      alsa.support32Bit = true;
      pulse.enable = true;
      wireplumber.enable = true;

      extraConfig.pipewire."90-xyn-clock" = {
        "context.properties" = {
          "default.clock.rate" = cfg.sampleRate;
          "default.clock.allowed-rates" = cfg.allowedRates;
          "default.clock.quantum" = cfg.quantum;
          "default.clock.min-quantum" = cfg.minQuantum;
          "default.clock.max-quantum" = cfg.maxQuantum;
        };
      };
    };
  };
}

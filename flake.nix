{
  description = "XynOS: a NixOS-based digital audio operating system (music-only v1)";

  inputs = {
    # Pinned NixOS stable channel (ADR 016). Bump only in an isolated update PR.
    # The channel tarball is lockable (flake.lock records the immutable release URL + hash)
    # and is served from the NixOS CDN, so no GitHub API access is needed to update it.
    nixpkgs.url = "https://channels.nixos.org/nixos-26.11/nixexprs.tar.xz";

    # Realtime audio configuration (ADR 002). Imported, not forked.
    musnix = {
      url = "git+https://github.com/musnix/musnix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      musnix,
      ...
    }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (nixpkgs) lib;

      # Every XynOS host shares this module set; hosts only add hardware/boot specifics.
      sharedModules = [
        musnix.nixosModules.musnix
        self.nixosModules.default
      ];

      mkHost =
        hostModule:
        lib.nixosSystem {
          inherit system;
          modules = sharedModules ++ [ hostModule ];
        };
    in
    {
      nixosModules = {
        default = ./modules;
        base = ./modules/base;
        audio = ./modules/audio;
        desktop = ./modules/desktop;
        security = ./modules/security;
      };

      nixosConfigurations = {
        # Generic x86_64 guest (VMware/VirtualBox/QEMU). `config.system.build.vm` gives a QEMU runner.
        xyn-vm = mkHost ./hosts/vm;
        # VirtualBox appliance: `config.system.build.virtualBoxOVA`.
        xyn-vbox = mkHost ./hosts/vbox;
        # Installer ISO: `config.system.build.isoImage`.
        xyn-iso = mkHost ./hosts/iso;
        # Native desktop profile. Placeholder hardware config; not for deployment yet (AGENTS rule 1).
        xyn-desktop = mkHost ./hosts/desktop;
      };

      packages.${system} = {
        fixtures = pkgs.callPackage ./tests/fixtures { };
        default = self.nixosConfigurations.xyn-vm.config.system.build.toplevel;
      };

      checks.${system} = {
        lint =
          pkgs.runCommand "xyn-lint"
            {
              nativeBuildInputs = [
                pkgs.nixfmt
                pkgs.statix
                pkgs.deadnix
                pkgs.shellcheck
              ];
            }
            ''
              cd ${self}
              nixfmt --check $(find . -name '*.nix' -not -path './.git/*')
              statix check .
              shellcheck scripts/*
              deadnix --fail .
              touch $out
            '';
        fixtures = self.packages.${system}.fixtures;
        # Boots a headless XynOS guest and checks the PipeWire/JACK audio path (D02). Needs KVM to be fast.
        audio-smoke = import ./tests/nixos/audio-smoke.nix {
          inherit pkgs sharedModules;
          fixtures = self.packages.${system}.fixtures;
        };
      };

      devShells.${system}.default = pkgs.mkShell {
        name = "xyn-dev";
        packages = with pkgs; [
          # Nix tooling
          nixfmt
          statix
          deadnix
          nixd
          nix-tree
          # Source control and scripting
          git
          jq
          shellcheck
          # Audio inspection and fixture generation
          sox
          pipewire
          # Proposed implementation stack (ADR 005): C++20 engine adapter, Rust services/XynScript
          cmake
          ninja
          pkg-config
          clang-tools
          rustc
          cargo
          rustfmt
          clippy
          alsa-lib
          libjack2
        ];
        shellHook = ''
          echo "xyn-dev shell: nixpkgs ${nixpkgs.shortRev or "dirty"}. Run scripts/check before pushing."
        '';
      };

      formatter.${system} = pkgs.nixfmt-tree;
    };
}

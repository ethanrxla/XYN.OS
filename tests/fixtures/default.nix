# Deterministic generated audio fixtures. Build: `nix build .#fixtures`
{ runCommand, python3 }:
runCommand "xyn-audio-fixtures" { nativeBuildInputs = [ python3 ]; } ''
  python3 -I ${./generate.py} $out
''

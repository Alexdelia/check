{ pkgs, toolchain }:
let
  inherit (pkgs) lib;
  programOnly = import ./program-only.nix { inherit pkgs; };
  presetProgramList = lib.concatLists (
    lib.attrValues (import ./program-of-preset.nix { inherit pkgs; })
  );
in
pkgs.mkShell {
  packages = [
    toolchain
    pkgs.coreutils
    pkgs.git
    pkgs.strace
    (programOnly pkgs.bash)
    (programOnly pkgs.util-linux)
  ]
  ++ lib.unique presetProgramList;

  shellHook = ''
    if command -v check >/dev/null; then
      check hook install || true
    fi
  '';
}

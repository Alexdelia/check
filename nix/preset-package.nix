{ pkgs, file }:
let
  inherit (pkgs) lib;
in
import ./program-list.nix {
  inherit pkgs;
  programOfUnknown =
    name: preset: throw "${toString file}: unknown preset '${preset}' of check '${name}'";
  checkMap = import ./check-map.nix {
    inherit lib;
    main = builtins.fromTOML (builtins.readFile file);
    root = builtins.dirOf file;
  };
}

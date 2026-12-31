{ pkgs, file }:
let
  inherit (pkgs) lib;
in
import ./program-list.nix {
  inherit pkgs;
  place = toString file;
  checkMap = import ./check-map.nix {
    inherit lib;
    main = builtins.fromTOML (builtins.readFile file);
    root = builtins.dirOf file;
  };
}

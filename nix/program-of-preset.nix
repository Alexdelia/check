{ pkgs }:
let
  inherit (pkgs) lib;
  folder = ../crate/setting/preset;
  programOnly = import ./program-only.nix { inherit pkgs; };
  programOf =
    file: _:
    let
      preset = builtins.fromTOML (builtins.readFile (folder + "/${file}"));
    in
    lib.nameValuePair (lib.removeSuffix ".toml" file) (
      map (name: programOnly pkgs.${name}) (preset.package.nix or [ ])
    );
in
lib.mapAttrs' programOf (builtins.readDir folder)

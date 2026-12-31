{
  pkgs,
  checkMap,
  package ? { },
  place,
}:
let
  inherit (pkgs) lib;
  presetProgram = import ./preset-program.nix { inherit pkgs; };
  known =
    name: preset: check:
    if check ? command || check ? format then
      [ ]
    else
      presetProgram.${preset} or (throw "${place}: unknown preset '${preset}' of check '${name}'");
  chosen =
    name: check:
    let
      preset = check.preset or name;
    in
    package.${name} or package.${preset} or (known name preset check);
  programOf =
    name: check:
    let
      program = chosen name check;
    in
    lib.optionals (check.enable or true && program != null) (lib.toList program);
in
lib.unique (lib.concatLists (lib.mapAttrsToList programOf checkMap))

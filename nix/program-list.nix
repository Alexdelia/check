{
  pkgs,
  checkMap,
  package ? { },
  programOfUnknown ? _: _: [ ],
}:
let
  inherit (pkgs) lib;
  presetProgram = import ./program-of-preset.nix { inherit pkgs; };
  known =
    name: preset: check:
    if check ? command || check ? format then
      [ ]
    else
      presetProgram.${preset} or (programOfUnknown name preset);
  chosen =
    name: check:
    let
      preset = if builtins.isString (check.preset or null) then check.preset else name;
    in
    package.${name} or package.${preset} or (known name preset check);
  programOf =
    name: check:
    let
      program = chosen name check;
    in
    lib.optionals (check.enable or true != false && program != null) (lib.toList program);
in
lib.unique (lib.concatLists (lib.mapAttrsToList programOf checkMap))

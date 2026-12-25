{ pkgs, file }:
let
  inherit (pkgs) lib;
  programMap = import ./preset-program.nix { inherit pkgs; };
  read = path: builtins.fromTOML (builtins.readFile path);
  main = read file;
  extendedFile = path: if lib.hasPrefix "/" path then /. + path else builtins.dirOf file + "/${path}";
  documentList = map (path: read (extendedFile path)) (main.extend or [ ]) ++ [ main ];
  merge =
    known: document:
    let
      listed = lib.genAttrs (document.preset or [ ]) (
        name: builtins.removeAttrs (known.${name} or { }) [ "enable" ]
      );
      table = known // listed;
    in
    table // lib.mapAttrs (name: value: (table.${name} or { }) // value) (document.check or { });
  checkMap = lib.foldl' merge { } documentList;
  packageList =
    name: check:
    let
      preset = check.preset or name;
    in
    if !(check.enable or true) || check ? command || check ? format then
      [ ]
    else
      programMap.${preset} or (throw "${toString file}: unknown preset '${preset}' of check '${name}'");
in
lib.unique (lib.concatLists (lib.mapAttrsToList packageList checkMap))

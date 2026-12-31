{
  lib,
  main,
  root,
}:
let
  extendedFile = path: if lib.hasPrefix "/" path then path else root + "/${path}";
  read = path: builtins.fromTOML (builtins.readFile (extendedFile path));
  merge =
    known: document:
    let
      listed = lib.genAttrs (document.preset or [ ]) (
        name: builtins.removeAttrs (known.${name} or { }) [ "enable" ]
      );
      table = known // listed;
    in
    table // lib.mapAttrs (name: value: (table.${name} or { }) // value) (document.check or { });
in
lib.foldl' merge { } (map read (main.extend or [ ]) ++ [ main ])

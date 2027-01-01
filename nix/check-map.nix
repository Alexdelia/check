{
  lib,
  main,
  root,
}:
let
  extendedFile = path: if lib.hasPrefix "/" path then path else root + "/${path}";
  listOf = value: builtins.filter builtins.isString (if builtins.isList value then value else [ ]);
  tableOf =
    value: if builtins.isAttrs value then lib.filterAttrs (_: builtins.isAttrs) value else { };
  read = file: if builtins.pathExists file then builtins.fromTOML (builtins.readFile file) else { };
  merge =
    known: document:
    let
      listed = lib.genAttrs (listOf (document.preset or [ ])) (
        name: builtins.removeAttrs (known.${name} or { }) [ "enable" ]
      );
      table = known // listed;
    in
    table
    // lib.mapAttrs (name: value: (table.${name} or { }) // value) (tableOf (document.check or { }));
in
lib.foldl' merge { } (
  map (path: read (extendedFile path)) (listOf (main.extend or [ ])) ++ [ main ]
)

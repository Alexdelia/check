{ lib, src }:
let
  root = builtins.unsafeDiscardStringContext (toString src);
  relative =
    path:
    let
      absolute = toString path;
    in
    if absolute == root then
      "."
    else if lib.hasPrefix "${root}/" absolute then
      lib.removePrefix "${root}/" absolute
    else
      "${path}";
  plain =
    value:
    if builtins.isPath value then
      relative value
    else if lib.isDerivation value then
      lib.getExe value
    else if builtins.isList value then
      map plain (builtins.filter (kept: kept != null) value)
    else if builtins.isAttrs value then
      lib.mapAttrs (_: plain) (lib.filterAttrs (_: kept: kept != null) value)
    else
      value;
in
plain

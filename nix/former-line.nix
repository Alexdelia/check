{ lib }:
{
  vendor ? null,
  argumentList ? [ ],
  ...
}:
let
  nameList = [
    "pkgs"
    "src"
    "shell"
  ]
  ++ lib.optional (vendor != null) "vendor"
  ++ lib.optional (argumentList != [ ]) "argumentList";
in
"(check.lib.build { inherit ${toString nameList}; }).sandbox"

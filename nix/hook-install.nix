{ lib, src }:
let
  present = builtins.filter (name: builtins.pathExists (src + "/${name}")) [
    "flake.nix"
    "shell.nix"
  ];
  name = builtins.head present;
  file = builtins.path {
    inherit name;
    path = src + "/${name}";
  };
in
lib.optionalString (present != [ ]) ''
  check hook install --for ${file} || true
''

{ build }:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  inherit (lib) mkOption types;
  given = builtins.removeAttrs config [
    "_module"
    "build"
  ];
  value =
    types.nullOr (
      types.oneOf [
        types.bool
        types.int
        types.float
        types.str
        types.path
        types.package
        (types.attrsOf value)
        (types.listOf value)
      ]
    )
    // {
      description = "value of check.toml";
    };
in
{
  options = {
    argumentList = mkOption {
      type = types.listOf types.str;
      default = [ ];
      description = "arguments of check in nix flake check";
    };
    build = mkOption {
      type = types.raw;
      readOnly = true;
      description = "config, formatter, sandbox, shell";
    };
    hook = mkOption {
      type = types.bool;
      default = true;
      description = "the dev shell writes the git hooks of its own repository";
    };
    package = mkOption {
      type = types.attrsOf (types.nullOr (types.either types.package (types.listOf types.package)));
      default = { };
      description = "programs of a preset instead of the ones of nixpkgs, null: none";
    };
    setting = mkOption {
      type = types.nullOr (types.attrsOf value);
      default = null;
      description = "content of check.toml with the same keys, null: check.toml is read";
    };
    shell = mkOption {
      type = types.nullOr types.package;
      default = null;
      description = "dev shell nix flake check runs in, null: the one with the programs of the presets";
    };
    src = mkOption {
      type = types.path;
      description = "root of the repository";
    };
    vendor = mkOption {
      type = types.nullOr types.package;
      default = null;
      description = "vendored crates for nix flake check";
    };
  };
  config.build = build (given // { inherit pkgs; });
}

{ packageFor }:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.programs.check;
in
{
  options.programs.check = {
    enable = lib.mkEnableOption "check, the program git hooks and editors start outside of a dev shell";

    package = lib.mkOption {
      description = "check package";
      type = lib.types.package;
      default = packageFor pkgs.stdenv.hostPlatform.system;
      defaultText = lib.literalExpression "check.packages.\${system}.default";
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ];
  };
}

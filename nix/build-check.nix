{
  build,
  module,
  pkgs,
}:
let
  inherit (pkgs) lib;
  inherit (pkgs.stdenv.hostPlatform) system;
  setting = {
    extend = [ ./build-check/base.toml ];
    preset = [ "typos" ];
    check = {
      own = {
        command = [
          pkgs.jq
          "--version"
        ];
        config = null;
        input = [ "check.toml" ];
      };
      shellcheck.enable = false;
    };
  };
  src = ./build-check;
  byFunction = build { inherit pkgs setting src; };
  byModule = import ./eval-module.nix { inherit build; } pkgs { inherit setting src; };
  mkPerSystemOption =
    perSystem:
    lib.mkOption {
      type = lib.types.submodule {
        imports = [ perSystem ];
        options = {
          checks = lib.mkOption { type = lib.types.lazyAttrsOf lib.types.raw; };
          formatter = lib.mkOption { type = lib.types.raw; };
        };
      };
    };
  byPart =
    (lib.evalModules {
      modules = [
        module
        {
          perSystem = {
            _module.args.pkgs = pkgs;
            check = { inherit setting; };
          };
        }
        { perSystem.check.setting.preset = lib.mkForce [ "typos" ]; }
      ];
      specialArgs = {
        flake-parts-lib = { inherit mkPerSystemOption; };
        self.outPath = src;
      };
    }).config.perSystem;
  nameList = gate: lib.sort lib.lessThan (map lib.getName gate.shell.nativeBuildInputs);
  fromFile = build {
    inherit pkgs;
    src = ./build-check/plain;
  };
  other = pkgs // {
    stdenv = pkgs.stdenv // {
      hostPlatform = pkgs.stdenv.hostPlatform // {
        system = "aarch64-darwin";
      };
    };
  };
  absent = build {
    inherit setting src;
    pkgs = other;
  };
  isRefused = value: !(builtins.tryEval (builtins.seq value true)).success;
  wanted = {
    "3 styles give 1 file" =
      byFunction.config.outPath == byModule.config.outPath
      && byFunction.config.outPath == byPart.check.build.config.outPath;
    "flake-parts sets the outputs" =
      byPart.checks.check.outPath == byFunction.sandbox.outPath
      && byPart.formatter.outPath == byFunction.formatter.outPath;
    "programs follow extend, enable and command" =
      nameList byFunction == [
        "check"
        "nixfmt"
        "typos"
      ];
    "the same programs from a file" = nameList fromFile == nameList byFunction;
    "no setting, no variable" =
      fromFile.config == null
      && !(lib.hasInfix "CHECK_SHELL_CONFIG" fromFile.shell.shellHook)
      && lib.hasInfix "CHECK_SHELL_CONFIG=${builtins.unsafeDiscardStringContext byFunction.config}" (
        builtins.unsafeDiscardStringContext byFunction.shell.shellHook
      );
    "config = true needs a setting" = isRefused (build {
      inherit pkgs;
      src = ./build-check/asked;
    });
    "a system without check has a shell and no gate" =
      lib.hasInfix "no package for aarch64-darwin" absent.shell.shellHook
      && isRefused absent.sandbox
      && isRefused absent.formatter;
  };
  failed = builtins.attrNames (lib.filterAttrs (_: isTrue: !isTrue) wanted);
in
if failed != [ ] then
  throw "nix/build.nix on ${system}: ${lib.concatStringsSep "; " failed}"
else
  pkgs.runCommand "build-check" { } ''
    cmp ${byFunction.config} ${./build-check/expected.toml}
    test -x ${byFunction.formatter}/bin/check-format
    touch "$out"
  ''

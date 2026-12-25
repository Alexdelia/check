{ pkgs, craneLib }:
let
  inherit (pkgs) lib;
  build = {
    src = craneLib.cleanCargoSource ../.;
    strictDeps = true;
    doCheck = false;
    cargoExtraArgs = "--locked --package check-cli";
  };
  programPath = lib.makeBinPath [
    pkgs.bash
    pkgs.gitMinimal
    pkgs.libnotify
    pkgs.strace
    pkgs.util-linux
  ];
in
craneLib.buildPackage (
  build
  // {
    cargoArtifacts = craneLib.buildDepsOnly build;
    nativeBuildInputs = [ pkgs.makeBinaryWrapper ];
    postFixup = ''
      wrapProgram "$out/bin/check" \
        --suffix PATH : ${programPath} \
        --suffix CHECK_WRAPPER_PATH : ${programPath}
    '';
    meta = {
      description = "check runner for the touched scope of a repository, every verdict cached by content";
      homepage = "https://github.com/Alexdelia/check";
      license = lib.licenses.gpl3Only;
      mainProgram = "check";
      platforms = lib.platforms.linux;
    };
  }
)

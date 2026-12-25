{ pkgs }:
let
  programOnly = import ./program-only.nix { inherit pkgs; };
in
{
  actionlint = [ pkgs.actionlint ];
  advisory = [
    pkgs.cargo-deny
    pkgs.gitMinimal
  ];
  ascii-only = [ ];
  biome = [ pkgs.biome ];
  biome-format = [ pkgs.biome ];
  clippy = [ ];
  commit-message = [ ];
  coverage = [
    pkgs.cargo-llvm-cov
    pkgs.cargo-nextest
  ];
  deadnix = [ pkgs.deadnix ];
  deny = [ pkgs.cargo-deny ];
  doctest = [ ];
  file-size = [ ];
  final-newline = [ ];
  gitleaks = [ pkgs.gitleaks ];
  hadolint = [ pkgs.hadolint ];
  large-file = [ ];
  machete = [ pkgs.cargo-machete ];
  merge-conflict = [ ];
  nix-build = [ ];
  nix-flake = [ ];
  nixfmt = [ pkgs.nixfmt ];
  no-comment = [ ];
  no-lint-suppression = [ ];
  no-node = [ ];
  no-unsafe = [ ];
  outdated = [ pkgs.cargo-outdated ];
  pattern = [ ];
  private-key = [ ];
  ruff = [ pkgs.ruff ];
  ruff-format = [ pkgs.ruff ];
  rustdoc = [ ];
  rustfmt = [ ];
  shellcheck = [ pkgs.shellcheck ];
  shfmt = [ pkgs.shfmt ];
  statix = [ pkgs.statix ];
  stylua = [ (programOnly pkgs.stylua) ];
  syntax = [ ];
  taplo-format = [ pkgs.taplo ];
  test = [ pkgs.cargo-nextest ];
  tombi = [ pkgs.tombi ];
  tombi-format = [ pkgs.tombi ];
  trailing-space = [ ];
  ty = [ pkgs.ty ];
  typos = [ pkgs.typos ];
  yamlfmt = [ pkgs.yamlfmt ];
  yamllint = [ (programOnly pkgs.yamllint) ];
}

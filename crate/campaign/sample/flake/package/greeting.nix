{ writeShellScriptBin }:
writeShellScriptBin "greeting" (builtins.readFile ./greeting.sh)

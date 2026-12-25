{ pkgs }:
package:
pkgs.buildEnv {
  name = "${pkgs.lib.getName package}-program";
  paths = [ (pkgs.lib.getBin package) ];
  pathsToLink = [ "/bin" ];
}

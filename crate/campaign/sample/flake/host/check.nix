{
  lib,
  nixosConfigurations,
  runCommand,
}:
let
  desk = nixosConfigurations.desk.config;
  server = nixosConfigurations.server.config;
in
assert desk.networking.hostName == "desk";
assert desk.services.printing.enable && !desk.services.nginx.enable;
assert server.services.openssh.enable && server.services.nginx.enable;
assert
  lib.sort lib.lessThan server.networking.firewall.allowedTCPPorts == [
    22
    443
  ];
runCommand "host" { } "touch $out"

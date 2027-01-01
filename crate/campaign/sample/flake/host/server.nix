{
  networking.hostName = "server";
  networking.firewall.allowedTCPPorts = [ 443 ];
  services.nginx.enable = true;
}

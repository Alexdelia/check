{
  boot.isContainer = true;
  networking.firewall.allowedTCPPorts = [ 22 ];
  services.openssh.enable = true;
  system.stateVersion = "26.11";
}

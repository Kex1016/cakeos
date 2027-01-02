{ config, lib, ... }:
{
  # Settings of the maintainer's own machines. On by default, so that machines installed
  # before this switch existed keep them; the installers write `false` for a new one.
  options.cakeos.personal.enable = lib.mkOption {
    type = lib.types.bool;
    default = true;
    description = ''
      Trust the private root certificate (`home_root.crt`), open the SSH, web, VNC and
      game ports to the local network, and block the `wacom` kernel module.
    '';
  };

  config = lib.mkIf config.cakeos.personal.enable {
    boot.blacklistedKernelModules = [ "wacom" ]; # on my terms, bitch

    security.pki.certificateFiles = [
      ../../home_root.crt
    ];

    networking.firewall = {
      allowedUDPPortRanges = [
        {
          from = 7777;
          to = 7779;
        }
        {
          from = 27031;
          to = 27036;
        }
      ];
      allowedTCPPorts = [
        22
        80
        443
        # START games
        5900
        27960
        27015
        7777
        # END games
        3000 # usually my web testing port
      ];
      allowedUDPPorts = [
        # START games
        27960
        27900
        27015
        27036
        # END games
        3000 # usually my web testing port
      ];
    };
  };
}

# Evaluates services.wake-mainframe in a throwaway NixOS system (plan §4.5):
#   nix eval --impure --expr 'import ./modules/server/tests/module.nix { nixpkgs = <path>; }' ...
# `case` picks the configuration; `config` is the evaluated system.
{
  nixpkgs,
  case ? "remote",
  system ? "x86_64-linux",
}:
let
  server = {
    services.wake-mainframe = {
      enable = true;
      mac = "f0:2f:74:31:ff:00";
      host = "universe";
      interface = "enp3s0";
      remoteMode = true;
      sshUser = "majo";
    };
  };
  cases = {
    remote = server;
    minimal = {
      services.wake-mainframe = {
        enable = true;
        mac = "f0:2f:74:31:ff:00";
      };
    };
    disabled = { };
    no-ssh-user =
      { lib, ... }:
      {
        imports = [ server ];
        services.wake-mainframe.sshUser = lib.mkForce null;
      };
    bad-mac =
      { lib, ... }:
      {
        imports = [ server ];
        services.wake-mainframe.mac = lib.mkForce "f0:2f:74:31:ff";
      };
    no-tailscale =
      { lib, ... }:
      {
        imports = [ server ];
        services.tailscale.enable = lib.mkForce false;
      };
  };
in
(import "${nixpkgs}/nixos/lib/eval-config.nix" {
  inherit system;
  modules = [
    ../wake-mainframe.nix
    cases.${case}
    {
      services.tailscale.enable = true;
      fileSystems."/" = {
        device = "/dev/disk/by-label/root";
        fsType = "ext4";
      };
      boot.loader.grub.enable = false;
      system.stateVersion = "26.05";
    }
  ];
}).config

# The always-on server's side of Wake on LAN (docs/plans/wake-on-lan.md §4). Exported as
# `nixosModules.wake-mainframe`; it uses the server's own pkgs and none of cakeos's overlays.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.wake-mainframe;
  # Each line keeps a WAKE_* value from the environment and falls back to the configured one.
  setting = name: value: "${name}=\${${name}:-${lib.escapeShellArg (toString value)}}";
in
{
  options.services.wake-mainframe = {
    enable = lib.mkEnableOption "the wake-mainframe command (magic packet, then optional remote mode)";

    package = lib.mkOption {
      type = lib.types.package;
      default = pkgs.callPackage ./wake-mainframe-package.nix {
        # Match the running daemon's CLI.
        tailscale = config.services.tailscale.package;
      };
      defaultText = lib.literalExpression ''
        pkgs.callPackage ./wake-mainframe-package.nix {
          tailscale = config.services.tailscale.package;
        }'';
      description = "The wake-mainframe package.";
    };

    mac = lib.mkOption {
      type = lib.types.strMatching "([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}";
      example = "f0:2f:74:31:ff:00";
      description = "MAC address of the PC's wired NIC.";
    };

    host = lib.mkOption {
      type = lib.types.strMatching "[A-Za-z0-9][A-Za-z0-9.-]*";
      default = "universe";
      description = "Tailnet name of the PC, resolved with `tailscale ip -4` (MagicDNS not needed).";
    };

    interface = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      example = "enp3s0";
      description = ''
        The server's LAN interface; the packet goes to its broadcast address.
        null = the default route's interface.
      '';
    };

    remoteMode = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Once the PC answers, run `cakeos-remote start` on it over Tailscale SSH.

        Tailscale SSH trusts the whole source node: any process on this server, any
        account or service, gets a shell as `sshUser` on the PC with no key and no
        prompt. Keep this server single-purpose, tag it, and let the tailnet policy
        accept only that tag with `"users": ["<sshUser>"]` (never root or
        `autogroup:nonroot`).
      '';
    };

    sshUser = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      example = "majo";
      description = ''
        User on the PC that runs `cakeos-remote`. Required with remoteMode. The tailnet
        policy should allow this user, and only this one, from the server's tag.
      '';
    };

    remoteCommand = lib.mkOption {
      type = lib.types.str;
      default = "/run/current-system/sw/bin/cakeos-remote";
      example = "cakeos-remote";
      description = ''
        How to call `cakeos-remote` on the PC; `start` (and `--stream`) are appended. The
        default is an absolute path because a non-interactive Tailscale SSH command runs
        under the PC's login shell (nushell), whose PATH has not been checked yet. Set it to
        `cakeos-remote` once `ssh universe 'which cakeos-remote'` works.
      '';
    };

    timeout = lib.mkOption {
      type = lib.types.ints.positive;
      default = 120;
      description = "Seconds to keep resending the magic packet.";
    };

    interval = lib.mkOption {
      type = lib.types.ints.positive;
      default = 3;
      description = "Seconds between packets.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = config.services.tailscale.enable;
        message = "services.wake-mainframe needs services.tailscale.enable (readiness uses `tailscale ping`).";
      }
      {
        assertion = !cfg.remoteMode || cfg.sshUser != null;
        message = "services.wake-mainframe.sshUser must be set when remoteMode is on.";
      }
    ];

    environment.systemPackages = [ cfg.package ];

    environment.etc."wake-mainframe.conf".text = lib.concatLines [
      (setting "WAKE_MAC" cfg.mac)
      (setting "WAKE_HOST" cfg.host)
      (setting "WAKE_IFACE" (lib.optionalString (cfg.interface != null) cfg.interface))
      (setting "WAKE_REMOTE" (if cfg.remoteMode then "1" else "0"))
      (setting "WAKE_SSH_USER" (lib.optionalString (cfg.sshUser != null) cfg.sshUser))
      (setting "WAKE_REMOTE_CMD" cfg.remoteCommand)
      (setting "WAKE_TIMEOUT" cfg.timeout)
      (setting "WAKE_INTERVAL" cfg.interval)
    ];
  };
}

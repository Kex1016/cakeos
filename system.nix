{ lib, pkgs, ... }:
{
  imports = [
    ./modules/cakeos/install-options.nix
    ./modules/cakeos/substituters.nix
    ./modules/cakeos/mainframe.nix
    ./modules/cakeos/mainframe-remote.nix
    ./modules/cakeos/stream.nix
    ./modules/cakeos/affinity.nix
    ./modules/cakeos/input-method.nix
  ];

  # The boot loader (GRUB, BIOS and UEFI) is modules/system/core/grub.nix.
  boot.blacklistedKernelModules = [ "wacom" ]; # on my terms, bitch

  security.pki.certificateFiles = [
    ./home_root.crt
  ];

  # Nushell is the default login shell; `environment.shells` in
  # modules/system/gnome/wm.nix lists it so GDM will show the user.
  users.defaultUserShell = pkgs.nushell;

  # NixOS defaults EDITOR to nano; the user's nvim (CakeVim) is set for every shell,
  # login screen session and root, whichever shell they run.
  environment.variables = {
    EDITOR = "nvim";
    VISUAL = "nvim";
  };

  networking.networkmanager.enable = true;
  networking.firewall = {
    trustedInterfaces = [ "virbr0" ];
    allowedTCPPortRanges = [
      {
        from = 1714;
        to = 1764;
      }
    ];
    allowedUDPPortRanges = [
      {
        from = 1714;
        to = 1764;
      }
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

  services.printing.enable = true;
  services.udisks2.enable = true;
  services.gvfs.enable = true;
  security.sudo.extraConfig = ''
    Defaults pwfeedback
  '';

  hardware.i2c.enable = true;

  virtualisation.podman = {
    enable = true;
    dockerCompat = true;
  };

  environment.systemPackages = with pkgs; [
    distrobox
    distroshelf
    dnsmasq
  ];

  security.rtkit.enable = true;
  services.pipewire = {
    enable = true;
    alsa.enable = true;
    alsa.support32Bit = true;
    pulse.enable = true;
    wireplumber.enable = true;
  };

  services.blueman.enable = lib.mkDefault true;
  hardware.bluetooth = {
    enable = true;
    powerOnBoot = true;
    settings = {
      General = {
        Experimental = true;
        FastConnectable = true;
      };
      Policy = {
        AutoEnable = true;
      };
    };
  };

  services.flatpak.enable = true;

  # AppImage fix
  boot.binfmt.registrations.appimage = {
    wrapInterpreterInShell = false;
    interpreter = "${pkgs.appimage-run}/bin/appimage-run";
    recognitionType = "magic";
    offset = 0;
    mask = ''\xff\xff\xff\xff\x00\x00\x00\x00\xff\xff\xff'';
    magicOrExtension = ''\x7fELF....AI\x02'';
  };

  programs.nix-ld.enable = true;

  nix.settings.auto-optimise-store = true;
  nix.optimise = {
    automatic = true;
    dates = [ "Sun 03:00" ];
    persistent = true;
  };

  nix.gc = {
    automatic = true;
    dates = [ "Sun 03:00" ];
    persistent = true;
    options = "--delete-older-than 5d";
  };

  nix.settings.experimental-features = [
    "nix-command"
    "flakes"
  ];
  
  # The GitHub token for the private hecate inputs. Flakes are fetched by the nix
  # client, not the daemon, and an unreadable `!include` is skipped silently, so a
  # root-only file leaves every non-root `nix` call (the update check) anonymous.
  nix.extraOptions = ''
    !include /etc/nix/access-tokens.conf
  '';
  systemd.tmpfiles.rules = [ "z /etc/nix/access-tokens.conf 0640 root wheel - -" ];

  services.avahi = {
    enable = true;
    nssmdns4 = true;
    openFirewall = true;
  };
}

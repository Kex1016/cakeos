{
  pkgs,
  lib,
  config,
  options,
  inputs,
  ...
}:
let
  theme = import ../../../theme { inherit pkgs; };
in
{
  # The module only declares options; everything it does is behind
  # programs.hecate.enable, which is gated below like every other desktop.
  imports = [
    inputs.hecate.nixosModules.default
    inputs.hecate-greetd.nixosModules.default
    # The app set and its desktop entries, and the MIME defaults that point at them.
    ./apps.nix
    # The portal and hecate's own apps, each with a switch.
    ./portal.nix
    # Seance, the terminal.
    ./seance.nix
    # Decky Loader with the gaming group.
    ./decky.nix
    # Updates of CakeOS from Steam's own settings.
    ./steam-update.nix
    # KDE Connect, the phone link.
    ./kdeconnect.nix
  ];

  config = lib.mkIf (config.cakeos.desktop == "hecate") {
    programs.hecate = {
      enable = true;
      # System services the bundled shell talks to: lock screen PAM, geoclue,
      # upower, NetworkManager, bluetooth, ddcutil, ydotool, keyring.
      shell.enable = true;
      gaming.enable = builtins.elem "gaming" config.cakeos.groups;
    }
    # The CakeOS card in the shell (Settings › about, the login screen) through
    # hecate's generic distro-logo hook: hecate itself carries no CakeOS logo.
    # Guarded until the locked hecate has the option.
    // lib.optionalAttrs (options.programs.hecate ? distroLogo) {
      distroLogo = "${theme.logo}/share/cakeos/logo/card.png";
    };

    # The login screen is hecate-greetd on greetd: the haiiro login screen over
    # hecate's moving blobs, with the monitor layout and keyboard of whoever logs in
    # (each user's shell shares those on its own; Settings → hecate-greetd). The
    # pointer is the haiiro pixel cursor before anyone has synced.
    services.hecate-greetd =
      let
        cursor = pkgs.callPackage ../../../theme/cursor { };
      in
      {
        enable = true;
        extraPackages = [ cursor ];
        settings.cursor = {
          theme = cursor.themeName;
          size = 24;
        };
      };

    # NetworkManager asks GNOME's check page now and then whether the internet is
    # really there, so the shell can say when a network wants a sign-in first
    # (NixOS sets no check by itself).
    networking.networkmanager.settings.connectivity = {
      uri = "http://nmcheck.gnome.org/check_network_status.txt";
      interval = 300;
    };

    services = {
      displayManager = {
        defaultSession = "hecate";
        # hecate-greetd turns this into greetd's initial_session.
        autoLogin = lib.mkIf config.cakeos.autoLogin {
          enable = true;
          user = config.cakeos.primaryUser;
        };
      };
      libinput.enable = true;
      # Firmware updates from the vendors (LVFS): the shell's updater lists them
      # beside the system's and Flatpak's, and installs one only after asking.
      fwupd.enable = true;
      # Trash, mounts and smb:// for the GTK side (the file chooser portal, the
      # browser). Qt's apps get theirs from KIO.
      gvfs.enable = true;
      # The Secret Service: the shell keeps its CalDAV and iCloud passwords in it
      # (secret-tool), and Cider's token. programs.hecate.shell.enable turns it on
      # already; it is stated here because the sign-in below depends on it.
      gnome.gnome-keyring.enable = true;
    };

    # Unlock the login keyring with the login password. hecate-greetd sets the first
    # one by default; stated here so the keyring keeps working if that default moves.
    # The shell's lock screen (PAM service "hecate-shell") gets it too, which unlocks a
    # keyring that is still locked after an auto-login the moment the password is typed
    # there. Auto-login itself never types one, so that keyring starts locked.
    security.pam.services = {
      greetd.enableGnomeKeyring = true;
      hecate-shell.enableGnomeKeyring = true;
    };

    # librepods runs through a cap_net_admin wrapper only its group may execute
    # (modules/system/apps/librepods.nix turns it on with cakeos.hardware "airpods").
    # The shell starts it once AirPods are switched on in its settings (off by default).
    users.users.${config.cakeos.primaryUser}.extraGroups =
      lib.optional (builtins.elem "airpods" config.cakeos.hardware) "librepods";

    # Qt apps pick up the KDE platform theme (file dialogs, haiiro colours from
    # kdeglobals) and find the plugins of everything installed system-wide.
    # Home Manager sets the same theme per user (programs.hecate.shell.theming.qt).
    qt = {
      enable = true;
      platformTheme = lib.mkDefault "kde";
    };

    # Seance is the terminal (seance.nix); foot, below, is the spare. kitty's terminfo stays, so
    # that a login over SSH from a kitty elsewhere works.
    environment.systemPackages =
      with pkgs;
      [
        kitty.terminfo
        wl-clipboard
        adwaita-icon-theme
      ]
      ++ lib.optional (!config.cakeos.hecate.seance.enable) kitty;

    programs = {
      # Colours and the haiiro face come from hecate's foot template: the user's
      # ~/.config/foot/foot.ini (seeded once) includes this system config, then
      # ~/.config/foot/haiiro.ini.
      foot = {
        enable = true;
        settings = {
          main = {
            # fontconfig's monospace, which is the haiiro mono stack under hecate (below).
            font = "monospace:size=12";
            pad = "16x16";
          };
          scrollback.lines = 10000;
          cursor = {
            style = "beam";
            blink = false;
          };
        };
      };
      # gsettings: the shell sets the GTK theme and icons through it.
      dconf.enable = true;
    };

    # The IBM VGA face's bold is the double-width 2x cut, which wrecks a terminal's
    # cell grid, so anything asking for IBM VGA 8x16 in bold gets the regular face.
    # It is a fontconfig rule rather than a terminal setting so every terminal and the
    # apps run inside them all agree. It runs last (99) and only when VGA is the
    # first family asked for, so a font stack that merely falls back to it keeps
    # its own bold. The shell loads its own copies of the fonts and is unaffected.
    # `monospace` is the haiiro mono stack first (hecate-greetd installs the faces
    # system-wide; the user's fontconfig puts the same stack first for their apps).
    fonts.fontconfig.defaultFonts.monospace = lib.mkBefore [
      "IBM VGA 8x16"
      "Unifont"
      "Unifont Upper"
    ];

    fonts.fontconfig.confPackages = [
      (pkgs.writeTextDir "etc/fonts/conf.d/99-haiiro-vga-regular-bold.conf" ''
        <?xml version="1.0"?>
        <!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
        <fontconfig>
          <match target="pattern">
            <test name="family" qual="first"><string>IBM VGA 8x16</string></test>
            <edit name="weight" mode="assign" binding="strong"><const>regular</const></edit>
          </match>
        </fontconfig>
      '')
    ];
  };
}

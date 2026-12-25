{
  pkgs,
  lib,
  config,
  inputs,
  ...
}:

# The apps hecate ships with, in place of the GNOME set it used to borrow
# (modules/desktops/gnome/apps.nix: libadwaita apps draw their own title bars and
# ignore hecate's server-side decorations, and none of them take the haiiro theme).
#
# The rule: hecate's own apps first (portal.nix, seance.nix), then terminal apps in Seance
# where they are strong, Qt/KDE apps for the rest. Qt takes the shell's colours through the
# KDE platform theme and draws no decorations of its own, so it sits in hecate's frames like
# Seance does.
#
# An app hecate has its own for is not installed. Turning ours off brings it back, defaults
# included:
#
#   cakeos.hecate.portal.satchel.enable = false;   # Dolphin and Ark
#   cakeos.hecate.portal.scry.enable = false;      # Gwenview, and mpv for video and audio
#   cakeos.hecate.portal.scribe.enable = false;    # Neovim opens text files
#   cakeos.hecate.portal.lectern.enable = false;   # Okular opens PDF files too
#   cakeos.hecate.portal.wisp.enable = false;      # btop's launcher entry, Plasma's monitor
#   cakeos.hecate.seance.enable = false;           # kitty
#
# Okular stays for EPUB, comics, DjVu and PostScript, and mpv for playlists and web streams:
# Lectern and Scry don't open those.
#
# Two apps are bundled but off, for gen/<config>.nix to turn on:
#
#   cakeos.hecate.seahorse.enable = true;   # the keyring; KeePassXC covers daily use
#   cakeos.hecate.vorta.enable = true;      # backups; a backup tool needs years of trust
#
# Seahorse is the one exception to the rule: it draws its own GNOME title bar. It is what
# edits the GNOME Keyring hecate runs, and no Qt app does that as well.
#
# Left out because the shell already does it: calculator (launcher `=`), characters
# and emoji (launcher), clocks, weather, calendar and contacts (dashboard, the
# calendars page), colour picker (region pick), screenshots, the media panel.

let
  cfg = config.cakeos;

  portal = cfg.hecate.portal;

  # kitty and Seance take the same options.
  terminal =
    if cfg.hecate.seance.enable then
      lib.getExe' inputs.hecate.packages.${pkgs.stdenv.hostPlatform.system}.hecate-seance "hecate-seance"
    else
      lib.getExe pkgs.kitty;

  # A terminal app, as a desktop entry that opens it in the terminal under its own app id
  # (the id names the window, so the frame, the rules and the launcher's
  # running-window match all see "nvim", not "hecate-seance"). `keywords` are the aliases
  # the launcher matches by: "music" finds cmus.
  #
  # These are Home Manager entries on purpose: ~/.local/share/applications comes
  # first in XDG_DATA_DIRS, so they replace the Terminal=true entries nixpkgs ships
  # for btop and neovim instead of listing a second row beside them.
  terminalApp =
    {
      id,
      name,
      exec,
      genericName,
      keywords,
      icon,
      categories ? [ ],
      mimeType ? [ ],
    }:
    {
      inherit
        name
        genericName
        icon
        categories
        mimeType
        ;
      exec = "${terminal} --class ${id} --title ${name} ${exec}";
      terminal = false;
      type = "Application";
      settings = {
        Keywords = lib.concatStringsSep ";" keywords + ";";
        StartupWMClass = id;
      };
    };

  textTypes = import ./mime-text-types.nix;

  # btop stays a command, for a console or a login over SSH. The launcher has Wisp, unless that
  # is off; a hidden entry covers the one btop ships.
  btopEntry =
    if portal.wisp.enable then
      {
        name = "btop";
        exec = "btop";
        noDisplay = true;
      }
    else
      terminalApp {
        id = "btop";
        name = "btop";
        exec = lib.getExe pkgs.btop;
        genericName = "System Monitor";
        icon = "utilities-system-monitor";
        keywords = [
          "monitor"
          "system monitor"
          "processes"
          "task manager"
          "cpu"
          "memory"
          "resources"
        ];
        categories = [
          "System"
          "Monitor"
          "ConsoleOnly"
        ];
      };

  terminalApps = {
    # CakeVim, the Neovim set up by modules/home/editor/cakevim.nix. By name, so it
    # is whichever nvim the user's profile holds.
    nvim = terminalApp {
      id = "nvim";
      name = "Neovim";
      exec = "nvim %F";
      genericName = "Text Editor";
      icon = "text-editor";
      keywords = [
        "editor"
        "text"
        "code"
        "vim"
        "cakevim"
        "notes"
      ];
      categories = [
        "Utility"
        "TextEditor"
        "ConsoleOnly"
      ];
      mimeType = textTypes;
    };

    btop = btopEntry;

    cmus = terminalApp {
      id = "cmus";
      name = "cmus";
      exec = "${pkgs.cmus}/bin/cmus";
      genericName = "Music Player";
      icon = "multimedia-audio-player";
      keywords = [
        "music"
        "audio"
        "songs"
        "player"
      ];
      categories = [
        "AudioVideo"
        "Audio"
        "Player"
        "ConsoleOnly"
      ];
    };

    gdu = terminalApp {
      id = "gdu";
      name = "gdu";
      exec = lib.getExe pkgs.gdu;
      genericName = "Disk Usage";
      icon = "drive-harddisk";
      keywords = [
        "disk usage"
        "storage"
        "space"
        "du"
        "what is using my disk"
      ];
      categories = [
        "System"
        "Filesystem"
        "ConsoleOnly"
      ];
    };

    caligula = terminalApp {
      id = "caligula";
      name = "Caligula";
      exec = lib.getExe pkgs.caligula;
      genericName = "Disk Image Writer";
      icon = "drive-removable-media";
      keywords = [
        "usb"
        "flash"
        "iso"
        "burn"
        "write image"
        "installer stick"
      ];
      categories = [
        "System"
        "ConsoleOnly"
      ];
    };
  };
in

{
  options.cakeos.hecate.seahorse.enable = lib.mkEnableOption "Seahorse, the GNOME Keyring's app";
  options.cakeos.hecate.vorta.enable = lib.mkEnableOption "Vorta, the backup app over Borg";

  options.cakeos.hecate.defaultApps =
    let
      appOption =
        description: default: old: example:
        lib.mkOption {
          type = lib.types.coercedTo lib.types.str lib.singleton (lib.types.listOf lib.types.str);
          default = if default.ours then default.app else old;
          defaultText = lib.literalMD "`${builtins.toJSON default.app}`, or `${builtins.toJSON old}` with ${default.name} off";
          inherit example;
          description = ''
            ${description}

            A desktop file id (`hecate-satchel.desktop`) or a list of them, first choice first.
            The ids of what hecate installs: `hecate-satchel.desktop` (files, archives),
            `moe.haiiro.scribe.desktop` and `nvim.desktop` (text), `hecate-scry.desktop` (images,
            video, audio), `hecate-lectern.desktop` (pdf only), `org.kde.okular.desktop`,
            `mpv.desktop`, `zen-beta.desktop`.
            `ls /run/current-system/sw/share/applications ~/.local/share/applications`
            lists every id on a running system.
          '';
        };
      satchel = {
        name = "Satchel";
        app = "hecate-satchel.desktop";
        ours = portal.satchel.enable;
      };
      scry = {
        name = "Scry";
        app = "hecate-scry.desktop";
        ours = portal.scry.enable;
      };
      scribe = {
        name = "Scribe";
        app = "moe.haiiro.scribe.desktop";
        ours = portal.scribe.enable;
      };
      lectern = {
        name = "Lectern";
        # mime.nix gives Lectern the PDF files and the next in the list everything else.
        app = [
          "hecate-lectern.desktop"
          "org.kde.okular.desktop"
        ];
        ours = portal.lectern.enable;
      };
    in
    {
      fileManager = appOption "What opens folders." satchel "org.kde.dolphin.desktop" "yazi.desktop";
      textEditor =
        appOption "What opens text, source and config files." scribe "nvim.desktop"
          "org.kde.kate.desktop";
      imageViewer = appOption "What opens pictures." scry "org.kde.gwenview.desktop" "imv.desktop";
      documentViewer =
        appOption "What opens pdf, epub, comics and djvu (`hecate-lectern.desktop` gets only pdf)." lectern
          "org.kde.okular.desktop"
          "org.pwmt.zathura.desktop";
      archiver = appOption "What opens archives and disc images." satchel "org.kde.ark.desktop" "yazi.desktop";
      videoPlayer = appOption "What opens video." scry "mpv.desktop" "haruna.desktop";
      audioPlayer = appOption "What opens audio." scry "mpv.desktop" "cmus.desktop";
      browser = lib.mkOption {
        type = lib.types.coercedTo lib.types.str lib.singleton (lib.types.listOf lib.types.str);
        default = "zen-beta.desktop";
        example = "firefox.desktop";
        description = "What opens web links and html, as a desktop file id or a list of them.";
      };
      mimeTypes = lib.mkOption {
        type = lib.types.attrsOf (
          lib.types.coercedTo lib.types.str lib.singleton (lib.types.listOf lib.types.str)
        );
        default = { };
        example = {
          "application/x-shellscript" = "org.kde.kate.desktop";
          "image/svg+xml" = [ "org.kde.okular.desktop" ];
        };
        description = ''
          Per-type overrides, applied after the role defaults above: any MIME type
          to the desktop file ids that should open it.
        '';
      };
    };

  config = lib.mkIf (cfg.desktop == "hecate") {
    # Qt/KDE apps. All of them ask for server-side decorations (Qt's xdg-decoration
    # support) and take colours from the KDE platform theme the shell writes.
    environment.systemPackages =
      with pkgs;
      [
        # Terminal apps (the entries above run them in the terminal), and commands to have at hand.
        btop
        cmus
        gdu
        caligula
        poppler-utils
        imagemagick
        fd
        ripgrep
        fzf
        jq
        p7zip
        file

        kdiff3 # Meld
        wayland-utils
      ]
      ++ lib.optional cfg.hecate.vorta.enable vorta # Déjà Dup; brings its own borg
      ++ (with kdePackages; [
        kio-extras # smb://, mtp:// and thumbnails in the Qt apps' file dialogs
        ffmpegthumbs
        kdegraphics-thumbnailers
        kimageformats # avif, heif, jxl, psd for the Qt apps
        okular # epub, comics, djvu, postscript; Lectern has the pdf files
        kolourpaint # Drawing
        filelight # Disk Usage Analyzer
        skanpage # Simple Scan
        kamoso # Snapshot
        krdc # Connections
        ksystemlog # Logs
      ])
      # What hecate's own apps replace, back when one of them is off.
      ++ lib.optionals (!portal.satchel.enable) [
        kdePackages.dolphin
        kdePackages.ark
      ]
      ++ lib.optional (!portal.scry.enable) kdePackages.gwenview
      ++ lib.optional (!portal.wisp.enable) kdePackages.plasma-systemmonitor;

    # "Show in folder" starts Satchel when no file manager runs (Dolphin ships its own service).
    programs.hecate.satchel.fileManager1 = portal.satchel.enable;

    # Bluetooth is Ley's (Settings › bluetooth): blueman's pairing agent would only fight it.
    services.blueman.enable = false;

    # Partition Manager (Disks); its helper needs this service and polkit rules.
    programs.partition-manager.enable = true;

    # The printer setup tool (CUPS itself is on for every desktop, system.nix). The
    # shell has no printers page of its own.
    programs.system-config-printer.enable = true;

    # Off unless asked for (above).
    programs.seahorse.enable = lib.mkIf cfg.hecate.seahorse.enable true;

    # Skanpage finds scanners through SANE. Its udev rules give whoever is logged in at the
    # machine access to the device, so no group is needed.
    hardware.sane.enable = true;

    home-manager.sharedModules = [
      # The MIME defaults that point at the apps above.
      ./mime.nix
      (
        { osConfig, ... }:
        lib.mkIf (osConfig.cakeos.desktop == "hecate") {
          xdg.desktopEntries = terminalApps;

          # Lectern reads the PDF files, and Okular is the one for the rest.
          programs.zathura.enable = false;
        }
      )
    ];
  };
}

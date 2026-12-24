# fcitx5, to type Japanese, Chinese and Korean. Off by default and not asked by
# the installer: set `cakeos.inputMethod.fcitx5.enable = true;` in
# gen/<config>.nix. Ctrl+Space switches between the keyboard and the input method.
{
  lib,
  config,
  pkgs,
  ...
}:
let
  cfg = config.cakeos.inputMethod.fcitx5;
  hecate = config.cakeos.desktop == "hecate";
  haiiro = import ../../theme/haiiro.nix;

  packages = {
    mozc = pkgs.fcitx5-mozc;
    pinyin = pkgs.qt6Packages.fcitx5-chinese-addons;
    hangul = pkgs.fcitx5-hangul;
  };

  # The first XKB layout, as fcitx5 names it: "hu+qwerty" is keyboard-hu-qwerty.
  layout = lib.replaceStrings [ "+" ] [ "-" ] (lib.head (config.cakeos.keyboardLayouts ++ [ "us" ]));
  inputMethods = [ "keyboard-${layout}" ] ++ cfg.engines;

  # The candidate window as a haiiro window: the 5px double pine frame on the
  # surface colour, the chosen candidate on pine.
  frame = {
    Image = "panel.png";
  };
  margin = n: {
    Left = n;
    Right = n;
    Top = n;
    Bottom = n;
  };
  themeConf = lib.generators.toINI { } {
    Metadata = {
      Name = "haiiro";
      Version = 1;
      Description = "The haiiro double frame";
      ScaleWithDPI = "True";
    };
    InputPanel = {
      NormalColor = haiiro.text;
      HighlightColor = haiiro.base;
      HighlightBackgroundColor = haiiro.foam;
      HighlightCandidateColor = haiiro.text;
    };
    "InputPanel/TextMargin" = margin 5;
    "InputPanel/ContentMargin" = margin 7;
    "InputPanel/Background" = frame;
    "InputPanel/Background/Margin" = margin 5;
    "InputPanel/Highlight".Color = haiiro.pine;
    "InputPanel/Highlight/Margin" = margin 5;
    Menu = {
      NormalColor = haiiro.text;
      HighlightCandidateColor = haiiro.text;
    };
    "Menu/Background" = frame;
    "Menu/Background/Margin" = margin 5;
    "Menu/ContentMargin" = margin 7;
    "Menu/Highlight".Color = haiiro.pine;
    "Menu/Highlight/Margin" = margin 5;
    "Menu/Separator".Color = haiiro.highlight_med;
    "Menu/TextMargin" = margin 5;
  };
  theme = pkgs.runCommand "fcitx5-haiiro" { nativeBuildInputs = [ pkgs.imagemagick ]; } ''
    dir=$out/share/fcitx5/themes/haiiro
    mkdir -p $dir
    cp ${pkgs.writeText "theme.conf" themeConf} $dir/theme.conf
    # 2px of pine, 1px of surface, 2px of pine, around the surface
    magick -size 16x16 'xc:${haiiro.pine}' \
      -fill '${haiiro.surface}' -draw 'rectangle 2,2 13,13' \
      -fill '${haiiro.pine}' -draw 'rectangle 3,3 12,12' \
      -fill '${haiiro.surface}' -draw 'rectangle 5,5 10,10' \
      png32:$dir/panel.png
  '';
in
{
  options.cakeos.inputMethod.fcitx5 = {
    enable = lib.mkEnableOption "fcitx5, to type Japanese, Chinese and Korean";
    engines = lib.mkOption {
      type = lib.types.listOf (lib.types.enum (lib.attrNames packages));
      default = [
        "mozc"
        "pinyin"
        "hangul"
      ];
      description = ''
        The input methods to set up: mozc (Japanese), pinyin (Chinese), hangul
        (Korean). The first is the one Ctrl+Space switches to.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    i18n.inputMethod = {
      enable = true;
      type = "fcitx5";
      fcitx5 = {
        addons = map (engine: packages.${engine}) cfg.engines ++ lib.optional hecate theme;
        # hecate speaks the Wayland input method protocols itself; elsewhere the
        # GTK and Qt modules carry it.
        waylandFrontend = lib.mkDefault hecate;
        # A start: what the user changes in fcitx5-configtool wins over these.
        settings = {
          inputMethod = {
            GroupOrder."0" = "Default";
            "Groups/0" = {
              Name = "Default";
              "Default Layout" = layout;
              DefaultIM = lib.head (cfg.engines ++ [ "keyboard-${layout}" ]);
            };
          }
          // lib.listToAttrs (
            lib.imap0 (i: name: lib.nameValuePair "Groups/0/Items/${toString i}" { Name = name; }) inputMethods
          );
          addons = lib.mkIf hecate {
            classicui.globalSection = {
              Theme = "haiiro";
              UseDarkTheme = "False";
              UseAccentColor = "False";
              # the haiiro mono stack (fontconfig), at the face's own size
              Font = "monospace 12";
              MenuFont = "monospace 12";
              TrayFont = "monospace 12";
            };
          };
        };
      };
    };
  };
}

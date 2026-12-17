{ pkgs, inputs, ... }:
let
  theme = import ../../../theme { inherit pkgs; };
in
{
  home.packages = with pkgs; [
    bun
    dust
    duf
    nixfmt
    pipes
    wget
    git
    psmisc
    nix-tree
    wl-clipboard
    brightnessctl
    playerctl
    trash-cli
    efibootmgr
    jq
    tokei
    ffmpeg
    imagemagick # used by scripts/compress-media
    gettext
    rustup
    clang
    android-tools
    scrcpy
    _7zz
    #nix-alien
    gpu-screen-recorder
    docker-compose
    zenity
  ];

  programs = {
    zellij = {
      enable = true;
      # No auto-start: remote mode attaches by hand. Nushell has no
      # integration option, so this only silences the shells that do.
      enableBashIntegration = false;
      enableZshIntegration = false;
      enableFishIntegration = false;
    };
    direnv = {
      enable = true;
      nix-direnv.enable = true;
      enableNushellIntegration = true;
    };
    git = {
      enable = true;
      settings = {
        user = {
          name = "cakes";
          email = "cakes@haiiro.moe";
        };
      };
    };
    btop = {
      enable = true;
      settings = {
        theme_background = false;
        color_theme = "Default";
      };
    };
    bat = {
      enable = true;
      extraPackages = with pkgs.bat-extras; [
        batdiff
        batman
        batgrep
        batwatch
      ];
    };
    eza = {
      enable = true;
      enableNushellIntegration = true;
      colors = "auto";
      icons = "auto";
      git = true;
      extraOptions = [
        "--group-directories-first"
        "--header"
      ];
    };
    ripgrep.enable = true;
    zoxide = {
      enable = true;
      enableNushellIntegration = true;
      options = [ "--cmd cd" ];
    };
    fastfetch = {
      enable = true;
      settings = {
        # The Cake, as truecolor half blocks (theme/logo.py): 22 columns,
        # 15 rows. Raw logos print as they are, so fastfetch needs the size.
        logo = {
          type = "file-raw";
          source = "${theme.logo}/share/cakeos/logo/fastfetch.txt";
          width = 22;
          height = 15;
          padding = {
            top = 1;
            right = 2;
          };
        };
        display = {
          size = {
            ndigits = 0;
            maxPrefix = "MB";
          };
          color = "blue";
          separator = "  ";
          key.type = "icon";
        };
        modules = [
          {
            type = "title";
            color = {
              user = "green";
              at = "red";
              host = "blue";
            };
          }
          "os"
          "kernel"
          "memory"
          "packages"
          "uptime"
          {
            type = "colors";
            key = "Colors";
            block = {
              range = [
                1
                6
              ];
            };
          }
        ];
      };
    };
  };
}
